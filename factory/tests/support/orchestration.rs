//! Steps for `orchestration.feature`: what a pass is and when the factory
//! stops.

use cucumber::then;

use crate::planning::{tasks_in, TaskState};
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

#[then("the factory has stopped")]
fn the_factory_has_stopped(world: &mut FactoryWorld) {
    // Running the factory waits for the process to exit, so a recorded run
    // that got this far has stopped. Whether it succeeded belongs to the
    // examples that ask about the outcome.
    world.output.as_ref().expect("the factory has not run");
}
