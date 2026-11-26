//! Steps for `orchestration.feature`: what a pass is and when the factory
//! stops.

use std::fs;

use cucumber::{given, then};

use crate::planning::{commits, tasks_in, work_commits, TaskState};
use crate::FactoryWorld;

const EVERY_TASK_DONE_PLAN: &str = "- [x] alpha\n- [x] beta";

#[given("a plan in which every task is done")]
fn a_plan_in_which_every_task_is_done(world: &mut FactoryWorld) {
    world.ensure_plan_folder().expect("cannot create .factory");
    fs::write(world.plan_path(), EVERY_TASK_DONE_PLAN).expect("cannot write the plan");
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
    let all = commits(world);

    assert!(all.is_empty(), "expected no commits, but found: {all:?}");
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
