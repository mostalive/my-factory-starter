//! Steps for `target.feature`: where the factory builds, and what it leaves
//! alone.

use std::{fs, process::Command};

use cucumber::{given, then, when};

use crate::FactoryWorld;
use crate::planning::{TaskState, tasks_in};

/// The target is required: leave it unchosen, so the factory is run without
/// a `--target` argument.
#[given("no target is chosen")]
fn no_target_is_chosen(world: &mut FactoryWorld) {
    world.target = None;
}

/// Puts the workspace's repository in the state every example starts from:
/// unrelated staged and unstaged changes, recorded so a run can be checked
/// against them. Only tracked paths are used, so the agent stub and its call
/// log, which appear later, do not upset the comparison.
#[given("the factory has staged and unstaged changes")]
fn staged_and_unstaged_changes(world: &mut FactoryWorld) {
    let root = world.root().to_path_buf();

    // A baseline for the unrelated changes to sit on.
    fs::write(root.join("notes.txt"), "original notes\n").expect("cannot write notes");
    fs::write(root.join("baseline.txt"), "baseline\n").expect("cannot write baseline");
    git(&root, &["init"]);
    git(&root, &["add", "--", "notes.txt", "baseline.txt"]);
    git(&root, &["commit", "-m", "test: baseline"]);

    // Unstaged: a tracked file changed in the working tree only.
    fs::write(root.join("notes.txt"), "edited notes\n").expect("cannot edit notes");
    world.unrelated_unstaged = vec![("notes.txt".into(), b"edited notes\n".to_vec())];

    // Staged: a new file added to the index, not committed.
    fs::write(root.join("staged.txt"), "staged work\n").expect("cannot write staged file");
    git(&root, &["add", "--", "staged.txt"]);
    world.unrelated_staged = vec![("staged.txt".into(), b"staged work\n".to_vec())];

    world.factory_binary = Some(fs::read(root.join("factory")).expect("cannot read the factory"));
}

/// The factory must create the target itself, so remove the one the
/// Background made and leave the path selected.
#[given("the target folder does not exist")]
fn the_target_folder_does_not_exist(world: &mut FactoryWorld) {
    let target = world.target.clone().expect("no target in the test setup");
    fs::remove_dir_all(&target).expect("cannot remove the target");
}

#[then("it reports that a target is required")]
fn reports_a_target_is_required(world: &mut FactoryWorld) {
    let output = world.output.as_ref().expect("the factory has not run");
    assert!(
        !output.status.success(),
        "expected the factory to fail when there is no target"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--target"),
        "expected the factory to report a missing target, got: {stderr}"
    );
}

/// Selects a target in a fresh temporary folder that no repository contains.
#[given("the target is outside any Git repository")]
fn the_target_is_outside_any_repository(world: &mut FactoryWorld) {
    let outside = tempfile::tempdir().expect("cannot create a folder outside the workspace");
    world.target = Some(outside.path().join("target"));
    world.outside_target = Some(outside);
}

/// Names a target relative to the workspace and builds it to completion.
#[when(regex = r#"^the factory builds the target "([^"]+)" to completion$"#)]
fn builds_the_target(world: &mut FactoryWorld, name: String) {
    let target = world.root().join(&name);
    world.target = Some(target);
    world.target_argument = Some(name.into());
    crate::run_factory(world, &["--all"]);
    remember_built(world);
}

/// Remembers a target's committed state after its first build. Later builds
/// of the same target keep the first snapshot, so a run that changes it is
/// caught by `the target ... is unchanged`.
fn remember_built(world: &mut FactoryWorld) {
    let target = world.target.clone().expect("no target in the test setup");
    let key = fs::canonicalize(&target).unwrap_or(target);
    let state = snapshot(&key);
    world.built_targets.entry(key).or_insert(state);
}

/// A target's own files and their contents. Targets can share a repository,
/// where one build advances HEAD for all of them, so the repository state is
/// not the target's state.
fn snapshot(target: &std::path::Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(dir: &std::path::Path, base: &std::path::Path, files: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).expect("cannot read the target") {
            let path = entry.expect("cannot read an entry").path();
            if path.is_dir() {
                walk(&path, base, files);
            } else {
                let name = path
                    .strip_prefix(base)
                    .expect("a file outside the target")
                    .to_string_lossy()
                    .into_owned();
                files.insert(name, fs::read(&path).expect("cannot read a target file"));
            }
        }
    }

    let mut files = std::collections::BTreeMap::new();
    walk(target, target, &mut files);
    files
}

#[when("the factory builds the same target using its absolute path")]
fn builds_the_same_target_by_absolute_path(world: &mut FactoryWorld) {
    let target = world.target.clone().expect("no target in the test setup");
    world.target_argument = Some(target);
    crate::run_factory(world, &["--all"]);
}

#[then(
    regex = r#"^the targets "([^"]+)" and "([^"]+)" each have their own completed plan and committed work$"#
)]
fn the_targets_each_have_a_completed_plan_and_work(
    world: &mut FactoryWorld,
    first: String,
    second: String,
) {
    for name in [first, second] {
        let target = world.root().join(&name);
        let plan = fs::read_to_string(target.join(".factory/plan.md"))
            .unwrap_or_else(|_| panic!("the target {name} has no plan"));
        let tasks = tasks_in(&plan);

        assert!(!tasks.is_empty(), "the target {name} has an empty plan");
        assert!(
            tasks.iter().all(|task| task.state == TaskState::Done),
            "the target {name} has unfinished tasks: {tasks:?}"
        );
        assert!(
            in_head(&target, ".factory/plan.md"),
            "the plan of the target {name} is not committed"
        );

        let tree = Command::new("git")
            .current_dir(&target)
            .args(["ls-tree", "-r", "--name-only", "HEAD"])
            .output()
            .expect("cannot run git");
        let files = String::from_utf8_lossy(&tree.stdout);
        assert!(
            files
                .lines()
                .any(|path| !path.split('/').any(|part| part == ".factory")),
            "the target {name} has no committed work"
        );
    }
}

#[then(regex = r#"^the target "([^"]+)" is unchanged$"#)]
fn the_target_is_unchanged(world: &mut FactoryWorld, name: String) {
    let path = world.root().join(&name);
    let path = fs::canonicalize(&path).unwrap_or(path);
    let before = world
        .built_targets
        .get(&path)
        .unwrap_or_else(|| panic!("the target {name} was never built"))
        .clone();

    assert_eq!(
        snapshot(&path),
        before,
        "expected the target {name} to be unchanged"
    );
}

#[then("the target is a Git repository")]
fn target_is_a_git_repository(world: &mut FactoryWorld) {
    let target = world.target.as_ref().expect("no target in the test setup");
    let output = Command::new("git")
        .current_dir(target)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .expect("cannot run git");
    assert!(
        output.status.success(),
        "the target is not in a repository: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let toplevel = fs::canonicalize(String::from_utf8_lossy(&output.stdout).trim())
        .expect("cannot resolve the repository root");
    let target = fs::canonicalize(target).expect("cannot resolve the target");

    assert_eq!(toplevel, target, "expected the target itself to be a repository");
}

#[then("the target uses the containing repository")]
fn target_uses_the_containing_repository(world: &mut FactoryWorld) {
    let target = world.target.as_ref().expect("no target in the test setup");
    let output = Command::new("git")
        .current_dir(target)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .expect("cannot run git");
    assert!(
        output.status.success(),
        "the target is not inside a repository: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    // Resolve both: Git reports the real path, the workspace may be symlinked.
    let toplevel = fs::canonicalize(String::from_utf8_lossy(&output.stdout).trim())
        .expect("cannot resolve the repository root");
    let root = fs::canonicalize(world.root()).expect("cannot resolve the workspace");

    assert_eq!(
        toplevel, root,
        "expected the target to use the workspace's repository"
    );
}

#[then("the factory's own files and unrelated uncommitted changes are as they were")]
fn factory_and_unrelated_changes_are_unchanged(world: &mut FactoryWorld) {
    let root = world.root().to_path_buf();

    let binary = fs::read(root.join("factory")).expect("cannot read the factory");
    assert_eq!(
        world.factory_binary.as_deref(),
        Some(binary.as_slice()),
        "the factory's own files changed"
    );

    for (path, content) in &world.unrelated_staged {
        assert_eq!(
            &staged_contents(&root, path),
            content,
            "the staged change to {path} was lost"
        );
        assert!(
            !in_head(&root, path),
            "the staged change to {path} was committed"
        );
    }

    for (path, content) in &world.unrelated_unstaged {
        let on_disk = fs::read(root.join(path)).expect("cannot read the unrelated file");
        assert_eq!(&on_disk, content, "the unstaged change to {path} was lost");
        assert_ne!(
            &staged_contents(&root, path),
            content,
            "the unstaged change to {path} was committed"
        );
    }
}

/// Whether the last commit holds `path`.
fn in_head(root: &std::path::Path, path: &str) -> bool {
    Command::new("git")
        .current_dir(root)
        .args(["cat-file", "-e", &format!("HEAD:./{path}")])
        .output()
        .expect("cannot run git")
        .status
        .success()
}

/// What the index holds for `path`.
fn staged_contents(root: &std::path::Path, path: &str) -> Vec<u8> {
    let output = Command::new("git")
        .current_dir(root)
        .args(["show", &format!(":./{path}")])
        .output()
        .expect("cannot run git");
    assert!(
        output.status.success(),
        "git show :{path}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn git(root: &std::path::Path, args: &[&str]) {
    let output = Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .expect("cannot run git");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}
