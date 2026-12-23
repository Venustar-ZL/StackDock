//! Reads the checked-out Git branch of a directory straight from `.git/HEAD`, and lists and
//! switches local branches through the `git` command.
//!
//! The UI refreshes the current branch every few seconds, so that must not start a `git` process
//! per service. Listing and switching only happen when the user asks for them.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::i18n::tr;

/// Branch checked out in the repository or worktree containing `dir`. A detached HEAD is reported
/// as `HEAD (1a2b3c4d)`, which cannot clash with a branch name because those have no spaces.
pub fn current_branch(dir: &Path) -> Option<String> {
    dir.ancestors()
        .filter_map(|dir| git_dir(&dir.join(".git")))
        .find_map(|git| fs::read_to_string(git.join("HEAD")).ok())
        .and_then(|head| parse_head(&head))
}

/// Root of the repository or worktree containing `dir`.
pub fn repo_root(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .find(|dir| git_dir(&dir.join(".git")).is_some_and(|git| git.join("HEAD").is_file()))
        .map(|root| fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf()))
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct LocalBranch {
    pub name: String,
    pub current: bool,
    /// Checked out in another worktree, so Git does not allow it here.
    pub elsewhere: bool,
}

const READ_TIME: Duration = Duration::from_secs(30);
const MAX_OUTPUT: u64 = 4 * 1024 * 1024;

async fn git(dir: &Path, args: &[&str], timeout: Option<Duration>) -> AppResult<String> {
    let mut cmd = tokio::process::Command::new("git");
    cmd.current_dir(dir).args(args);
    // Nobody can answer a prompt here, and the directory alone decides which repository is meant.
    cmd.env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    let done = crate::process::probe::run_hidden(cmd, timeout, MAX_OUTPUT)
        .await
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                AppError::NotFound(
                    tr(
                        "没有找到 Git。请先安装 Git，并确认它在 PATH 中",
                        "Git was not found. Install it and make sure it is on the PATH",
                    )
                    .into(),
                )
            } else {
                AppError::Internal(crate::tf!("运行 Git 失败：{e}", "Failed to run Git: {e}"))
            }
        })?
        .ok_or_else(|| AppError::Internal(tr("Git 响应超时", "Git took too long").into()))?;
    if done.status.success() {
        return Ok(String::from_utf8_lossy(&done.stdout).into_owned());
    }
    let error = String::from_utf8_lossy(&done.stderr);
    let error = error.trim();
    Err(AppError::BadRequest(if error.is_empty() {
        crate::tf!("Git 执行失败（{}）", "Git failed ({})", done.status)
    } else {
        error.chars().take(600).collect()
    }))
}

/// Local branches, the most recently committed first.
pub async fn local_branches(dir: &Path) -> AppResult<Vec<LocalBranch>> {
    let format = "--format=%(HEAD)%00%(worktreepath)%00%(refname)";
    let args = [
        "for-each-ref",
        "--sort=-committerdate",
        format,
        "refs/heads",
    ];
    Ok(git(dir, &args, Some(READ_TIME))
        .await?
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\0');
            let current = fields.next()? == "*";
            let elsewhere = !fields.next()?.is_empty() && !current;
            let name = fields.next()?.strip_prefix("refs/heads/")?.to_string();
            Some(LocalBranch {
                name,
                current,
                elsewhere,
            })
        })
        .collect())
}

/// Number of tracked files with changes that are not committed. Untracked files stay in place when
/// switching, and Git refuses to overwrite them.
pub async fn changed_files(dir: &Path) -> AppResult<usize> {
    let args = [
        "--no-optional-locks",
        "status",
        "--porcelain",
        "--untracked-files=no",
        "--ignore-submodules=all",
    ];
    Ok(git(dir, &args, Some(READ_TIME)).await?.lines().count())
}

/// Refuses a switch that could lose or mix up work.
pub async fn check_switch(dir: &Path, branch: &str) -> AppResult<()> {
    let branches = local_branches(dir).await?;
    let target = branches.iter().find(|b| b.name == branch).ok_or_else(|| {
        AppError::NotFound(crate::tf!(
            "没有本地分支 {branch}",
            "There is no local branch {branch}"
        ))
    })?;
    if target.elsewhere {
        return Err(AppError::BadRequest(crate::tf!(
            "分支 {branch} 已在其他工作树中签出",
            "Branch {branch} is checked out in another worktree"
        )));
    }
    let changed = changed_files(dir).await?;
    if changed > 0 {
        return Err(AppError::BadRequest(crate::tf!(
            "有 {changed} 个文件的修改还没提交，请先提交或贮藏再切换",
            "{changed} files have uncommitted changes. Commit or stash them before switching"
        )));
    }
    if !branches.iter().any(|b| b.current) {
        let args = ["for-each-ref", "--count=1", "--contains=HEAD"];
        if git(dir, &args, Some(READ_TIME)).await?.trim().is_empty() {
            return Err(AppError::BadRequest(
                tr(
                    "当前提交不在任何分支上，切换后很难找回。请先为它建立分支",
                    "The current commit is on no branch and would be hard to find again. Create a branch for it first",
                )
                .into(),
            ));
        }
    }
    Ok(())
}

/// Switches to an existing local branch. Not limited in time: stopping Git halfway would leave a
/// mix of both branches behind.
pub async fn switch_branch(dir: &Path, branch: &str) -> AppResult<()> {
    check_switch(dir, branch).await?;
    let result = git(dir, &["switch", "--no-guess", branch], None).await;
    // A failing post-checkout hook makes Git report an error after the switch is done.
    if result.is_err() && current_branch(dir).as_deref() == Some(branch) {
        return Ok(());
    }
    result.map(|_| ())
}

/// `.git` is a directory in a normal clone and a `gitdir: <path>` file in worktrees and submodules.
fn git_dir(dot_git: &Path) -> Option<PathBuf> {
    if !dot_git.is_file() {
        return Some(dot_git.to_path_buf());
    }
    let link = fs::read_to_string(dot_git).ok()?;
    let target = link.trim().strip_prefix("gitdir:")?.trim();
    Some(dot_git.parent()?.join(target))
}

fn parse_head(head: &str) -> Option<String> {
    let head = head.trim();
    if let Some(reference) = head.strip_prefix("ref:") {
        let reference = reference.trim();
        let name = reference.strip_prefix("refs/heads/").unwrap_or(reference);
        // Repositories using the reftable format keep this placeholder instead of the branch.
        return (!name.is_empty() && name != ".invalid").then(|| name.to_string());
    }
    let is_hash = head.len() >= 40 && head.bytes().all(|b| b.is_ascii_hexdigit());
    is_hash.then(|| format!("HEAD ({})", &head[..8]))
}

#[cfg(test)]
pub(crate) mod test_repo {
    use super::*;

    pub(crate) fn git(dir: &Path, args: &[&str]) -> String {
        let mut cmd = std::process::Command::new("git");
        cmd.current_dir(dir)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
            .args(args)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE");
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
        let done = cmd.output().unwrap();
        let error = String::from_utf8_lossy(&done.stderr);
        assert!(done.status.success(), "git {args:?}: {error}");
        String::from_utf8_lossy(&done.stdout).trim().to_string()
    }

    pub(crate) fn commit(dir: &Path, file: &str, text: &str) {
        fs::write(dir.join(file), text).unwrap();
        git(dir, &["add", "-A"]);
        git(dir, &["commit", "-q", "-m", file]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: PathBuf, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn finds_the_branch_from_a_nested_module_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let module = tmp.path().join("services/api");
        fs::create_dir_all(&module).unwrap();
        write(
            tmp.path().join(".git/HEAD"),
            "ref: refs/heads/feature/订单\n",
        );
        assert_eq!(current_branch(&module).as_deref(), Some("feature/订单"));

        // A nested repository wins over the one around it.
        write(module.join(".git/HEAD"), "ref: refs/heads/main\n");
        assert_eq!(current_branch(&module).as_deref(), Some("main"));
    }

    #[test]
    fn follows_worktree_and_submodule_links() {
        let tmp = tempfile::tempdir().unwrap();
        let git = tmp.path().join("repo/.git");
        write(git.join("HEAD"), "ref: refs/heads/main\n");
        write(git.join("worktrees/fix/HEAD"), "ref: refs/heads/fix\n");
        write(git.join("modules/lib/HEAD"), "ref: refs/heads/lib-dev\n");
        let link = format!("gitdir: {}\n", git.join("worktrees/fix").display());
        write(tmp.path().join("fix/.git"), &link);
        write(
            tmp.path().join("repo/lib/.git"),
            "gitdir: ../.git/modules/lib\n",
        );

        let branch = |dir: &str| current_branch(&tmp.path().join(dir));
        assert_eq!(branch("fix").as_deref(), Some("fix"));
        assert_eq!(branch("repo/lib").as_deref(), Some("lib-dev"));
        assert_eq!(branch("repo").as_deref(), Some("main"));
    }

    #[test]
    fn reports_detached_heads_and_ignores_unreadable_ones() {
        let hash = "1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d";
        assert_eq!(parse_head(hash).as_deref(), Some("HEAD (1a2b3c4d)"));
        assert_eq!(parse_head("ref: refs/heads/.invalid"), None);
        assert_eq!(parse_head("not a head"), None);
        assert_eq!(parse_head(""), None);
    }

    use super::test_repo::{commit, git as run};

    #[tokio::test]
    async fn switches_between_local_branches_from_a_nested_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        let module = repo.join("services/api");
        fs::create_dir_all(&module).unwrap();
        run(&repo, &["init", "-q", "-b", "main"]);
        commit(&repo, "services/api/a.txt", "main");
        run(&repo, &["switch", "-q", "-c", "feature/订单"]);
        commit(&repo, "services/api/a.txt", "订单");
        run(&repo, &["branch", "held", "main"]);
        run(&repo, &["worktree", "add", "-q", "../held", "held"]);

        let branches = local_branches(&module).await.unwrap();
        let find = |name: &str| branches.iter().find(|b| b.name == name).unwrap();
        assert_eq!(branches.len(), 3);
        assert!(find("feature/订单").current && !find("main").current);
        assert!(find("held").elsewhere && !find("main").elsewhere);
        assert_ne!(repo_root(&module), repo_root(&tmp.path().join("held")));
        assert_eq!(repo_root(&module), repo_root(&repo));

        // Untracked files stay; they are no reason to refuse.
        fs::write(module.join("local.txt"), "mine").unwrap();
        assert_eq!(changed_files(&module).await.unwrap(), 0);
        switch_branch(&module, "main").await.unwrap();
        assert_eq!(current_branch(&module).as_deref(), Some("main"));
        assert_eq!(fs::read_to_string(module.join("a.txt")).unwrap(), "main");
        switch_branch(&module, "feature/订单").await.unwrap();
        assert_eq!(fs::read_to_string(module.join("a.txt")).unwrap(), "订单");
        assert!(module.join("local.txt").exists());

        for refused in ["held", "missing", "--detach", "HEAD"] {
            assert!(switch_branch(&module, refused).await.is_err(), "{refused}");
        }
        assert_eq!(current_branch(&module).as_deref(), Some("feature/订单"));
    }

    #[tokio::test]
    async fn refuses_to_switch_when_work_could_be_lost() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path();
        run(repo, &["init", "-q", "-b", "main"]);
        commit(repo, "a.txt", "main");
        run(repo, &["branch", "dev"]);

        // Git alone would carry this change over to the other branch.
        fs::write(repo.join("a.txt"), "edited").unwrap();
        assert_eq!(changed_files(repo).await.unwrap(), 1);
        assert!(switch_branch(repo, "dev").await.is_err());
        run(repo, &["add", "-A"]);
        assert!(switch_branch(repo, "dev").await.is_err());
        assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "edited");
        assert_eq!(current_branch(repo).as_deref(), Some("main"));

        // A commit made on a detached HEAD belongs to no branch.
        run(repo, &["reset", "-q", "--hard"]);
        run(repo, &["switch", "-q", "--detach"]);
        commit(repo, "a.txt", "loose");
        assert!(switch_branch(repo, "dev").await.is_err());
        run(repo, &["branch", "kept"]);
        switch_branch(repo, "dev").await.unwrap();
        assert_eq!(current_branch(repo).as_deref(), Some("dev"));
    }

    #[tokio::test]
    async fn a_failing_hook_after_the_switch_is_not_a_failed_switch() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path();
        run(repo, &["init", "-q", "-b", "main"]);
        commit(repo, "a.txt", "main");
        run(repo, &["branch", "dev"]);
        let hook = repo.join(".git/hooks/post-checkout");
        write(hook.clone(), "#!/bin/sh\nexit 1\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
        }
        switch_branch(repo, "dev").await.unwrap();
        assert_eq!(current_branch(repo).as_deref(), Some("dev"));
        assert!(local_branches(tmp.path().parent().unwrap()).await.is_err());
    }
}
