import { useRef } from "react";

export interface MorphBox {
  width: number;
  height: number;
}

const OPEN = { duration: 250, easing: "cubic-bezier(0.23, 1, 0.32, 1)" };
const CLOSE = { duration: 150, easing: "cubic-bezier(0.4, 0, 0.6, 1)" };
const still = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

export function useMorph<T extends HTMLElement>(fade: string) {
  const panel = useRef<T>(null);
  const running = useRef<Animation[]>([]);
  const closing = useRef(false);

  const play = (from: MorphBox, forward: boolean, timing: KeyframeAnimationOptions) => {
    const box = panel.current;
    if (!box || still() || box.closest('[data-motion="reduce"]')) return [];
    const end = box.getBoundingClientRect();
    const shadow = getComputedStyle(box).boxShadow;
    const frames: [Element, Keyframe, Keyframe][] = [
      [box, { width: `${from.width}px`, height: `${from.height}px`, boxShadow: "none" }, { width: `${end.width}px`, height: `${end.height}px`, boxShadow: shadow }],
      ...[...box.querySelectorAll(fade)].map((element): [Element, Keyframe, Keyframe] => [element, { opacity: 0 }, { opacity: 1 }]),
    ];
    const animations = frames.map(([element, start, finish]) => element.animate(forward ? [start, finish] : [finish, start], { ...timing, fill: "both" }));
    box.dataset.moving = "";
    Promise.allSettled(animations.map((animation) => animation.finished)).then(() => {
      if (!box.getAnimations().some((animation) => animation.playState === "running")) delete box.dataset.moving;
    });
    return animations;
  };

  const grow = (from: MorphBox) => {
    closing.current = false;
    running.current.forEach((animation) => animation.cancel());
    running.current = play(from, true, OPEN);
    running.current.forEach((animation) => animation.finished.then(() => animation.cancel(), () => {}));
  };

  const shrink = (from: MorphBox, done: () => void) => {
    if (closing.current) return;
    closing.current = true;
    running.current.forEach((animation) => animation.cancel());
    const animations = play(from, false, CLOSE);
    running.current = animations;
    if (animations.length === 0) done();
    else Promise.all(animations.map((animation) => animation.finished)).then(done, () => {});
  };

  return { panel, closing, grow, shrink };
}
