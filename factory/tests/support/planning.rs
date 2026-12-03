//! Steps for `planning.feature`: how the plan is made and who keeps it true.

use std::{fs, process::Command};
use std::path::Path;

use cucumber::{given, then};

use crate::FactoryWorld;

#[given("no seed is chosen")]
fn no_seed_is_chosen(world: &mut FactoryWorld) {
    world.seed = None;
}

const THREE_TASK_PLAN: &str = "- [ ] alpha\n- [ ] beta\n- [ ] gamma";
const FIRST_TASK_DONE_PLAN: &str = "- [x] alpha\n- [ ] beta\n- [ ] gamma";

#[given("a plan with three tasks, none of them done")]
fn a_plan_with_three_tasks_none_done(world: &mut FactoryWorld) {
    write_plan(world, THREE_TASK_PLAN);
}

#[given("a plan whose first task is done")]
fn a_plan_whose_first_task_is_done(world: &mut FactoryWorld) {
    write_plan(world, FIRST_TASK_DONE_PLAN);
}

fn write_plan(world: &FactoryWorld, plan: &str) {
    world.ensure_plan_folder().expect("cannot create .factory");
    fs::write(world.plan_path(), plan).expect("cannot write the plan");
}

#[then("there is a plan")]
fn a_plan(world: &mut FactoryWorld) {
    let plan = world.plan_path();
    assert!(plan.exists(), "expected plan at {}", plan.display());
}

#[then(regex = r#"^the plan has the tasks "([^"]+)" and "([^"]+)", and no others$"#)]
fn plan_has_exactly_two_tasks(world: &mut FactoryWorld, first: String, second: String) {
    let contents = world.plan_contents().expect("cannot read the plan");
    let mut actual = names_in(&contents);
    let mut expected = [first.as_str(), second.as_str()];
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected);
}

#[then("the plan is .factory/plan.md in the target")]
fn plan_is_in_the_target(world: &mut FactoryWorld) {
    let plan = world.plan_path();
    assert!(plan.exists(), "expected plan in the target at {}", plan.display());
}


#[then ("there is no plan in the factory's folder")]
fn there_is_no_plan_in_the_factorys_folder(world: &mut FactoryWorld) {
    let plan = world.root().join(".factory/plan.md");
    assert!(!plan.exists(), "expected no plan at {}", plan.display());
}

#[then("the plan shows the first task as done")]
fn plan_shows_first_task_as_done(world: &mut FactoryWorld) {
    let contents = world.plan_contents().expect("cannot read the plan");
    let tasks = tasks_in(&contents);
    let first = tasks.first().expect("expected at least one task in the plan");

    assert_eq!(
        first.state,
        TaskState::Done,
        "expected the first task to be done, but got: {tasks:?}"
    );
}

#[then("there are three new work commits")]
fn there_are_three_new_work_commits(world: &mut FactoryWorld) {
    let work = work_commits(world);

    assert_eq!(
        work.len(),
        3,
        "expected three new work commits, but found: {work:?}"
    );
}

#[then("the plan shows the first two tasks as done")]
fn plan_shows_the_first_two_tasks_as_done(world: &mut FactoryWorld) {
    let contents = world.plan_contents().expect("cannot read the plan");
    let tasks = tasks_in(&contents);

    assert!(
        tasks.len() >= 2,
        "expected at least two tasks, but got: {tasks:?}"
    );
    assert!(
        tasks[..2].iter().all(|task| task.state == TaskState::Done),
        "expected the first two tasks to be done, but got: {tasks:?}"
    );
}

#[given("the agent keeps its plan in prose")]
fn the_agent_keeps_its_plan_in_prose(world: &mut FactoryWorld) {
    use std::os::unix::fs::PermissionsExt;

    let pi = world.root().join("pi");
    let script = include_str!("../fixtures/pi-prose.sh")
        .replace("@CALLS@", &world.agent_calls().display().to_string());

    fs::write(&pi, script).expect("cannot write the agent");
    fs::set_permissions(&pi, fs::Permissions::from_mode(0o755)).expect("cannot run the agent");
}

#[then("the work for alpha and beta has been committed")]
fn the_work_for_alpha_and_beta_has_been_committed(world: &mut FactoryWorld) {
    let changed: Vec<String> = work_commits(world).into_iter().flatten().collect();

    for task in ["alpha", "beta"] {
        assert!(
            changed.iter().any(|path| path.ends_with(&format!("{task}.txt"))),
            "expected the work for {task} to be committed, but found: {changed:?}"
        );
    }
}

#[then("the plan shows every task as done")]
fn plan_shows_every_task_as_done(world: &mut FactoryWorld) {
    let contents = world.plan_contents().expect("cannot read the plan");
    let tasks = tasks_in(&contents);

    assert!(!tasks.is_empty(), "expected at least one task in the plan");
    assert!(
        tasks.iter().all(|task| task.state == TaskState::Done),
        "expected every task to be done, but got: {tasks:?}"
    );
}

#[then("the plan shows every task as not done")]
fn plan_shows_every_task_as_not_done(world: &mut FactoryWorld) {
    let contents = world.plan_contents().expect("cannot read the plan");
    let lines: Vec<&str> = contents
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let tasks = tasks_in(&contents);

    assert!(!tasks.is_empty(), "expected at least one task in the plan");
    assert_eq!(
        tasks.len(),
        lines.len(),
        "expected every non-empty line to be a task, but got:\n{contents}"
    );
    assert!(
        tasks.iter().all(|task| task.state == TaskState::NotStarted),
        "expected every task to be not done, but got: {tasks:?}"
    );
}

#[then("there are no new work commits")]
fn no_new_work_commits(world: &mut FactoryWorld) {
    let work = work_commits(world);

    assert!(
        work.is_empty(),
        "expected no work commits, but found: {work:?}"
    );
}

#[then("there is one new work commit")]
fn there_is_one_new_work_commit(world: &mut FactoryWorld) {
    let work = work_commits(world);

    assert_eq!(
        work.len(),
        1,
        "expected one new work commit, but found: {work:?}"
    );
}

#[then("the committed plan matches the plan on disk")]
fn committed_plan_matches_plan_on_disk(world: &mut FactoryWorld) {
    let target = world.target.as_ref().unwrap();

    let committed = Command::new("git")
        .current_dir(target)
        .args(["show", "HEAD:.factory/plan.md"])
        .output()
        .expect("git show did not run");
    assert!(
        committed.status.success(),
        "expected the plan to be committed, but git show said: {}",
        String::from_utf8_lossy(&committed.stderr)
    );

    let on_disk =
        fs::read(target.join(".factory/plan.md")).expect("cannot read the plan");
    assert_eq!(
        committed.stdout, on_disk,
        "committed plan differs from the plan on disk"
    );
}

#[then("the plan still has those three tasks")]
fn plan_still_has_three_tasks(world: &mut FactoryWorld) {
    let contents = world.plan_contents().expect("cannot read the plan");

    assert_eq!(names_in(&contents), names_in(THREE_TASK_PLAN));
}

/// Where the agent has got to with a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TaskState {
    NotStarted, // - [ ]
    Started,    // - [-]
    Done,       // - [x]
}

/// One line of a plan.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Task<'a> {
    pub(crate) name: &'a str,
    pub(crate) state: TaskState,
}

impl<'a> Task<'a> {
    fn parse(line: &'a str) -> Option<Self> {
        let (marker, name) = line.trim_start().strip_prefix("- [")?.split_once(']')?;
        let state = match marker {
            " " => TaskState::NotStarted,
            "-" => TaskState::Started,
            "x" | "X" => TaskState::Done,
            _ => return None,
        };

        Some(Self {
            name: name.trim(),
            state,
        })
    }
}

/// The plan's tasks, ignoring lines that are not tasks.
pub(crate) fn tasks_in(plan: &str) -> Vec<Task<'_>> {
    plan.lines().filter_map(Task::parse).collect()
}

fn names_in(plan: &str) -> Vec<&str> {
    tasks_in(plan)
        .into_iter()
        .map(|task| task.name)
        .collect()
}

#[then("the target has no uncommitted changes")]
fn target_has_no_uncommited_changes(world: &mut FactoryWorld) {
    let status = status(&world.target.as_ref().unwrap());
    assert!(status.is_empty(), "Expected `git status` to have no uncommited files, but got {:?}", status);
}

#[given("the seed has been deleted")]
fn delete_seed(world: &mut FactoryWorld) {
    let seed = world.seed.as_ref().expect("no seed to delete");

    fs::remove_file(seed).expect("cannot delete the seed");
}

#[then("it reports that there is no seed")]
fn reports_no_seed(world: &mut FactoryWorld) {
    let output = world.output.as_ref().expect("the factory has not run");

    assert!(
        !output.status.success(),
        "expected the factory to fail when there is no seed"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("seed"),
        "expected the factory to report a missing seed, got: {stderr}"
    );
}

/// The files each commit in the target changed, newest first.
pub(crate) fn commits(world: &FactoryWorld) -> Vec<Vec<String>> {
    let target = world.target.as_ref().unwrap();
    let out = Command::new("git")
        .current_dir(target)
        .args(["log", "--format=%H", "--name-only"])
        .output()
        .expect("git did not run");
    if !out.status.success() {
        return Vec::new(); // no repository yet, so no commits
    }

    String::from_utf8_lossy(&out.stdout)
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

/// Commits that changed something besides the target's run state.
pub(crate) fn work_commits(world: &FactoryWorld) -> Vec<Vec<String>> {
    commits(world)
        .into_iter()
        .filter(|files| !files.iter().all(|path| is_run_state(path)))
        .collect()
}

/// The plan and the rest of `.factory/` are run state, not work.
fn is_run_state(path: &str) -> bool {
    path.split('/').any(|part| part == ".factory")
}

fn status(repo: &Path) -> Vec<u8> {
    Command::new("git")
        .current_dir(repo)
        .args(["status", "--porcelain=v1", "-z", "--untracked-files=all"])
        .output()
        .expect("git did not run")
        .stdout

}
