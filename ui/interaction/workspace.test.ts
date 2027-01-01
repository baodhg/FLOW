import assert from "node:assert/strict";
import { test } from "node:test";
import { Desk } from "./desk.ts";

const LAUNCHER = ".ws-launch-layer";
const REQUEST = ".aw-request";
const GIT = 'dialog[aria-label="Git"]';
const PALETTE = '[role="option"][aria-selected="true"]';
const MOST_TABS = 80;

async function onDesk(act: (desk: Desk) => Promise<void>, expected?: RegExp): Promise<void> {
  const desk = await Desk.open();
  try {
    await act(desk);
    assert.deepEqual(desk.chrome.problems.filter((problem) => !expected?.test(problem)), []);
  } finally {
    await desk.close();
  }
}

const focused = (desk: Desk) => desk.chrome.evaluate<string>(`(({ tagName, ariaLabel, textContent }) => [tagName, ariaLabel ?? textContent.trim().slice(0, 40)].join(" "))(document.activeElement)`);
const opened = (desk: Desk, selector: string) => desk.chrome.until(selector, `document.querySelector(${JSON.stringify(selector)})?.contains(document.activeElement)`);
const closed = (desk: Desk, selector: string) => desk.chrome.until(`${selector} to close`, `!document.querySelector(${JSON.stringify(selector)})`);
const currentTab = (desk: Desk, name: string) => desk.chrome.until(`the tab ${name}`, `!document.activeElement.matches("input") && document.querySelector(".ws-group .ws-tab-current")?.innerText.includes(${JSON.stringify(name)})`);
const shows = (desk: Desk, text: string) => desk.chrome.until(`the terminal to show ${text}`, `[...document.querySelectorAll(".ws-group .xterm-rows")].some((rows) => rows.offsetParent && rows.textContent.replaceAll("\\u00a0", " ").includes(${JSON.stringify(text)}))`);
const typesIntoTerminal = (desk: Desk) => desk.chrome.until("the terminal to take the keys", `document.activeElement.matches(".ws-group .xterm-helper-textarea")`);

async function pick(desk: Desk, opening: string, text: string): Promise<void> {
  await desk.chrome.press(opening);
  await desk.chrome.until("the list", `document.activeElement.matches("input[role=combobox], [role=dialog] input, .fl-palette input")`);
  await desk.chrome.type(text);
  await desk.chrome.until(text, `document.querySelector(${JSON.stringify(PALETTE)})?.innerText.toLowerCase().includes(${JSON.stringify(text.toLowerCase())})`);
  await desk.chrome.press("Enter");
}

async function start(desk: Desk, agent: string): Promise<void> {
  await desk.chrome.press("Meta+n");
  await opened(desk, LAUNCHER);
  await reach(desk, agent, "Arrow");
  await desk.chrome.press("Enter");
  await closed(desk, LAUNCHER);
  await currentTab(desk, agent);
  await shows(desk, "ready /");
  await desk.chrome.until(`the worktree of ${agent}`, `[...document.querySelectorAll("[data-new-agent]")].some(({ parentElement }) => parentElement.innerText.includes(${JSON.stringify(`agent/${agent}-1`)}))`);
}

async function reach(desk: Desk, name: string, by: "Tab" | "Arrow" = "Tab"): Promise<void> {
  const seen = [];
  for (let step = 0; step < MOST_TABS; step += 1) {
    const now = await focused(desk);
    if (now.includes(name)) return;
    seen.push(now);
    await desk.chrome.press(by === "Tab" ? "Tab" : "ArrowDown");
  }
  assert.fail(`no key reaches ${name}: ${[...new Set(seen)].join(", ")}`);
}

test("mở worktree bằng phím, đóng bảng thì con trỏ về chỗ cũ", () => onDesk(async (desk) => {
  await pick(desk, "Meta+p", "second");
  await currentTab(desk, "second");
  const before = await focused(desk);
  await desk.chrome.press("Meta+p");
  await desk.chrome.until("the list", `document.activeElement.tagName === "INPUT"`);
  await desk.chrome.press("Escape");
  await desk.chrome.until("the same place", `document.activeElement.tagName !== "INPUT"`);
  assert.equal(await focused(desk), before);
}));

test("mở lại bảng khi bảng cũ đang thu lại thì ô tìm trống", () => onDesk(async (desk) => {
  await pick(desk, "Meta+p", "second");
  await desk.chrome.press("Meta+p");
  assert.equal(await desk.chrome.evaluate(`document.querySelector(".fl-palette input").value`), "");
  await desk.chrome.type("first");
  await desk.chrome.until("first", `document.querySelector(${JSON.stringify(PALETTE)})?.innerText.includes("first")`);
  await desk.chrome.press("Enter");
  await currentTab(desk, "first");
}));

test("mở agent xong gõ được ngay, chuyển qua lại giữa hai phiên bằng phím", () => onDesk(async (desk) => {
  await pick(desk, "Meta+p", "first");
  await currentTab(desk, "first");
  await start(desk, "alpha");
  await typesIntoTerminal(desk);
  await desk.chrome.type("to alpha");
  await desk.chrome.press("Enter");
  await shows(desk, "got <to alpha>");
  await start(desk, "beta");
  await typesIntoTerminal(desk);
  await desk.chrome.type("to beta");
  await desk.chrome.press("Enter");
  await shows(desk, "got <to beta>");
  await pick(desk, "Meta+p", "alpha");
  await currentTab(desk, "alpha");
  await shows(desk, "got <to alpha>");
  await typesIntoTerminal(desk);
}));

test("bỏ tạo phiên thì con trỏ về chỗ cũ và không có phiên nào", () => onDesk(async (desk) => {
  await pick(desk, "Meta+p", "first");
  await currentTab(desk, "first");
  await desk.chrome.until("a place to come back to", `document.activeElement !== document.body`);
  const before = await focused(desk);
  await desk.chrome.press("Meta+n");
  await opened(desk, LAUNCHER);
  await desk.chrome.press("Escape");
  await closed(desk, LAUNCHER);
  await desk.chrome.until("the same place", `document.activeElement !== document.body`);
  assert.equal(await focused(desk), before);
  assert.deepEqual(desk.git("repo", "worktree", "list", "--porcelain").match(/^branch .+$/gm), ["branch refs/heads/main", "branch refs/heads/first", "branch refs/heads/second"]);
}));

test("stage một tệp rồi commit chỉ bằng phím, tệp còn lại không vào commit", () => onDesk(async (desk) => {
  await pick(desk, "Meta+p", "first");
  await currentTab(desk, "first");
  const before = await focused(desk);
  desk.write("worktrees/first/wanted.txt", "wanted\n");
  desk.write("worktrees/first/other.txt", "other\n");
  await desk.chrome.press("Control+Shift+g");
  await opened(desk, GIT);
  await desk.chrome.until("both files", `["wanted.txt", "other.txt"].every((name) => document.querySelector(${JSON.stringify(GIT)}).innerText.includes(name))`);
  await reach(desk, "Stage Changes wanted.txt");
  await desk.chrome.press("Enter");
  await desk.chrome.until("the staged file", `[...document.querySelectorAll("button")].some(({ ariaLabel }) => ariaLabel === "Unstage Changes wanted.txt")`);
  await reach(desk, "Commit message");
  await desk.chrome.type("add the wanted file");
  await desk.chrome.press("Meta+Enter");
  await desk.chrome.until("the commit to finish", `![...document.querySelectorAll("button")].some(({ ariaLabel }) => ariaLabel === "Unstage Changes wanted.txt")`);
  assert.equal(desk.git("worktrees/first", "log", "-1", "--format=%s", "--name-only"), "add the wanted file\n\nwanted.txt");
  assert.equal(desk.git("worktrees/first", "status", "--porcelain"), "?? other.txt");
  await desk.chrome.press("Escape");
  await closed(desk, GIT);
  assert.equal(await focused(desk), before);
}));

test("giao việc cho agent bằng phím, con trỏ vào terminal để nhấn Enter", () => onDesk(async (desk) => {
  await pick(desk, "Meta+p", "first");
  await currentTab(desk, "first");
  await start(desk, "alpha");
  await pick(desk, "Meta+k", "Assign task");
  await opened(desk, REQUEST);
  await desk.chrome.type("explain the parser");
  await desk.chrome.press("Meta+Enter");
  await closed(desk, REQUEST);
  await shows(desk, "explain the parser");
  await typesIntoTerminal(desk);
  await desk.chrome.press("Enter");
  await shows(desk, "got <");
}));

test("mở hộp từ bảng lệnh rồi đóng thì con trỏ về tab đang xem", () => onDesk(async (desk) => {
  await pick(desk, "Meta+p", "first");
  await currentTab(desk, "first");
  for (const [command, dialog] of [["Assign task", REQUEST], ["Worktree Git", GIT]] as const) {
    await pick(desk, "Meta+k", command);
    await closed(desk, ".fl-palette");
    await opened(desk, dialog);
    await desk.chrome.press("Escape");
    await closed(desk, dialog);
    await desk.chrome.until(`the tab after ${command}`, `document.querySelector(".ws-group")?.contains(document.activeElement)`);
  }
}));

test("lõi chạy lại thì trang tự nối, agent còn nguyên và gõ tiếp được", () => onDesk(async (desk) => {
  await pick(desk, "Meta+p", "first");
  await currentTab(desk, "first");
  await start(desk, "alpha");
  await typesIntoTerminal(desk);
  await desk.chrome.type("before");
  await desk.chrome.press("Enter");
  await shows(desk, "got <before>");
  await desk.chrome.evaluate(`window.isBeforeRestart = true`);
  await desk.saved(`"kind":"agent"`);
  await desk.stopCore();
  await desk.startCore();
  await desk.chrome.until("the page to load again", `window.isBeforeRestart !== true`);
  await currentTab(desk, "alpha");
  await shows(desk, "got <before>");
  await typesIntoTerminal(desk);
  await desk.chrome.type("after");
  await desk.chrome.press("Enter");
  await shows(desk, "got <after>");
}, /ERR_CONNECTION_REFUSED|ERR_EMPTY_RESPONSE|ERR_INCOMPLETE_CHUNKED_ENCODING|ERR_CONNECTION_RESET/));

test("lỗi trang và lỗi console làm bài thử đỏ", async () => {
  await assert.rejects(onDesk((desk) => desk.chrome.evaluate(`new Promise((resolve) => { setTimeout(() => { throw new Error("broken page"); }); setTimeout(resolve, 100); })`)), /broken page/);
  await assert.rejects(onDesk((desk) => desk.chrome.evaluate(`console.error("broken console")`)), /broken console/);
});
