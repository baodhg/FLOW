import { useRef } from "react";

const STAGGER = 28;

export function RollingNumber({ value }: { value: string }) {
  const turn = useRef({ from: value, to: value });
  if (turn.current.to !== value) turn.current = { from: turn.current.to, to: value };
  const { from } = turn.current;
  const shift = from.length - value.length;
  return (
    <span className="fl-roll">
      <span className="fl-hidden">{value}</span>
      <span key={`${from}-${value}`} aria-hidden="true">
        {[...value].map((sign, index) => {
          const old = from[index + shift];
          const delay = { animationDelay: `${index * STAGGER}ms` };
          return (
            <i key={value.length - index}>
              {old !== sign && old && <s style={delay}>{old}</s>}
              {old === sign ? sign : <b style={delay}>{sign}</b>}
            </i>
          );
        })}
      </span>
    </span>
  );
}
