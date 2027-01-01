import assert from "node:assert/strict";
import { Desk } from "./desk.ts";

export const LAUNCHER = ".ws-launch-layer";
export const REQUEST = ".aw-request";
export const GIT = 'dialog[aria-label="Git"]';
export const PALETTE = '[role="option"][aria-selected="true"]';
const MOST_TABS = 80;

export async function onDesk(act: (desk: Desk) => Promise<void>, expected?: RegExp, before?: string): Promise<void> {
  const desk = await Desk.open(before);
  try {
    await act(desk);
    assert.deepEqual(desk.chrome.problems.filter((problem) => !expected?.test(problem)), []);
  } finally {
    await desk.close();
  }
}

export const focused = (desk: Desk) => desk.chrome.evaluate<string>(`(({ tagName, ariaLabel, textContent }) => [tagName, ariaLabel ?? textContent.trim().slice(0, 40)].join(" "))(document.activeElement)`);
export const opened = (desk: Desk, selector: string) => desk.chrome.until(selector, `document.querySelector(${JSON.stringify(selector)})?.contains(document.activeElement)`);
export const closed = (desk: Desk, selector: string) => desk.chrome.until(`${selector} to close`, `!document.querySelector(${JSON.stringify(selector)})`);
export const currentTab = (desk: Desk, name: string) => desk.chrome.until(`the tab ${name}`, `!document.activeElement.matches("input") && document.querySelector(".ws-group .ws-tab-current")?.innerText.includes(${JSON.stringify(name)})`);
export const shows = (desk: Desk, text: string) => desk.chrome.until(`the terminal to show ${text}`, `[...document.querySelectorAll(".ws-group .xterm-rows")].some((rows) => rows.offsetParent && rows.textContent.replaceAll("\\u00a0", " ").includes(${JSON.stringify(text)}))`);
export const typesIntoTerminal = (desk: Desk) => desk.chrome.until("the terminal to take the keys", `document.activeElement.matches(".ws-group .xterm-helper-textarea")`);

export async function pick(desk: Desk, opening: string, text: string): Promise<void> {
  await desk.chrome.press(opening);
  await desk.chrome.until("the list", `document.activeElement.matches("input[role=combobox], [role=dialog] input, .fl-palette input")`);
  await desk.chrome.type(text);
  await desk.chrome.until(text, `document.querySelector(${JSON.stringify(PALETTE)})?.innerText.toLowerCase().includes(${JSON.stringify(text.toLowerCase())})`);
  await desk.chrome.press("Enter");
  await closed(desk, ".fl-palette");
}

export async function start(desk: Desk, agent: string): Promise<void> {
  await desk.chrome.press("Meta+n");
  await opened(desk, LAUNCHER);
  await reach(desk, agent, "Arrow");
  await desk.chrome.press("Enter");
  await closed(desk, LAUNCHER);
  await currentTab(desk, agent);
  await shows(desk, "ready /");
  await desk.chrome.until(`the worktree of ${agent}`, `[...document.querySelectorAll("[data-new-agent]")].some(({ parentElement }) => parentElement.innerText.includes(${JSON.stringify(`agent/${agent}-1`)}))`);
}

export async function reach(desk: Desk, name: string, by: "Tab" | "Arrow" = "Tab"): Promise<void> {
  const seen = [];
  for (let step = 0; step < MOST_TABS; step += 1) {
    const now = await focused(desk);
    if (now.includes(name)) return;
    seen.push(now);
    await desk.chrome.press(by === "Tab" ? "Tab" : "ArrowDown");
  }
  assert.fail(`no key reaches ${name}: ${[...new Set(seen)].join(", ")}`);
}
