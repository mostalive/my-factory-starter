//! Git as the suite's oracle: arrange a history, then read it.

use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("cannot run git")
}

fn must_run(dir: &Path, args: &[&str]) {
    let output = run(dir, args);
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub(crate) fn init(dir: &Path) {
    must_run(dir, &["init"]);
}

pub(crate) fn stage(dir: &Path, paths: &[&str]) {
    let mut args = vec!["add", "--"];
    args.extend_from_slice(paths);
    must_run(dir, &args);
}

pub(crate) fn commit(dir: &Path, message: &str) {
    must_run(dir, &["commit", "-m", message]);
}

pub(crate) fn commit_all(dir: &Path, message: &str) {
    stage(dir, &["."]);
    commit(dir, message);
}

/// The commit `dir` is on, if it has one.
pub(crate) fn head(dir: &Path) -> Option<String> {
    let output = run(dir, &["rev-parse", "--verify", "HEAD"]);
    output.status.success().then(|| text(&output).trim().to_owned())
}

/// The files each commit changed, newest first.
pub(crate) fn commits(dir: &Path) -> Vec<Vec<String>> {
    let output = run(dir, &["log", "--format=%H", "--name-only"]);
    if !output.status.success() {
        return Vec::new(); // no repository yet, so no commits
    }

    text(&output)
        .split("\n\n")
        .map(|commit| {
            commit
                .lines()
                .skip(1) // the hash
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect()
        })
        .filter(|files: &Vec<String>| !files.is_empty())
        .collect()
}

/// The paths the latest commit holds.
pub(crate) fn tree(dir: &Path) -> Vec<String> {
    let output = run(dir, &["ls-tree", "-r", "--name-only", "HEAD"]);
    assert!(
        output.status.success(),
        "git ls-tree: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    text(&output).lines().map(str::to_string).collect()
}

/// The contents of `path` in the latest commit, if it is committed.
pub(crate) fn committed(dir: &Path, path: &str) -> Option<Vec<u8>> {
    let output = run(dir, &["show", &format!("HEAD:./{path}")]);
    output.status.success().then_some(output.stdout)
}

/// The contents of `path` in the index.
pub(crate) fn staged(dir: &Path, path: &str) -> Vec<u8> {
    let output = run(dir, &["show", &format!(":./{path}")]);
    assert!(
        output.status.success(),
        "git show :{path}: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    output.stdout
}

/// Whether the latest commit holds `path`.
pub(crate) fn in_head(dir: &Path, path: &str) -> bool {
    run(dir, &["cat-file", "-e", &format!("HEAD:./{path}")])
        .status
        .success()
}

/// What `git status` reports: the target's uncommitted changes.
pub(crate) fn status(dir: &Path) -> Vec<u8> {
    run(
        dir,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )
    .stdout
}

/// The root of the repository containing `dir`.
pub(crate) fn top_level(dir: &Path) -> Option<PathBuf> {
    let output = run(dir, &["rev-parse", "--show-toplevel"]);
    output
        .status
        .success()
        .then(|| PathBuf::from(text(&output).trim()))
}
