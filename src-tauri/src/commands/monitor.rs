//! Architecture inspector, live monitor and port radar.

use super::*;

#[tauri::command]
pub async fn inspect_service_architecture(
    state: State<'_, Arc<AppState>>,
    service_id: String,
) -> AppResult<ServiceArchitecture> {
    let service = state.db.get_service(&service_id)?.ok_or_else(|| {
        AppError::NotFound(crate::tf!(
            "服务不存在：{service_id}",
            "Service not found: {service_id}"
        ))
    })?;
    let project = state.db.get_project(&service.project_id)?;
    let siblings = state.db.list_services(Some(&service.project_id))?;
    let started_at = state.processes.active_started_at(&service_id);

    tokio::task::spawn_blocking(move || {
        inspector::inspect_service_architecture(&service, project.as_ref(), &siblings, started_at)
    })
    .await
    .map_err(|e| {
        AppError::Internal(crate::tf!(
            "分析服务架构异常：{e}",
            "Failed to inspect service architecture: {e}"
        ))
    })?
}

#[tauri::command]
pub async fn get_service_monitor(
    state: State<'_, Arc<AppState>>,
    service_id: String,
) -> AppResult<ServiceMonitorData> {
    let all_services = state.db.list_services(None)?;
    let service = all_services.iter().find(|s| s.id == service_id).cloned();
    let pm = state.processes.clone();
    tokio::task::spawn_blocking(move || {
        pm.get_service_monitor(&service_id, service.as_ref(), &all_services)
    })
    .await
    .map_err(|e| {
        AppError::Internal(crate::tf!(
            "获取服务监控数据异常：{e}",
            "Failed to fetch service monitor data: {e}"
        ))
    })
}

// Port radar

#[tauri::command]
pub async fn scan_listening_ports(state: State<'_, Arc<AppState>>) -> AppResult<Vec<PortEntry>> {
    let services = state.db.list_services(None)?;
    let pm = state.processes.clone();
    tokio::task::spawn_blocking(move || {
        let managed_pids = pm.all_managed_pids();
        ports::scan_listening_ports(&services, &managed_pids)
    })
    .await
    .map_err(|e| {
        AppError::Internal(crate::tf!(
            "端口扫描任务异常：{e}",
            "Port scan task failed: {e}"
        ))
    })?
}

#[tauri::command]
pub async fn kill_port_process(state: State<'_, Arc<AppState>>, pid: u32) -> AppResult<()> {
    let pm = state.processes.clone();
    let managed_service_id =
        tokio::task::spawn_blocking(move || pm.all_managed_pids().get(&pid).cloned())
            .await
            .map_err(|e| {
                AppError::Internal(crate::tf!(
                    "进程归属检查异常：{e}",
                    "Failed to check process ownership: {e}"
                ))
            })?;

    if let Some(sid) = managed_service_id {
        state.processes.stop_service(&state.db, &sid).await?;
        state.db.record_activity(
            "warn",
            "ports",
            &crate::tf!(
                "通过端口雷达停止托管服务进程 (PID {pid})",
                "Stopped managed service process via Port Radar (PID {pid})"
            ),
        );
        return Ok(());
    }

    tokio::task::spawn_blocking(move || ports::kill_unmanaged_pid(pid))
        .await
        .map_err(|e| {
            AppError::Internal(crate::tf!(
                "终止进程任务异常：{e}",
                "Failed to kill process: {e}"
            ))
        })??;

    state.db.record_activity(
        "warn",
        "ports",
        &crate::tf!(
            "通过端口雷达强制结束占用进程 PID {pid}",
            "Terminated process PID {pid} via Port Radar"
        ),
    );
    state.emit("state-changed", json!({ "kind": "port_killed" }));
    Ok(())
}

#[derive(Debug, serde::Serialize)]
pub struct PortHolder {
    #[serde(flatten)]
    entry: PortEntry,
    can_end: bool,
}

/// A service about to be launched whose expected port someone else is listening on.
#[derive(Debug, serde::Serialize)]
pub struct PortConflict {
    service_id: String,
    service_name: String,
    port: u16,
    holders: Vec<PortHolder>,
}

/// Checks everything a launch would start: a whole project, or some services with what they need.
#[tauri::command]
pub async fn find_port_conflicts(
    state: State<'_, Arc<AppState>>,
    project_id: String,
    service_ids: Option<Vec<String>>,
) -> AppResult<Vec<PortConflict>> {
    let state = state.inner().clone();
    blocking(move || port_conflicts(&state, &project_id, service_ids.as_deref())).await
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

fn port_conflicts(
    state: &AppState,
    project_id: &str,
    subset: Option<&[String]>,
) -> AppResult<Vec<PortConflict>> {
    let flow = crate::workflow::Workflow::load(&state.db, project_id)?;
    let tiers = flow.tiers(state.db.list_services(Some(project_id))?, subset)?;
    let launching: Vec<Service> = tiers.into_iter().flatten().collect();
    let ids: std::collections::HashSet<String> = launching.iter().map(|s| s.id.clone()).collect();
    let waiting: Vec<(Service, u16)> = launching
        .into_iter()
        .filter(|s| {
            let status = state.processes.get_snapshot(&s.id).status;
            !matches!(status.as_str(), "running" | "starting")
        })
        .filter_map(|s| s.expected_port.map(|port| (s, port)))
        .collect();
    if waiting.is_empty() {
        return Ok(Vec::new());
    }
    let listeners = ports::scan_listening_ports(
        &state.db.list_services(None)?,
        &state.processes.all_managed_pids(),
    )?;
    Ok(waiting
        .into_iter()
        .filter_map(|(service, port)| {
            let external = flow.external.contains(&service.id);
            let holders: Vec<PortHolder> = listeners
                .iter()
                .filter(|entry| entry.port == port)
                .filter(|entry| match &entry.managed_service_id {
                    Some(owner) => *owner != service.id,
                    None => !external,
                })
                .map(|entry| PortHolder {
                    // Stopping a part of this very launch would only trade one conflict for another.
                    can_end: ports::can_end(entry)
                        && !matches!(&entry.managed_service_id, Some(id) if ids.contains(id)),
                    entry: entry.clone(),
                })
                .collect();
            (!holders.is_empty()).then_some(PortConflict {
                service_id: service.id,
                service_name: service.name,
                port,
                holders,
            })
        })
        .collect())
}

#[derive(serde::Deserialize)]
pub struct PortTarget {
    port: u16,
    pid: u32,
}

/// Ends the processes the user agreed to end, and returns once they have let go of their ports.
#[tauri::command]
pub async fn release_ports(
    state: State<'_, Arc<AppState>>,
    targets: Vec<PortTarget>,
) -> AppResult<()> {
    release(&state, targets).await
}

async fn release(state: &Arc<AppState>, targets: Vec<PortTarget>) -> AppResult<()> {
    let shared = state.clone();
    let listeners = blocking(move || {
        ports::scan_listening_ports(
            &shared.db.list_services(None)?,
            &shared.processes.all_managed_pids(),
        )
    })
    .await?;
    let held = |entry: &&PortEntry| {
        targets
            .iter()
            .any(|t| t.port == entry.port && t.pid == entry.pid)
    };
    // Only what still holds the port: a PID may have been reused since the user was asked.
    let entries: Vec<PortEntry> = listeners.iter().filter(held).cloned().collect();
    if let Some(entry) = entries.iter().find(|entry| !ports::can_end(entry)) {
        return Err(AppError::BadRequest(crate::tf!(
            "不能在这里结束 {} (PID {})",
            "{} (PID {}) cannot be ended here",
            entry.process_name,
            entry.pid
        )));
    }
    let mut ended = std::collections::HashSet::new();
    for entry in &entries {
        if !ended.insert(entry.pid) {
            continue;
        }
        if let Some(id) = &entry.managed_service_id {
            state.processes.stop_service(&state.db, id).await?;
        } else {
            let pid = entry.pid;
            blocking(move || ports::kill_unmanaged_pid(pid)).await?;
        }
        state.db.record_activity(
            "warn",
            "ports",
            &crate::tf!(
                "启动前释放端口 {}：结束 {} (PID {})",
                "Freed port {} before a launch: ended {} (PID {})",
                entry.port,
                entry.process_name,
                entry.pid
            ),
        );
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let listeners = blocking(ports::listener_pids_by_port).await?;
        let remaining = entries.iter().find(|entry| {
            listeners
                .get(&entry.port)
                .is_some_and(|pids| pids.contains(&entry.pid))
        });
        let Some(entry) = remaining else {
            return Ok(());
        };
        if std::time::Instant::now() >= deadline {
            return Err(AppError::Internal(crate::tf!(
                "端口 {} 仍被 {} (PID {}) 占用",
                "Port {} is still held by {} (PID {})",
                entry.port,
                entry.process_name,
                entry.pid
            )));
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use crate::secrets::InMemorySecretStore;

    const LISTEN_JS: &str = "require('http').createServer().listen(+process.argv[2],'127.0.0.1');";

    struct Fixture {
        dir: tempfile::TempDir,
        state: Arc<AppState>,
        project: String,
    }

    impl Fixture {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("listen.cjs"), LISTEN_JS).unwrap();
            let state = AppState::with_parts(
                Arc::new(Database::open_in_memory().unwrap()),
                Arc::new(InMemorySecretStore::new()),
                dir.path().join("data"),
            );
            let input = json!({ "name": "p", "root_dir": dir.path() });
            let input = serde_json::from_value(input).unwrap();
            let project = state.db.create_project(input).unwrap().id;
            Self {
                dir,
                state,
                project,
            }
        }

        fn service(&self, name: &str, port: u16) -> String {
            let input = json!({
                "project_id": self.project, "name": name, "kind": "custom",
                "root_dir": self.dir.path(), "working_dir": self.dir.path(),
                "command": format!("node listen.cjs {port}"), "expected_port": port,
            });
            let input = serde_json::from_value(input).unwrap();
            self.state.db.create_service(input).unwrap().id
        }

        fn conflicts(&self, id: Option<&str>) -> Vec<PortConflict> {
            let ids = id.map(|id| vec![id.to_string()]);
            port_conflicts(&self.state, &self.project, ids.as_deref()).unwrap()
        }

        /// A listener started outside StackDock.
        fn outsider(&self, port: u16) -> std::process::Child {
            let mut cmd = std::process::Command::new("node");
            cmd.args(["listen.cjs", &port.to_string()])
                .current_dir(self.dir.path());
            #[cfg(windows)]
            std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
            cmd.spawn().unwrap()
        }
    }

    async fn until(done: impl Fn() -> bool) -> bool {
        for _ in 0..200 {
            if done() {
                return true;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        false
    }

    fn free_port() -> u16 {
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        free.local_addr().unwrap().port()
    }

    #[tokio::test]
    async fn ends_an_outside_process_only_while_it_holds_the_port() {
        let fixture = Fixture::new();
        let port = free_port();
        let web = fixture.service("web", port);
        let free = fixture.conflicts(Some(&web)).is_empty();
        let mut child = fixture.outsider(port);
        let pid = child.id();
        let found = until(|| !fixture.conflicts(Some(&web)).is_empty()).await;
        let conflicts = fixture.conflicts(None);

        // The same process on another port is not what the user agreed to end.
        let stale = PortTarget {
            port: port ^ 1,
            pid,
        };
        let ignored = release(&fixture.state, vec![stale]).await;
        let survived = child.try_wait().unwrap().is_none();
        let released = release(&fixture.state, vec![PortTarget { port, pid }]).await;
        let gone = until(|| fixture.conflicts(Some(&web)).is_empty()).await;
        let _ = child.kill();
        let _ = child.wait();

        assert!(free && found);
        assert_eq!(conflicts.len(), 1);
        assert_eq!((conflicts[0].port, &conflicts[0].service_id), (port, &web));
        let holder = &conflicts[0].holders[0];
        assert!(holder.entry.pid == pid && holder.can_end);
        assert!(holder.entry.process_name.to_lowercase().starts_with("node"));
        assert!(ignored.is_ok() && survived);
        assert!(released.is_ok() && gone, "{released:?}");
    }

    #[tokio::test]
    async fn stops_a_managed_service_that_holds_the_port() {
        let fixture = Fixture::new();
        let port = free_port();
        let (first, second) = (
            fixture.service("first", port),
            fixture.service("second", port),
        );
        let pm = &fixture.state.processes;
        pm.start_service(&fixture.state.db, &fixture.state.secrets, &first)
            .await
            .unwrap();
        let found = until(|| !fixture.conflicts(Some(&second)).is_empty()).await;
        let conflicts = fixture.conflicts(Some(&second));
        // A running service is in nobody's way when it is "started" again.
        let own = fixture.conflicts(Some(&first)).is_empty();
        let whole = fixture.conflicts(None);
        let holder = conflicts.first().map(|c| &c.holders[0]);
        let can_end = holder.map(|h| h.can_end);
        let owner = holder.and_then(|h| h.entry.managed_service_id.clone());
        let pid = holder.map_or(0, |h| h.entry.pid);
        let released = release(&fixture.state, vec![PortTarget { port, pid }]).await;
        let status = pm.get_snapshot(&first).status;
        pm.stop_all_blocking();
        assert!(found && own);
        assert_eq!(owner, Some(first));
        assert_eq!(can_end, Some(true));
        // Starting the project wants both of them, so stopping one is no way out.
        assert!(whole.len() == 1 && !whole[0].holders[0].can_end);
        assert!(released.is_ok(), "{released:?}");
        assert_eq!(status, "stopped");
    }

    #[tokio::test]
    async fn dependencies_are_checked_and_allowed_external_ports_are_not() {
        let fixture = Fixture::new();
        // Held by the test itself, which can never be ended.
        let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = held.local_addr().unwrap().port();
        let database = fixture.service("database", port);
        let web = fixture.service("web", free_port());
        let alone = fixture.conflicts(Some(&web)).len();
        let mut flow = crate::workflow::Workflow::default();
        flow.requires.insert(web.clone(), vec![database.clone()]);
        flow.save(&fixture.state.db, &fixture.project).unwrap();
        let with_dependency = fixture.conflicts(Some(&web));
        let pid = std::process::id();
        let refused = release(&fixture.state, vec![PortTarget { port, pid }]).await;
        flow.external.push(database.clone());
        flow.save(&fixture.state.db, &fixture.project).unwrap();
        assert_eq!(alone, 0);
        assert_eq!(with_dependency.len(), 1);
        assert_eq!(with_dependency[0].service_id, database);
        assert!(!with_dependency[0].holders[0].can_end);
        assert!(refused.is_err());
        assert!(fixture.conflicts(Some(&web)).is_empty());
    }
}
