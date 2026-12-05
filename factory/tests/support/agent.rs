//! Steps for `agent.feature`: which coding agent the factory calls.

use std::fs;

use cucumber::{given, then};

use crate::{CHOSEN_AGENT, FactoryWorld};

/// Runs the real `pi` from the test machine instead of the stub: remove the
/// stubs the Background installed and choose no agent, so the default `pi`
/// is looked up on PATH.
#[given("the agent is pi")]
fn the_agent_is_pi(world: &mut FactoryWorld) {
    let _ = fs::remove_file(world.root().join("pi"));
    let _ = fs::remove_file(world.root().join(CHOSEN_AGENT));
    world.harness = None;
}

/// No agent is chosen, so the factory must fall back to its default, `pi`.
#[given("no harness is chosen")]
fn no_harness_is_chosen(world: &mut FactoryWorld) {
    world.harness = None;
}

/// Chooses an agent that is not on the path, so the factory cannot start it.
#[given("the agent cannot be run")]
fn the_agent_cannot_be_run(world: &mut FactoryWorld) {
    world.harness = Some("no-such-agent".into());
}

#[then("it reports that it could not run the agent")]
fn it_reports_an_agent_it_could_not_run(world: &mut FactoryWorld) {
    let output = world.output.as_ref().expect("the factory has not run");
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(!output.status.success(), "expected the factory to fail");
    assert!(
        stderr.contains("could not run the agent"),
        "expected the factory to report that it could not run the agent, got: {stderr}"
    );
}

#[then("pi has been called")]
fn pi_has_been_called(world: &mut FactoryWorld) {
    assert!(
        calls_log(world).contains("pi called:"),
        "expected pi to have been called"
    );
}

#[then("the chosen agent has been called")]
fn the_chosen_agent_has_been_called(world: &mut FactoryWorld) {
    assert!(
        calls_log(world).contains(&format!("{CHOSEN_AGENT} called:")),
        "expected the chosen agent to have been called"
    );
}

#[then("pi has not been called")]
fn pi_has_not_been_called(world: &mut FactoryWorld) {
    assert!(
        !calls_log(world).contains("pi called:"),
        "expected pi not to have been called"
    );
}

/// What the stubs recorded, failing the step when nothing was called.
fn calls_log(world: &FactoryWorld) -> String {
    let log = fs::read_to_string(world.agent_calls()).unwrap_or_default();
    assert!(
        !log.is_empty(),
        "expected an agent to have been called, got:\n{log}"
    );
    log
}
