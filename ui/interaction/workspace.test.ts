import assert from "node:assert/strict";
import { test } from "node:test";
import { GIT, LAUNCHER, PALETTE, REQUEST, closed, currentTab, focused, onDesk, opened, pick, reach, shows, start, typesIntoTerminal } from "./flows.ts";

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
