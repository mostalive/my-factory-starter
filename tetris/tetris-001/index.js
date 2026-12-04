#!/usr/bin/env node

const WIDTH = 10;
const HEIGHT = 20;
const RESET = "\x1b[0m";
const DIM = "\x1b[2m";
const BOLD = "\x1b[1m";
const WHITE = "\x1b[97m";
const BORDER = "\x1b[36m";
const COLORS = {
  I: "\x1b[96m",
  O: "\x1b[93m",
  T: "\x1b[95m",
  S: "\x1b[92m",
  Z: "\x1b[91m",
  J: "\x1b[94m",
  L: "\x1b[33m",
};

const shapes = {
  I: ["....", "IIII", "....", "...."],
  O: [".OO.", ".OO.", "....", "...."],
  T: [".T..", "TTT.", "....", "...."],
  S: [".SS.", "SS..", "....", "...."],
  Z: ["ZZ..", ".ZZ.", "....", "...."],
  J: ["J...", "JJJ.", "....", "...."],
  L: ["..L.", "LLL.", "....", "...."],
};
const types = Object.keys(shapes);
const board = Array.from({ length: HEIGHT }, () => Array(WIDTH).fill(null));
let active = null;
let lines = 0;
let score = 0;
let paused = false;
let gameOver = false;
let running = true;
let timer;

function level() {
  return Math.floor(lines / 10) + 1;
}

function dropDelay() {
  return Math.max(90, 700 - (level() - 1) * 55);
}

function restartTimer() {
  clearInterval(timer);
  timer = setInterval(tick, dropDelay());
}

function matrix(type, rotation) {
  let result = shapes[type].map((row) => row.split("").map((cell) => (cell === "." ? null : cell)));
  for (let turn = 0; turn < rotation; turn++) {
    result = result[0].map((_, x) => result.map((row) => row[x]).reverse());
  }
  return result;
}

function cells(piece = active) {
  if (!piece) return [];
  const result = [];
  matrix(piece.type, piece.rotation).forEach((row, y) => row.forEach((value, x) => {
    if (value) result.push({ x: piece.x + x, y: piece.y + y });
  }));
  return result;
}

function collides(piece) {
  return cells(piece).some(({ x, y }) =>
    x < 0 || x >= WIDTH || y >= HEIGHT || (y >= 0 && board[y][x])
  );
}

function spawn() {
  active = { type: types[Math.floor(Math.random() * types.length)], rotation: 0, x: 3, y: 0 };
  if (collides(active)) {
    gameOver = true;
    clearInterval(timer);
  }
}

function move(dx, dy) {
  if (paused || gameOver) return false;
  const candidate = { ...active, x: active.x + dx, y: active.y + dy };
  if (collides(candidate)) return false;
  active = candidate;
  return true;
}

function rotate() {
  if (paused || gameOver) return;
  const candidate = { ...active, rotation: (active.rotation + 1) % 4 };
  // Small wall kicks make rotations near either wall feel natural.
  for (const nudge of [0, -1, 1, -2, 2]) {
    const kicked = { ...candidate, x: candidate.x + nudge };
    if (!collides(kicked)) {
      active = kicked;
      return;
    }
  }
}

function lock() {
  cells().forEach(({ x, y }) => {
    if (y >= 0) board[y][x] = active.type;
  });
  let clearedThisTurn = 0;
  for (let y = HEIGHT - 1; y >= 0; y--) {
    if (board[y].every(Boolean)) {
      board.splice(y, 1);
      board.unshift(Array(WIDTH).fill(null));
      lines += 1;
      clearedThisTurn += 1;
      y += 1;
    }
  }
  if (clearedThisTurn > 0) {
    score += [0, 100, 300, 500, 800][clearedThisTurn] * level();
  }
  spawn();
  restartTimer();
}

function tick() {
  if (!move(0, 1) && !paused && !gameOver) lock();
  render();
}

function cell(value, ghost = false) {
  if (!value) return "  ";
  if (ghost) return `${DIM}${COLORS[value]}░░${RESET}`;
  return `${BOLD}${COLORS[value]}██${RESET}`;
}

// Keep the inside of the frame exactly 20 columns wide. ANSI color codes do
// not count as terminal columns, so apply styling outside the padded text.
function frameLine(text, style = "") {
  const content = text.slice(0, 20).padEnd(20);
  return `${BORDER}║${RESET}${style}${content}${RESET}${BORDER}║${RESET}`;
}

function landingCells() {
  if (!active) return [];
  let landing = { ...active };
  while (!collides({ ...landing, y: landing.y + 1 })) landing.y += 1;
  return cells(landing);
}

function render() {
  const visible = board.map((row) => row.slice());
  const ghost = new Set();
  if (active && !gameOver) {
    landingCells().forEach(({ x, y }) => {
      if (y >= 0 && y < HEIGHT && x >= 0 && x < WIDTH && !visible[y][x]) {
        ghost.add(`${x},${y}`);
      }
    });
    cells().forEach(({ x, y }) => {
      if (y >= 0 && y < HEIGHT && x >= 0 && x < WIDTH) visible[y][x] = active.type;
    });
  }
  const title = gameOver
    ? ` GAME OVER  ${score} pts`
    : ` TETRIS  L${level()}  ${String(score).padStart(5, "0")}`;
  const controls = paused ? " P paused (P resume)" : " ←→ move ↑ turn P pause";
  const linesToDraw = [
    `${BORDER}╔════════════════════╗${RESET}`,
    frameLine(title, WHITE),
    ...visible.map((row, y) => `${BORDER}║${RESET}${row.map((value, x) =>
      cell(value, ghost.has(`${x},${y}`) && !value)).join("")}${BORDER}║${RESET}`),
    frameLine(controls, DIM),
    `${BORDER}╚════════════════════╝${RESET}`,
  ];
  process.stdout.write("\x1b[2J\x1b[H" + linesToDraw.join("\n") + "\n");
}

function shutdown() {
  if (!running) return;
  running = false;
  clearInterval(timer);
  if (process.stdin.isTTY) process.stdin.setRawMode(false);
  process.stdin.pause();
  process.stdout.write("\n");
}

function handleKey(key) {
  if (key === "q" || key === "\u0003") return shutdown();
  if (key === "p") {
    if (!gameOver) paused = !paused;
    return render();
  }
  if (gameOver || paused) return;
  if (key === "\u001b[A" || key === "w") rotate();
  else if (key === "\u001b[D" || key === "a") move(-1, 0);
  else if (key === "\u001b[C" || key === "d") move(1, 0);
  else if (key === "\u001b[B" || key === "s") {
    if (move(0, 1)) score += 1;
    render();
  }
  else if (key === " ") {
    let distance = 0;
    while (move(0, 1)) distance += 1;
    score += distance * 2;
    lock();
    render();
  }
  else return;
  render();
}

spawn();
render();
restartTimer();
if (process.stdin.isTTY) {
  process.stdin.setRawMode(true);
  process.stdin.resume();
  process.stdin.setEncoding("utf8");
  process.stdin.on("data", handleKey);
}
process.on("SIGINT", shutdown);
