//! Steps for `orchestration.feature`: what a pass is and when the factory
//! stops.

use cucumber::then;

use crate::planning::{tasks_in, work_commits, TaskState};
use crate::FactoryWorld;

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
