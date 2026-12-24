//! Starting and stopping services and projects, launch progress and logs.

use super::*;

#[tauri::command]
pub async fn start_service(
    state: State<'_, Arc<AppState>>,
    id: String,
) -> AppResult<ServiceRuntimeSnapshot> {
    state
        .processes
        .start_service(&state.db, &state.secrets, &id)
        .await
}

#[tauri::command]
pub async fn stop_service(
    state: State<'_, Arc<AppState>>,
    id: String,
) -> AppResult<ServiceRuntimeSnapshot> {
    state.processes.stop_service(&state.db, &id).await
}

#[tauri::command]
pub async fn restart_service(
    state: State<'_, Arc<AppState>>,
    id: String,
) -> AppResult<ServiceRuntimeSnapshot> {
    state
        .processes
        .restart_service(&state.db, &state.secrets, &id)
        .await
}

#[tauri::command]
pub async fn run_service_prebuild(
    state: State<'_, Arc<AppState>>,
    id: String,
) -> AppResult<ServiceRuntimeSnapshot> {
    state
        .processes
        .run_service_prebuild(&state.db, &state.secrets, &id)
        .await
}

#[tauri::command]
pub async fn run_service_build_action(
    state: State<'_, Arc<AppState>>,
    id: String,
    action: String,
) -> AppResult<ServiceRuntimeSnapshot> {
    state
        .processes
        .run_service_build_action(&state.db, &state.secrets, &id, &action)
        .await
}

#[tauri::command]
pub async fn start_project(
    state: State<'_, Arc<AppState>>,
    project_id: String,
    wait_for_ready: Option<bool>,
) -> AppResult<Vec<ServiceRuntimeSnapshot>> {
    let project = state
        .db
        .get_project(&project_id)?
        .ok_or_else(|| AppError::NotFound(tr("项目已删除", "Project was deleted").into()))?;
    let flow = crate::workflow::Workflow::load(&state.db, &project_id)?;
    let _ = flow.tiers(state.db.list_services(Some(&project_id))?, None)?;
    let should_wait =
        flow.wait_between_tiers(wait_for_ready.unwrap_or(project.wait_for_port_ready));

    if should_wait {
        // Run sequential wait-for-port-ready orchestration in background so the UI stays responsive
        let pm = state.processes.clone();
        let db = state.db.clone();
        let secrets = state.secrets.clone();
        let pid = project_id.clone();
        let gen = pm.bump_project_batch_gen(&pid);
        tauri::async_runtime::spawn(async move {
            let batch = crate::process::Batch {
                db: &db,
                secrets: &secrets,
                project: &pid,
                subset: None,
                wait: wait_for_ready,
                emit_failure: true,
            };
            let _ = pm.start_reserved(batch, gen).await;
        });
        return Ok(state.processes.get_snapshots());
    }

    state
        .processes
        .start_project(&state.db, &state.secrets, &project_id, Some(false))
        .await
}

#[tauri::command]
pub async fn stop_project(
    state: State<'_, Arc<AppState>>,
    project_id: String,
) -> AppResult<Vec<ServiceRuntimeSnapshot>> {
    state.processes.stop_project(&state.db, &project_id).await
}

#[tauri::command]
pub async fn stop_all_services(state: State<'_, Arc<AppState>>) -> AppResult<()> {
    state.processes.stop_all(&state.db).await?;
    state.db.record_activity(
        "warn",
        "service",
        tr("已停止全部托管服务", "Stopped all managed services"),
    );
    state.emit("state-changed", json!({ "kind": "process_stopped_all" }));
    Ok(())
}

#[tauri::command]
pub fn get_launch_progress(state: State<'_, Arc<AppState>>) -> Vec<crate::process::LaunchProgress> {
    state.processes.launch_progress()
}

#[tauri::command]
pub fn get_runtime_snapshots(
    state: State<'_, Arc<AppState>>,
) -> AppResult<Vec<ServiceRuntimeSnapshot>> {
    Ok(state.processes.get_snapshots())
}

/// Branch currently checked out in each service's working directory, keyed by service id.
/// Services outside a Git repository are left out.
#[tauri::command]
pub async fn list_git_branches(
    state: State<'_, Arc<AppState>>,
) -> AppResult<std::collections::BTreeMap<String, String>> {
    let services = state.db.list_services(None)?;
    tokio::task::spawn_blocking(move || {
        services
            .into_iter()
            .filter_map(|s| Some((s.id, crate::git::current_branch(Path::new(&s.working_dir))?)))
            .collect()
    })
    .await
    .map_err(|e| {
        AppError::Internal(crate::tf!(
            "读取 Git 分支异常：{e}",
            "Failed to read Git branches: {e}"
        ))
    })
}

#[derive(serde::Serialize)]
pub struct BranchChoices {
    branches: Vec<crate::git::LocalBranch>,
    changed_files: usize,
    /// Services running from the same working tree, whose files a switch replaces.
    running: Vec<String>,
}

/// The service's directory and the services running from the same working tree, in start order.
fn working_tree(state: &AppState, service_id: &str) -> AppResult<(PathBuf, Vec<Service>)> {
    let not_found = || {
        AppError::NotFound(crate::tf!(
            "未找到服务：{service_id}",
            "Service not found: {service_id}"
        ))
    };
    let services = state.db.list_services(None)?;
    let service = services.iter().find(|s| s.id == service_id);
    let dir = PathBuf::from(&service.ok_or_else(not_found)?.working_dir);
    let root = crate::git::repo_root(&dir).ok_or_else(|| {
        AppError::BadRequest(
            tr(
                "服务的工作目录不在 Git 仓库中",
                "The working directory is not in a Git repository",
            )
            .into(),
        )
    })?;
    let mut running: Vec<Service> = services
        .into_iter()
        .filter(|s| {
            matches!(
                state.processes.get_snapshot(&s.id).status.as_str(),
                "running" | "starting"
            ) && crate::git::repo_root(Path::new(&s.working_dir)).as_ref() == Some(&root)
        })
        .collect();
    running.sort_by_key(|s| s.auto_start_order);
    Ok((dir, running))
}

#[tauri::command]
pub async fn list_local_branches(
    state: State<'_, Arc<AppState>>,
    service_id: String,
) -> AppResult<BranchChoices> {
    let (dir, running) = working_tree(&state, &service_id)?;
    let (branches, changed_files) = tokio::try_join!(
        crate::git::local_branches(&dir),
        crate::git::changed_files(&dir)
    )?;
    Ok(BranchChoices {
        branches,
        changed_files,
        running: running.into_iter().map(|s| s.id).collect(),
    })
}

/// Switches the working tree of a service to another local branch. With `restart`, the services
/// running from it are stopped first, so they hold no files, and started again afterwards.
#[tauri::command]
pub async fn switch_branch(
    state: State<'_, Arc<AppState>>,
    service_id: String,
    branch: String,
    restart: bool,
) -> AppResult<()> {
    switch_working_tree(&state, &service_id, &branch, restart).await
}

async fn switch_working_tree(
    state: &Arc<AppState>,
    service_id: &str,
    branch: &str,
    restart: bool,
) -> AppResult<()> {
    static SWITCHING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _switching = SWITCHING.try_lock().map_err(|_| {
        AppError::BadRequest(
            tr(
                "正在切换分支，请稍候",
                "A branch switch is already in progress",
            )
            .into(),
        )
    })?;
    let (dir, running) = working_tree(state, service_id)?;
    crate::git::check_switch(&dir, branch).await?;
    let result = if restart {
        let result = match stop_together(state, &running).await {
            Ok(()) => crate::git::switch_branch(&dir, branch).await,
            Err(err) => Err(err),
        };
        // They were running before, so they come back even if the switch failed.
        let state = state.clone();
        tokio::spawn(async move {
            for service in running {
                let started = state
                    .processes
                    .start_service(&state.db, &state.secrets, &service.id)
                    .await;
                if let Err(err) = started {
                    tracing::warn!(service = %service.name, %err, "restart after branch switch failed");
                }
            }
        });
        result
    } else {
        crate::git::switch_branch(&dir, branch).await
    };
    if result.is_ok() {
        state.db.record_activity(
            "info",
            "service",
            &crate::tf!(
                "切换 Git 分支到 {branch}：{}",
                "Switched Git branch to {branch}: {}",
                dir.display()
            ),
        );
    }
    state.emit("state-changed", json!({ "kind": "services" }));
    result
}

async fn stop_together(state: &Arc<AppState>, services: &[Service]) -> AppResult<()> {
    let mut tasks = tokio::task::JoinSet::new();
    for service in services {
        let (state, id) = (state.clone(), service.id.clone());
        tasks.spawn(async move { state.processes.stop_service(&state.db, &id).await });
    }
    // Let every stop finish before reporting the first problem.
    let mut result = Ok(());
    while let Some(done) = tasks.join_next().await {
        let done = done.unwrap_or_else(|e| Err(AppError::Internal(e.to_string())));
        result = result.and(done.map(|_| ()));
    }
    result
}

#[tauri::command]
pub fn get_service_logs(
    state: State<'_, Arc<AppState>>,
    service_id: String,
    limit: Option<usize>,
) -> AppResult<Vec<LogEntry>> {
    Ok(state.processes.get_logs(&service_id, limit))
}

#[tauri::command]
pub fn clear_service_logs(state: State<'_, Arc<AppState>>, service_id: String) -> u64 {
    state.processes.clear_logs(&service_id)
}

#[tauri::command]
pub async fn watch_logs(
    state: State<'_, Arc<AppState>>,
    cursors: std::collections::HashMap<String, u64>,
) -> AppResult<()> {
    if !cursors.is_empty() {
        state.processes.ensure_flusher_running();
        state.processes.pause_logs(false);
    }
    state.processes.watch_logs(cursors);
    Ok(())
}

#[tauri::command]
pub async fn export_service_logs(
    state: State<'_, Arc<AppState>>,
    service_id: String,
    target_path: String,
    strip_ansi: Option<bool>,
) -> AppResult<usize> {
    let clean_path = target_path.trim().to_string();
    if clean_path.is_empty() {
        return Err(AppError::BadRequest(
            tr("导出文件路径不能为空", "Export file path cannot be empty").into(),
        ));
    }
    let pm = state.processes.clone();
    let sid = service_id.clone();
    let path_buf = PathBuf::from(&clean_path);
    let strip = strip_ansi.unwrap_or(true);
    let count = tokio::task::spawn_blocking(move || pm.export_service_logs(&sid, &path_buf, strip))
        .await
        .map_err(|e| {
            AppError::Internal(crate::tf!(
                "导出日志任务异常：{e}",
                "Log export task failed: {e}"
            ))
        })??;

    let svc_name = state
        .db
        .get_service(&service_id)?
        .map(|s| s.name)
        .unwrap_or(service_id);
    state.db.record_activity(
        "info",
        "logs",
        &crate::tf!(
            "已导出服务「{svc_name}」日志（{count} 行）至 {clean_path}",
            "Exported logs for \"{svc_name}\" ({count} lines) to {clean_path}"
        ),
    );
    state.emit("state-changed", json!({ "kind": "logs_exported" }));
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use crate::git::test_repo::{commit, git};
    use crate::secrets::InMemorySecretStore;

    #[tokio::test]
    async fn switching_restarts_only_the_services_of_that_repository() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        let other = tmp.path().join("other");
        std::fs::create_dir_all(repo.join("api")).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        // Prints which branch it was started from, then keeps running.
        let script = |name: &str| format!("console.log('from {name}');setInterval(()=>{{}},1e3)");
        commit(&repo, "api/run.cjs", &script("main"));
        git(&repo, &["switch", "-q", "-c", "dev"]);
        commit(&repo, "api/run.cjs", &script("dev"));
        git(&repo, &["switch", "-q", "main"]);
        std::fs::write(other.join("run.cjs"), script("other")).unwrap();

        let state = AppState::with_parts(
            Arc::new(Database::open_in_memory().unwrap()),
            Arc::new(InMemorySecretStore::new()),
            tmp.path().join("data"),
        );
        let project = serde_json::from_value(json!({ "name": "p", "root_dir": tmp.path() }));
        let project = state.db.create_project(project.unwrap()).unwrap().id;
        let service = |name: &str, dir: &Path| {
            let input = json!({
                "project_id": project, "name": name, "kind": "custom",
                "root_dir": dir, "working_dir": dir, "command": "node run.cjs",
            });
            let input = serde_json::from_value(input).unwrap();
            state.db.create_service(input).unwrap().id
        };
        let api = service("api", &repo.join("api"));
        let idle = service("idle", &repo);
        let outside = service("outside", &other);
        for id in [&api, &outside] {
            let pm = &state.processes;
            pm.start_service(&state.db, &state.secrets, id)
                .await
                .unwrap();
        }
        let logged = async |text: &str| {
            for _ in 0..200 {
                let logs = state.processes.get_logs(&api, None);
                if logs.iter().any(|l| l.stream == "stdout" && l.text == text) {
                    return true;
                }
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
            false
        };
        // Node has to read the script before the file is changed below.
        let started = logged("from main").await;
        let pid = |id: &str| state.processes.get_snapshot(id).pid;
        let (api_pid, outside_pid) = (pid(&api), pid(&outside));
        let running = working_tree(&state, &idle).unwrap().1;

        // A refused switch leaves everything running.
        std::fs::write(repo.join("api/run.cjs"), "changed").unwrap();
        let refused = switch_working_tree(&state, &api, "dev", true).await;
        let after_refusal = pid(&api);
        git(&repo, &["checkout", "-q", "--", "."]);

        // Asked for through a service that is not running itself.
        let switched = switch_working_tree(&state, &idle, "dev", true).await;
        let restarted = logged("from dev").await;
        let (new_pid, branch) = (pid(&api), state.processes.get_snapshot(&api).git_branch);
        let (outside_after, idle_after) = (pid(&outside), pid(&idle));
        state.processes.stop_all_blocking();
        assert!(started);
        assert_eq!(running.len(), 1);
        assert_eq!(running[0].id, api);
        assert!(refused.is_err());
        assert_eq!(after_refusal, api_pid);
        assert!(switched.is_ok(), "{switched:?}");
        assert!(restarted && new_pid.is_some() && new_pid != api_pid);
        assert_eq!(branch.as_deref(), Some("dev"));
        assert_eq!(outside_after, outside_pid);
        assert_eq!(idle_after, None);
    }
}
