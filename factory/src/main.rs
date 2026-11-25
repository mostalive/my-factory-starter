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
}

fn main() -> std::io::Result<()> {
    let args = Args::parse();

    if !args.seed.exists() {
        eprintln!("seed file does not exist: {}", args.seed.display());
        std::process::exit(1);
    }

    Command::new("pi").current_dir(&args.target).status()?;

    prepare_run_state(&args.target)?;
    ensure_repo(&args.target)?;
    commit_pass(&args.target)?;

    Ok(())
}

/// Keeps the target's run state out of its commits.
fn prepare_run_state(target: &Path) -> std::io::Result<()> {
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
    if git(target, &["rev-parse", "--git-dir"])?.status.success() {
        return Ok(());
    }

    let init = git(target, &["init"])?;
    if !init.status.success() {
        return Err(failure("git init", target, &init));
    }
    Ok(())
}

/// Commits what the pass changed in the target, if anything.
fn commit_pass(target: &Path) -> std::io::Result<()> {
    let added = git(target, &["add", "-A", "--", "."])?;
    if !added.status.success() {
        return Err(failure("git add", target, &added));
    }

    // Nothing to do when the pass changed nothing.
    if git(target, &["diff", "--cached", "--quiet"])?.status.success() {
        return Ok(());
    }

    let commit = git(target, &["commit", "-m", "factory: one pass"])?;
    if !commit.status.success() {
        return Err(failure("git commit", target, &commit));
    }
    Ok(())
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
