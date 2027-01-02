import assert from "node:assert/strict";
import { test } from "node:test";
import type { Desk } from "./desk.ts";
import { GIT, LAUNCHER, REQUEST, closed, currentTab, onDesk, opened, pick, shows, start } from "./flows.ts";
import { COUNT_RENDERS, rendersWhile } from "./renders.ts";

const SEARCH = 'input[aria-label="Search code"]';
const QUESTION = 'textarea[aria-label="Question about the code"]';

const typing = (desk: Desk, selector: string) => desk.chrome.until(selector, `document.activeElement.matches(${JSON.stringify(selector)})`);
const valueOf = (desk: Desk, selector: string) => desk.chrome.evaluate<string>(`document.querySelector(${JSON.stringify(selector)}).value`);
const amount = (desk: Desk, selector: string, wanted: number) => desk.chrome.until(`${wanted} of ${selector}`, `document.querySelectorAll(${JSON.stringify(selector)}).length === ${wanted}`);
const tabs = (desk: Desk) => desk.chrome.evaluate<string[]>(`[...document.querySelectorAll(".ws-tab [role=tab]")].map(({ ariaLabel }) => ariaLabel)`);

async function choose(desk: Desk, row: string, item: string): Promise<void> {
  await desk.chrome.evaluate(`(${row}).dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 200, clientY: 200 }))`);
  await desk.chrome.until(item, `[...document.querySelectorAll(".fl-menu[data-context] [role=menuitem]")].some(({ innerText }) => innerText.includes(${JSON.stringify(item)}))`);
  await desk.chrome.evaluate(`[...document.querySelectorAll(".fl-menu[data-context] [role=menuitem]")].find(({ innerText }) => innerText.includes(${JSON.stringify(item)})).click()`);
  await desk.chrome.until("the menu to close", `!document.querySelector(".fl-menu[data-context]")`);
}

test("tìm mã rồi mở chỗ khớp, đổi bảng quay lại vẫn còn câu tìm và chỗ đang chọn", () => onDesk(async (desk) => {
  desk.write("repo/places.txt", "first needle\nsecond needle\n");
  await desk.chrome.press("Meta+Shift+f");
  await typing(desk, SEARCH);
  await desk.chrome.type("needle");
  await amount(desk, ".cs-hit", 2);
  await desk.chrome.press("Enter");
  await desk.chrome.until("the file", `document.querySelector(".ws-group .ws-tab-current")?.innerText.includes("places.txt")`);
  await amount(desk, '.cs-hit[aria-selected="true"]', 1);
  await desk.chrome.until("the hits in the file", `document.querySelector(".ws-group-body")?.innerText.includes("second needle") && document.querySelectorAll(".ws-group-body mark").length === 2`);
  await desk.chrome.press("Meta+Shift+e");
  await amount(desk, SEARCH, 0);
  await desk.chrome.press("Meta+Shift+f");
  await typing(desk, SEARCH);
  assert.equal(await valueOf(desk, SEARCH), "needle");
  await amount(desk, '.cs-hit[aria-selected="true"]', 1);
}));

test("câu hỏi đang gõ dở được giữ riêng cho từng worktree", () => onDesk(async (desk) => {
  await pick(desk, "Meta+p", "first");
  await currentTab(desk, "first");
  await desk.chrome.press("Control+Meta+i");
  await typing(desk, QUESTION);
  await desk.chrome.type("why first");
  await pick(desk, "Meta+p", "second");
  await desk.chrome.until("an empty question", `document.querySelector(${JSON.stringify(QUESTION)}).value === ""`);
  await desk.chrome.press("Meta+Shift+e");
  await amount(desk, QUESTION, 0);
  await pick(desk, "Meta+p", "first");
  await desk.chrome.press("Control+Meta+i");
  await typing(desk, QUESTION);
  assert.equal(await valueOf(desk, QUESTION), "why first");
}));

test("phím tắt chia nhóm, đóng tab, gập hai bên", () => onDesk(async (desk) => {
  await pick(desk, "Meta+p", "first");
  await currentTab(desk, "first");
  await amount(desk, ".ws-group", 1);
  await desk.chrome.press("Meta+\\");
  await amount(desk, ".ws-group", 2);
  await desk.chrome.press("Meta+w");
  await amount(desk, ".ws-group", 1);
  await amount(desk, ".ws-right", 1);
  await desk.chrome.press("Alt+Meta+b");
  await amount(desk, ".ws-right", 0);
  await desk.chrome.press("Meta+b");
  await desk.chrome.until("the sidebar to fold", `[...document.querySelectorAll("[data-new-agent]")].every((item) => !item.checkVisibility())`);
}));

test("menu của tab và của phiên làm đúng việc", () => onDesk(async (desk) => {
  await pick(desk, "Meta+p", "first");
  await currentTab(desk, "first");
  await start(desk, "alpha");
  await pick(desk, "Meta+p", "second");
  await currentTab(desk, "second");
  assert.equal((await tabs(desk)).length, 3);
  await choose(desk, `document.querySelector(".ws-tab-current")`, "Close other tabs");
  assert.equal((await tabs(desk)).length, 1);
  const row = `document.querySelector("button.ws-session")`;
  await choose(desk, row, "Open");
  await currentTab(desk, "alpha");
  await shows(desk, "ready /");
  await choose(desk, row, "Stop agent");
  await desk.chrome.until("the agent to stop", `${row}.ariaLabel.includes("Stopped")`);
}));

test("gõ trong hộp thoại không làm bảng hỏi mã đang mở chạy lại", () => onDesk(async (desk) => {
  await pick(desk, "Meta+p", "first");
  await currentTab(desk, "first");
  desk.write("worktrees/first/wanted.txt", "wanted\n");
  const places: [name: string, open: () => Promise<unknown>, field: string, close?: string][] = [
    ["search", () => desk.chrome.press("Meta+Shift+f"), SEARCH],
    ["ask", () => desk.chrome.press("Control+Meta+i"), QUESTION],
    ["request", () => pick(desk, "Meta+k", "Assign task"), `${REQUEST} textarea`, REQUEST],
    ["git", () => desk.chrome.press("Control+Shift+g"), `${GIT} textarea`, GIT],
  ];
  for (const [name, open, field, close] of places) {
    await open();
    await desk.chrome.until(field, `document.querySelector(${JSON.stringify(field)})`);
    await desk.chrome.evaluate(`document.querySelector(${JSON.stringify(field)}).focus()`);
    const rendered: Record<string, number>[] = [];
    for (const key of "typed") rendered.push(await rendersWhile(desk, () => desk.chrome.press(key)));
    assert.equal(await valueOf(desk, field), "typed", name);
    assert.ok(rendered.every((components) => Object.keys(components).length), `${name}: ${JSON.stringify(rendered)}`);
    const quiet = rendered.filter((components) => !components.Workspace);
    assert.ok(quiet.length >= 3, `${name}: ${JSON.stringify(rendered)}`);
    if (name === "ask") {
      assert.ok(quiet.some((components) => components.AskPanel), JSON.stringify(rendered));
    }
    if (!close) continue;
    await amount(desk, QUESTION, 1);
    assert.ok(quiet.every((components) => !components.AskPanel), `${name}: ${JSON.stringify(rendered)}`);
    assert.equal(await valueOf(desk, QUESTION), "typed", name);
    await desk.chrome.press("Escape");
    await closed(desk, close);
  }
  await desk.chrome.press("Meta+n");
  await opened(desk, LAUNCHER);
}, undefined, COUNT_RENDERS));
