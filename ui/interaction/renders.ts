import type { Desk } from "./desk.ts";

declare const window: { rendered: Record<string, number>; __REACT_DEVTOOLS_GLOBAL_HOOK__: object };

interface Fiber {
  tag: number;
  type: { name?: string } | null;
  flags: number;
  alternate: Fiber | null;
  child: Fiber | null;
  sibling: Fiber | null;
}

function watch() {
  const FUNCTION = 0;
  const PERFORMED_WORK = 1;
  const visit = (fiber: Fiber | null) => {
    for (let next = fiber; next; next = next.sibling) {
      const before = next.alternate;
      const name = next.tag === FUNCTION ? next.type?.name : undefined;
      if (name && next.flags & PERFORMED_WORK) window.rendered[name] = (window.rendered[name] ?? 0) + 1;
      if (!before || before.child !== next.child) visit(next.child);
    }
  };
  window.rendered = {};
  window.__REACT_DEVTOOLS_GLOBAL_HOOK__ = {
    supportsFiber: true,
    renderers: new Map(),
    inject: () => 1,
    onCommitFiberRoot: (_: number, root: { current: Fiber }) => visit(root.current),
    onCommitFiberUnmount: () => undefined,
  };
}

export const COUNT_RENDERS = `(${watch})()`;

const settled = (desk: Desk) => desk.chrome.evaluate(`new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve, 50)))`);

export async function rendersWhile(desk: Desk, act: () => Promise<void>): Promise<Record<string, number>> {
  await settled(desk);
  await desk.chrome.evaluate(`window.rendered = {}`);
  await act();
  await settled(desk);
  return desk.chrome.evaluate(`window.rendered`);
}
