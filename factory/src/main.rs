use clap::Parser;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[derive(Parser)]
struct Args {
    #[arg(long)]
    seed: PathBuf,
    #[arg(long)]
    target: PathBuf,
    /// Keep going until the agent's result says the plan is complete.
    #[arg(long)]
    all: bool,
    /// The coding agent to run.
    #[arg(long, default_value = "pi")]
    agent: String,
    /// The model to ask the agent for, e.g. "omlx/Qwen4-35B-A3B-oQ4e-mtp".
    /// Defaults to the agent's own default model when omitted.
    #[arg(long)]
    model: Option<String>,
}

fn main() -> std::io::Result<()> {
    let args = Args::parse();

    if !args.seed.exists() {
        eprintln!("seed file does not exist: {}", args.seed.display());
        std::process::exit(1);
    }

    let seed = std::path::absolute(&args.seed)?;
    let target = std::path::absolute(&args.target)?;

    ignore_run_state(&target)?;
    ensure_repo(&target)?;

    let model = args.model.as_deref();
    if args.all {
        run_until_complete(&seed, &target, &args.agent, model)?;
    } else {
        run_pass(&seed, &target, &args.agent, model)?;
    }

    Ok(())
}

fn run_pass(
    seed: &Path,
    target: &Path,
    agent_name: &str,
    model: Option<&str>,
) -> std::io::Result<Answer> {
    let answer = call_agent(seed, target, agent_name, model)?;
    commit_pass(target)?;
    Ok(answer)
}

fn run_until_complete(
    seed: &Path,
    target: &Path,
    agent_name: &str,
    model: Option<&str>,
) -> std::io::Result<()> {
    while !run_pass(seed, target, agent_name, model)?.complete() {}
    Ok(())
}

/// Keeps the target's run state out of its commits.
fn ignore_run_state(target: &Path) -> std::io::Result<()> {
    let run_state = target.join(".factory");
    fs::create_dir_all(&run_state)?;

    let ignore = run_state.join(".gitignore");
    if !ignore.exists() {
        fs::write(&ignore, "sessions/\n")?;
    }
    Ok(())
}

/// Uses the Git repository containing the target, initializing one in the
/// target only when no repository contains it.
fn ensure_repo(target: &Path) -> std::io::Result<()> {
    if repository_exists(target)? {
        return Ok(());
    }
    init_repository(target)
}

/// Commits what the pass changed in the target, if anything.
fn commit_pass(target: &Path) -> std::io::Result<()> {
    stage_target(target)?;

    // Nothing to do when the pass changed nothing in the target.
    if !target_changed(target)? {
        return Ok(());
    }

    commit_target(target)
}

/// Whether a repository already contains the target.
fn repository_exists(target: &Path) -> std::io::Result<bool> {
    Ok(git(target, &["rev-parse", "--git-dir"])?.status.success())
}

fn init_repository(target: &Path) -> std::io::Result<()> {
    must_run("git init", target, &["init"])
}

/// Stages the target's changes, leaving anything outside it alone.
fn stage_target(target: &Path) -> std::io::Result<()> {
    must_run("git add", target, &["add", "-A", "--", "."])
}

/// Whether the target has staged changes since the last commit. The pathspec
/// keeps unrelated staged changes out of the answer.
fn target_changed(target: &Path) -> std::io::Result<bool> {
    Ok(!git(target, &["diff", "--cached", "--quiet", "--", "."])?
        .status
        .success())
}

/// Commits only the target's paths, leaving anything else that was staged
/// alone.
fn commit_target(target: &Path) -> std::io::Result<()> {
    must_run(
        "git commit",
        target,
        &["commit", "-m", "factory: one pass", "--", "."],
    )
}

/// Runs a Git command that must succeed.
fn must_run(what: &str, target: &Path, args: &[&str]) -> std::io::Result<()> {
    let output = git(target, args)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(failure(what, target, &output))
    }
}

/// One call to the coding agent, answered with text plus its result.
fn call_agent(
    seed: &Path,
    target: &Path,
    agent_name: &str,
    model: Option<&str>,
) -> std::io::Result<Answer> {
    let plan = target.join(".factory/plan.md");
    let sessions = target.join(".factory/sessions");

    let mut command = Command::new(agent_name);
    command.args(["--mode", "json", "--session-dir"]).arg(&sessions);
    if let Some(model) = model {
        command.args(["--model", model]);
    }

    let output = command
        .arg(prompt(seed, &plan))
        .current_dir(target)
        .output()
        .map_err(|error| {
            std::io::Error::other(format!("could not run the agent {agent_name}: {error}"))
        })?;

    Answer::from_agent_events(&output.stdout)
}

fn prompt(seed: &Path, plan: &Path) -> String {
    format!(
        "Work in this folder.\n\
         \n\
         The seed is {seed}.\n\
         The plan is {plan}.\n\
         \n\
         If there is no plan, write one: break the seed into a few tasks, one per line, as `- [ ] task`.\n\
         Otherwise pick the first task that is not done, implement it for real, and mark it done in the plan.\n\
         \n\
         Answer with a result: a line of JSON with the field \"complete\", true when no task is left.\n",
        seed = seed.display(),
        plan = plan.display(),
    )
}

/// What the factory needs from the agent's answer.
struct Answer {
    complete: bool,
}

impl Answer {
    /// Whether the agent's answer says the plan is complete.
    fn complete(&self) -> bool {
        self.complete
    }

    /// The answer is the final assistant message in the event stream; its
    /// result is the last line that parses as JSON.
    fn from_agent_events(stdout: &[u8]) -> std::io::Result<Self> {
        let mut answer = String::new();

        for line in stdout.split(|byte| *byte == b'\n') {
            let Ok(event) = serde_json::from_slice::<serde_json::Value>(line) else {
                continue;
            };
            let message = &event["message"];
            if event["type"] != "message_end" || message["role"] != "assistant" {
                continue;
            }
            answer = text_in(&message["content"]);
        }

        let complete = complete_in(&answer)
            .ok_or_else(|| std::io::Error::other("could not read the agent's result"))?;
        Ok(Self { complete })
    }
}

fn text_in(content: &serde_json::Value) -> String {
    content.as_array().map_or_else(String::new, |blocks| {
        blocks
            .iter()
            .filter_map(|block| block["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n")
    })
}

fn complete_in(answer: &str) -> Option<bool> {
    let result = answer
        .lines()
        .rev()
        .find_map(|line| serde_json::from_str::<serde_json::Value>(line.trim()).ok())?;
    result.get("complete")?.as_bool()
}

fn git(target: &Path, args: &[&str]) -> std::io::Result<Output> {
    Command::new("git").args(args).current_dir(target).output()
}

fn failure(what: &str, target: &Path, output: &Output) -> std::io::Error {
    std::io::Error::other(format!(
        "{what} failed in {}: {}",
        target.display(),
        String::from_utf8_lossy(&output.stderr).trim()
    ))
}
