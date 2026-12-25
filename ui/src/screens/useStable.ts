import { useCallback, useLayoutEffect, useRef } from "react";

export function useStable<Input extends unknown[], Output>(action: (...input: Input) => Output): (...input: Input) => Output {
  const latest = useRef(action);
  useLayoutEffect(() => {
    latest.current = action;
  });
  return useCallback((...input: Input) => latest.current(...input), []);
}
