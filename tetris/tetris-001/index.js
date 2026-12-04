#!/usr/bin/env node

const WIDTH = 10;
const HEIGHT = 20;
const RESET = "\x1b[0m";
const DIM = "\x1b[2m";
const CYAN = "\x1b[36m";
const WHITE = "\x1b[97m";

let paused = false;
let running = true;
const board = Array.from({ length: HEIGHT }, () => Array(WIDTH).fill(" "));

function cell(value) {
  return value === " " ? "  " : `${CYAN}██${RESET}`;
}

function render() {
  const lines = [
    `${CYAN}╔════════════════════╗${RESET}`,
    `${CYAN}║${RESET} ${WHITE}T E T R I S${RESET}  Score: 0 ${CYAN}║${RESET}`,
    ...board.map((row) => `${CYAN}║${RESET}${row.map(cell).join("")}${CYAN}║${RESET}`),
    `${CYAN}║${RESET} ${DIM}←→ move  ↑ turn  P pause Q quit${RESET}${CYAN}║${RESET}`,
    `${CYAN}╚════════════════════╝${RESET}`,
  ];

  process.stdout.write("\x1b[2J\x1b[H" + lines.join("\n") + "\n");
  if (paused) process.stdout.write(`${DIM}Paused — press p to resume${RESET}\n`);
}

function shutdown() {
  if (!running) return;
  running = false;
  if (process.stdin.isTTY) process.stdin.setRawMode(false);
  process.stdin.pause();
  process.stdout.write("\n");
}

render();
if (process.stdin.isTTY) {
  process.stdin.setRawMode(true);
  process.stdin.resume();
  process.stdin.setEncoding("utf8");
  process.stdin.on("data", (key) => {
    if (key === "q" || key === "\u0003") shutdown();
    else if (key === "p") {
      paused = !paused;
      render();
    }
  });
}
process.on("SIGINT", shutdown);
