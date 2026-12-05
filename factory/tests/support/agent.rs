//! Steps for `agent.feature`: which coding agent the factory calls.

use std::{fs, process::{Command, Stdio}};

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

#[given(
    regex = r#"^a seed describing Tetris on a board (\d+) columns wide, started with "([^"]+)"$"#
)]
fn a_seed_with_different_details(world: &mut FactoryWorld, columns: usize, start: String) {
    let seed = world.seed.as_ref().expect("no seed in the test setup");
    let message = format!(
        "# Tetris\n\n\
         Build a game of Tetris that runs in the terminal.\n\n\
         Start it with:\n\n\
         \x20   {start}\n\n\
         Keep the complete game display within 24 terminal rows, including the \
         board, score, controls, borders, and game-over messages. The board \
         is {columns} columns wide.\n"
    );

    fs::write(seed, message).expect("cannot write the seed");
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
    assert!(called(world).contains("pi called:"), "expected pi to have been called");
}

#[then("the chosen agent has been called")]
fn the_chosen_agent_has_been_called(world: &mut FactoryWorld) {
    assert!(
        called(world).contains(&format!("{} called:", crate::CHOSEN_AGENT)),
        "expected the chosen agent to have been called"
    );
}

#[then("pi has not been called")]
fn pi_has_not_been_called(world: &mut FactoryWorld) {
    assert!(
        !called(world).contains("pi called:"),
        "expected pi not to have been called"
    );
}

#[then("Tetris has been built in the target")]
fn tetris_has_been_built(world: &mut FactoryWorld) {
    let target = world.target.clone().expect("no target in the test setup");

    // The seed for this example names no language or start command, so run a
    // JavaScript project only when one is there. Otherwise the source alone
    // must show a built game.
    if let Some(project) = find_project(&target) {
        let frame = strip_ansi(&run_game(&project, "npm start"));

        assert!(
            !frame.contains("npm ERR!") && !frame.contains("npm error") && !frame.contains("Error:"),
            "expected npm start to run the game in {}, files:\n{}\ngot:\n{frame}",
            project.display(),
            files_in(&target)
        );
        assert!(
            !board_candidates(&frame).is_empty(),
            "expected the game to draw a board, files:\n{}\ngot:\n{frame}",
            files_in(&target)
        );
        return;
    }

    assert!(
        mentions_tetris(&target),
        "expected a built game under the target, files:\n{}",
        files_in(&target)
    );
}

/// Whether some source under the target implements Tetris, whatever the
/// language.
fn mentions_tetris(target: &std::path::Path) -> bool {
    let Ok(entries) = fs::read_dir(target) else {
        return false;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            if !matches!(
                path.file_name().and_then(|name| name.to_str()),
                Some("node_modules" | ".git" | ".factory" | "__pycache__")
            ) && mentions_tetris(&path)
            {
                return true;
            }
        } else if let Ok(text) = fs::read_to_string(&path) {
            let text = text.to_lowercase();
            if text.contains("tetris")
                && (text.contains("board") || text.contains("piece") || text.contains("score"))
            {
                return true;
            }
        }
    }
    false
}

/// The first folder with a `package.json` that has a start script, looking in
/// the target and then its subfolders. The agent decides the layout, so the
/// game need not sit at the target's root.
fn find_project(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    let package = dir.join("package.json");
    if let Ok(text) = fs::read_to_string(&package) {
        let json = serde_json::from_str::<serde_json::Value>(&text).ok()?;
        if json["scripts"]["start"].is_string() {
            return Some(dir.to_path_buf());
        }
    }

    let mut subfolders: Vec<_> = fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .filter(|path| {
            !matches!(
                path.file_name().and_then(|name| name.to_str()),
                Some("node_modules" | ".git" | ".factory")
            )
        })
        .collect();
    subfolders.sort();

    subfolders.into_iter().find_map(|folder| find_project(&folder))
}

/// The files under a folder, for a failure message.
fn files_in(target: &std::path::Path) -> String {
    fn walk(dir: &std::path::Path, base: &std::path::Path, listed: &mut String) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                if !matches!(
                    path.file_name().and_then(|name| name.to_str()),
                    Some("node_modules" | ".git" | ".factory")
                ) {
                    walk(&path, base, listed);
                }
            } else {
                let name = path.strip_prefix(base).unwrap_or(&path);
                listed.push_str(&format!("  {}\n", name.display()));
            }
        }
    }

    let mut listed = String::new();
    walk(target, target, &mut listed);
    if listed.is_empty() {
        listed.push_str("  (no files)\n");
    }
    listed
}

#[then(regex = r#"^"([^"]+)" in the target starts Tetris$"#)]
fn the_game_starts(world: &mut FactoryWorld, command: String) {
    let target = world.target.clone().expect("no target in the test setup");
    let frame = strip_ansi(&run_game(&target, &command));

    assert!(
        !frame.contains("npm ERR!") && !frame.contains("Error:"),
        "expected {command} to start the game, got:\n{frame}"
    );
    assert!(
        !board_candidates(&frame).is_empty(),
        "expected a board in what {command} printed, got:\n{frame}"
    );

    world.game_output = Some(frame);
}

#[then(regex = r#"^its board is (\d+) columns wide$"#)]
fn the_board_is_columns_wide(world: &mut FactoryWorld, columns: usize) {
    let frame = world
        .game_output
        .clone()
        .expect("the game has not been started");
    let found = board_candidates(&frame);

    // A cell can be one or two characters wide, and a renderer may leave a
    // one-character margin inside the border. So the right border is
    // `columns`, `columns * 2`, or `columns * 2 + 1` long.
    assert!(
        found.contains(&columns)
            || found.contains(&(columns * 2))
            || found.contains(&(columns * 2 + 1)),
        "expected a board {columns} columns wide, but found border widths {found:?} in:\n{frame}"
    );
}

/// Runs a command in the target under a terminal, so interactive games run
/// too, and returns what it printed.
fn run_game(target: &std::path::Path, command: &str) -> String {
    #[cfg(target_os = "macos")]
    let mut game = Command::new("script");
    #[cfg(target_os = "macos")]
    game.args(["-q", "/dev/null", "sh", "-c", command]);

    #[cfg(not(target_os = "macos"))]
    let mut game = Command::new("timeout");
    #[cfg(not(target_os = "macos"))]
    game.arg("5").arg("script").args(["-qec", command, "/dev/null"]);

    let output = game
        .current_dir(target)
        .stdin(Stdio::null())
        .output()
        .expect("cannot run the game");

    format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// Removes terminal control sequences, leaving the text the game printed.
fn strip_ansi(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            plain.push(c);
            continue;
        }
        match chars.next() {
            Some('[') => {
                for next in chars.by_ref() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
            Some(_) | None => {}
        }
    }
    plain
}

/// The candidate board widths in a rendered frame: horizontal rules are one
/// or two characters per cell, and a bordered row may separate every cell.
fn board_candidates(frame: &str) -> Vec<usize> {
    let mut found = Vec::new();
    for line in frame.lines() {
        let run = longest_run(line, "-─═━");
        if run >= 3 {
            found.push(run);
        }

        let separators = line.chars().filter(|c| "+┬┳╦╤╥".contains(*c)).count();
        if separators >= 3 {
            found.push(separators - 1);
        }
    }
    found
}

fn longest_run(line: &str, of: &str) -> usize {
    let mut longest = 0;
    let mut current = 0;
    for c in line.chars() {
        if of.contains(c) {
            current += 1;
            longest = longest.max(current);
        } else {
            current = 0;
        }
    }
    longest
}

fn called(world: &FactoryWorld) -> String {
    let log = fs::read_to_string(world.agent_calls()).unwrap_or_default();
    assert!(!log.is_empty(), "expected an agent to have been called, got:\n{log}");
    log
}
