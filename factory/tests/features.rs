use cucumber::{World as _, cli, given, when, then, writer, WriterExt as _};
use std::{fs, process::{Command, Output}};
use tempfile::TempDir;

#[path = "support/orchestration.rs"]
mod orchestration;
#[path = "support/planning.rs"]
mod planning;
#[path = "support/stats.rs"]
mod stats;


#[derive(Debug, Default, cucumber::World)]
struct FactoryWorld {
    workspace: Option<TempDir>,
    target: Option<std::path::PathBuf>,
    seed: Option<std::path::PathBuf>,
    output: Option<Output>,
    head_before_run: Option<String>,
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
    if let Some(target) = &world.target {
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
}

#[given("the agent says \"nothing left to do\" before its result")]
fn agent_talks_before_its_result(world: &mut FactoryWorld) {
    install_pi(world, include_str!("fixtures/pi-prose-before-result.sh"));
}

fn install_pi(world: &FactoryWorld, script: &str) {
    use std::os::unix::fs::PermissionsExt;

    let pi = world.root().join("pi");
    let script = script.replace("@CALLS@", &world.agent_calls().display().to_string());

    fs::write(&pi, script).expect("cannot write the agent stub");
    fs::set_permissions(&pi, fs::Permissions::from_mode(0o755))
        .expect("cannot make the agent stub executable");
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

