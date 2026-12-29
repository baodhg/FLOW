import { useRef } from "react";

export type StatusIconState = "done" | "current" | "waiting" | "failed" | "idle";

export function StatusIcon({ state }: { state: StatusIconState }) {
  const previous = useRef(state);
  const rising = useRef(false);
  if (previous.current !== state) {
    rising.current = previous.current === "current" && state === "done";
    previous.current = state;
  }
  return (
    <span
      className="fl-status"
      data-status={state}
      data-rise={rising.current || undefined}
      aria-hidden="true"
      onAnimationEnd={(event) => {
        if (event.animationName !== "fl-rise") return;
        rising.current = false;
        event.currentTarget.removeAttribute("data-rise");
      }}
    >
      <span className="fl-status-spin">
        <svg viewBox="0 0 20 20">
          <circle className="fl-status-ring" cx="10" cy="10" r="6.5" pathLength="1" />
        </svg>
      </span>
      <svg viewBox="0 0 20 20">
        <circle className="fl-status-track" cx="10" cy="10" r="6.5" />
        <path className="fl-status-tick" d="M6.6 10.4l2.3 2.3 4.6-5" pathLength="1" />
        <path className="fl-status-cross" d="M7.2 7.2l5.6 5.6M12.8 7.2l-5.6 5.6" />
        <path className="fl-status-dash" d="M7 10h6" />
        <circle className="fl-status-dot" cx="10" cy="10" r="1" />
      </svg>
    </span>
  );
}
