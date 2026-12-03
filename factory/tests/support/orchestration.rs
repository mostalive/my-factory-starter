//! Steps for `orchestration.feature`: what a pass is and when the factory
//! stops.

use std::{fs, process::Command};

use cucumber::{given, then};

use crate::planning::{tasks_in, work_commits, TaskState};
use crate::{install_pi, FactoryWorld};

const EVERY_TASK_DONE_PLAN: &str = "- [x] alpha\n- [x] beta";

#[given("a plan in which every task is done")]
fn a_plan_in_which_every_task_is_done(world: &mut FactoryWorld) {
    world.ensure_plan_folder().expect("cannot create .factory");
    let plan = world.plan_path();
    fs::write(&plan, EVERY_TASK_DONE_PLAN).expect("cannot write the plan");
    fs::write(plan.with_file_name(".gitignore"), "sessions/\n")
        .expect("cannot write the session ignore rule");

    let target = world.target.as_ref().unwrap();
    for args in [
        &["init"][..],
        &["add", "--", ".factory"],
        &["commit", "-m", "test: start with a completed plan"],
    ] {
        let output = Command::new("git")
            .current_dir(target)
            .args(args)
            .output()
            .expect("cannot run git");
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[given("the agent answers in prose, with no result")]
fn the_agent_answers_in_prose(world: &mut FactoryWorld) {
    install_pi(world, include_str!("../fixtures/pi-no-result.sh"));
}

#[then("it reports that it could not read the agent's result")]
fn it_reports_an_unreadable_result(world: &mut FactoryWorld) {
    let output = world.output.as_ref().expect("the factory has not run");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("could not read the agent's result"),
        "expected an unreadable-result error, got status {} and stderr {stderr:?}",
        output.status
    );
}

#[then("the agent has been called once")]
fn the_agent_has_been_called_once(world: &mut FactoryWorld) {
    let log = fs::read_to_string(world.agent_calls()).unwrap_or_default();
    // Each call logs "called:" plus the multi-line prompt, so count the prefix.
    let calls = log.matches("called:").count();

    assert_eq!(
        calls, 1,
        "expected the agent to be called once, but it was called {calls} times:\n{log}"
    );
}

#[then("there are no new commits")]
fn there_are_no_new_commits(world: &mut FactoryWorld) {
    assert_eq!(
        world.target_head(),
        world.head_before_run,
        "expected no new commits, but HEAD changed"
    );
}

#[then("the plan shows the other two as not done")]
fn the_plan_shows_the_other_two_tasks_as_not_done(world: &mut FactoryWorld) {
    let contents = world.plan_contents().expect("cannot read the plan");
    let tasks = tasks_in(&contents);

    assert!(
        tasks.len() >= 3,
        "expected three tasks, but got: {tasks:?}"
    );
    assert!(
        tasks[1..].iter().all(|task| task.state == TaskState::NotStarted),
        "expected the other two tasks not to be done, but got: {tasks:?}"
    );
}

#[then("it contains the work for the first task")]
fn it_contains_the_work_for_the_first_task(world: &mut FactoryWorld) {
    contains_work(world, "alpha");
}

#[then("it contains the work for the second task")]
fn it_contains_the_work_for_the_second_task(world: &mut FactoryWorld) {
    contains_work(world, "beta");
}

/// The committed work names the task's file.
fn contains_work(world: &FactoryWorld, task: &str) {
    let committed: Vec<String> = work_commits(world).into_iter().flatten().collect();
    let work = format!("{task}.txt");

    assert!(
        committed.iter().any(|path| path.ends_with(&work)),
        "expected the work commit to contain {work}, but found: {committed:?}"
    );
}

#[then("the factory has stopped")]
fn the_factory_has_stopped(world: &mut FactoryWorld) {
    // Running the factory waits for the process to exit, so a recorded run
    // that got this far has stopped. Whether it succeeded belongs to the
    // examples that ask about the outcome.
    world.output.as_ref().expect("the factory has not run");
}
