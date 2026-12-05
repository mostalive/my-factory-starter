use cucumber::{World as _, cli, given, when, then, writer, WriterExt as _};
use std::{fs, process::{Command, Output}};
use tempfile::TempDir;

#[path = "support/orchestration.rs"]
mod orchestration;
#[path = "support/planning.rs"]
mod planning;
#[path = "support/stats.rs"]
mod stats;
#[path = "support/target.rs"]
mod target;
#[path = "support/agent.rs"]
mod agent;


/// The agent chosen for a run when the example does not choose `pi`.
pub(crate) const CHOSEN_AGENT: &str = "chosen-agent";

#[derive(Debug, Default, cucumber::World)]
struct FactoryWorld {
    workspace: Option<TempDir>,
    target: Option<std::path::PathBuf>,
    seed: Option<std::path::PathBuf>,
    output: Option<Output>,
    head_before_run: Option<String>,
    /// What a run must leave alone: files staged, and files changed but not
    /// staged, as (path, contents).
    unrelated_staged: Vec<(String, Vec<u8>)>,
    unrelated_unstaged: Vec<(String, Vec<u8>)>,
    /// The factory binary as it was before the run.
    factory_binary: Option<Vec<u8>>,
    /// Keeps a target outside the workspace's repository alive.
    outside_target: Option<TempDir>,
    /// The `--target` argument to pass, when it differs from the target path
    /// (a relative argument, say).
    target_argument: Option<std::path::PathBuf>,
    /// The agent to run, when one is chosen for the run.
    harness: Option<String>,
    /// The model to ask for, from `FACTORY_MODEL` when the environment sets one.
    model: Option<String>,
    /// The last frame a built game printed, with its control codes removed.
    game_output: Option<String>,
    /// Each built target's files, by canonical path, after its first build.
    built_targets: std::collections::BTreeMap<
        std::path::PathBuf,
        std::collections::BTreeMap<String, Vec<u8>>,
    >,
}

impl FactoryWorld {
    fn root(&self) -> &std::path::Path {
        self.workspace.as_ref().unwrap().path()
    }

    fn agent_calls(&self) -> std::path::PathBuf {
        self.root().join("agent-calls")
    }

    fn plan_path(&self) -> std::path::PathBuf {
        self.target.as_ref().unwrap().join(".factory/plan.md")
    }

    fn ensure_plan_folder(&self) -> std::io::Result<()> {
        let plan_folder = self.target.as_ref().unwrap().join(".factory");
        fs::create_dir(&plan_folder)
    }

    fn plan_contents(&self) -> std::io::Result<String> {
        fs::read_to_string(self.plan_path())
    }

    fn target_head(&self) -> Option<String> {
        let target = self.target.as_ref().filter(|path| path.is_dir())?;
        let output = Command::new("git")
            .current_dir(target)
            .args(["rev-parse", "--verify", "HEAD"])
            .output()
            .expect("cannot run git");
        output.status.success().then(|| {
            String::from_utf8_lossy(&output.stdout).trim().to_owned()
        })
    }
}
#[given("a copy of the factory")]
fn copy_factory(world: &mut FactoryWorld) {
    let workspace = tempfile::tempdir().expect("cannot create a workspace");

    fs::copy(
        env!("CARGO_BIN_EXE_factory"),
        workspace.path().join("factory"),
    )
    .expect("cannot copy the factory binary");

    world.workspace = Some(workspace);
    world.model = std::env::var("FACTORY_MODEL").ok();
}

#[given("no plan")]
#[then("there is no plan")]
fn no_plan(world: &mut FactoryWorld) {
    let plan = world.target.as_ref().unwrap().join(".factory/plan.md");

    assert!(!plan.exists(), "expected no plan at {}", plan.display());
}

#[when("the factory runs one pass")]
fn factory_runs_one_pass(world: &mut FactoryWorld) {
    run_factory(world, &[]);
}

#[when("the factory runs to completion")]
fn factory_runs_to_completion(world: &mut FactoryWorld) {
    run_factory(world, &["--all"]);
}

fn run_factory(world: &mut FactoryWorld, extra: &[&str]) {
    let mut command = Command::new(world.root().join("factory"));
    command.env(
        "PATH",
        format!(
            "{}:{}",
            world.root().display(),
            std::env::var("PATH").unwrap_or_default()
        ),
    );
    command.current_dir(world.root());

    if let Some(seed) = &world.seed {
        command.arg("--seed").arg(seed);
    }
    if let Some(agent) = &world.harness {
        command.arg("--agent").arg(agent);
    }
    if let Some(model) = &world.model {
        command.arg("--model").arg(model);
    }
    if let Some(target) = world.target_argument.as_ref().or(world.target.as_ref()) {
        command.arg("--target").arg(target);
    }
    command.args(extra);

    world.head_before_run = world.target_head();
    world.output = Some(command.output().expect("cannot run the factory"));
}

#[then("no agent has been called")]
fn no_agent_has_been_called(world: &mut FactoryWorld) {
    let calls = world.agent_calls();
    let log = fs::read_to_string(&calls).unwrap_or_default();

    assert!(
        log.is_empty(),
        "expected the agent never to be called, but it was called:\n{log}"
    );
}

#[then("the agent was pointed at the plan and at the seed")]
fn agent_was_pointed_at_plan_and_seed(world: &mut FactoryWorld) {
    let log = fs::read_to_string(world.agent_calls()).expect("cannot read agent calls");
    let plan = world.plan_path();
    let seed = world.seed.as_deref().expect("no seed in the test setup");

    for (name, path) in [("plan", plan.as_path()), ("seed", seed)] {
        assert!(
            log.contains(path.to_string_lossy().as_ref()),
            "expected the agent arguments to contain the {name} path ({}), got:\n{log}",
            path.display()
        );
    }
}

#[then("the agent was asked for a result with the field \"complete\"")]
fn agent_was_asked_for_a_result(world: &mut FactoryWorld) {
    let log = fs::read_to_string(world.agent_calls()).expect("cannot read agent calls");
    assert!(
        log.lines().any(|line| {
            line.contains("result") && line.contains("JSON") && line.contains("\"complete\"")
        }),
        "expected the prompt to ask for a JSON result with a \"complete\" field, got:\n{log}"
    );
}

#[given("a new target")]
fn new_target(world: &mut FactoryWorld) {
    let target = world.root().join("target");

    fs::create_dir(&target).expect("cannot create the target");
    world.target = Some(target);
}

#[given("a seed describing a game of Tetris")]
fn create_seed(world: &mut FactoryWorld) {
    let seed = world.root().join("seed.md");

    fs::write(&seed, "Build a game of tetris in the terminal.\n")
        .expect("cannot write the seed");
    world.seed = Some(seed);
}


#[given("the agent plans the tasks alpha and beta, and does one task a pass")]
fn prepare_agent(world: &mut FactoryWorld) {
    install_pi(world, include_str!("fixtures/pi.sh"));
    world.harness = Some(CHOSEN_AGENT.into());
}

#[given("the agent says \"nothing left to do\" before its result")]
fn agent_talks_before_its_result(world: &mut FactoryWorld) {
    install_pi(world, include_str!("fixtures/pi-prose-before-result.sh"));
}

#[given("the agent writes a file called SENTINEL")]
fn agent_writes_sentinel(world: &mut FactoryWorld) {
    install_pi(world, include_str!("fixtures/pi-sentinel.sh"));
}

#[then("its only product file is SENTINEL")]
fn sentinel_is_the_only_product_file(world: &mut FactoryWorld) {
    let commits = planning::work_commits(world);
    let files: Vec<_> = commits
        .iter()
        .flatten()
        .filter(|path| !planning::is_run_state(path))
        .map(String::as_str)
        .collect();
    assert_eq!(files, ["SENTINEL"]);
}

fn install_pi(world: &FactoryWorld, script: &str) {
    use std::os::unix::fs::PermissionsExt;

    let script = script.replace("@CALLS@", &world.agent_calls().display().to_string());

    // The stub answers under both names: the default and the chosen agent.
    for name in ["pi", CHOSEN_AGENT] {
        let agent = world.root().join(name);
        fs::write(&agent, &script).expect("cannot write the agent stub");
        fs::set_permissions(&agent, fs::Permissions::from_mode(0o755))
            .expect("cannot make the agent stub executable");
    }
}

#[tokio::main]
async fn main() {
    FactoryWorld::cucumber()
        .with_writer(writer::Normalize::new(writer::Tee::new(
            writer::Basic::stdout::<FactoryWorld>().summarized(),
            stats::StepStats::new(),
        )))
        .fail_on_skipped()
        .with_cli(cli::Opts::<_, _, _, cli::Empty>::parsed())
        .filter_run_and_exit("spec/features", |feature, rule, scenario| {
            let real_agent = feature
                .tags
                .iter()
                .chain(rule.into_iter().flat_map(|rule| &rule.tags))
                .chain(&scenario.tags)
                .any(|tag| tag == "real-agent");
            real_agent == cfg!(feature = "real-agent")
        })
        .await;
}

