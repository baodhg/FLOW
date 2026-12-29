import { useEffectEvent, useId, useLayoutEffect, useRef, useState } from "react";
import { animate } from "motion/mini";
import type { AgentSession } from "../core";
import { AgentBrandIcon, CheckIcon, SendIcon } from "../kit";
import { ProviderMark } from "./AgentParts";
import { t } from "../language";
import { sessionNumber } from "../format";
import "./handoff-relay.css";

interface RelayProps {
  origin: AgentSession;
  options: AgentSession[];
  selected?: AgentSession;
  unavailable?: { agent: AgentSession; reason: string };
  locked: boolean;
  transferring: boolean;
  onSelect: (agent: AgentSession) => void;
  onFinish: () => void;
}

function AgentLabel({ agent }: { agent: AgentSession }) {
  return (
    <>
      <AgentBrandIcon family={agent.family} size={22} />
      <span>
        <b>{agent.name}<ProviderMark provider={agent.provider} /></b>
        <small>{agent.provider}</small>
      </span>
      <code>{sessionNumber(agent.id)}</code>
    </>
  );
}

const ROW_HEIGHT = 60;
const targetY = (index: number) => (index + 0.5) * ROW_HEIGHT;

function Flight({ transferring, onFinish }: { transferring: boolean; onFinish: () => void }) {
  const dot = useRef<HTMLSpanElement>(null);
  const finish = useEffectEvent(onFinish);

  useLayoutEffect(() => {
    const node = dot.current!;
    const moving = node.parentElement!.querySelector<SVGPathElement>(".relay-active");
    const media = matchMedia("(prefers-reduced-motion: reduce)");
    if (!moving || media.matches || node.closest('[data-motion="reduce"]')) {
      finish();
      return;
    }
    const duration = transferring ? 0.58 : 0.42;
    const length = moving.getTotalLength();
    const scale = node.parentElement!.clientWidth / 160;
    const points = Array.from({ length: 31 }, (_, i) => {
      const { x, y } = moving.getPointAtLength((length * i) / 30);
      return `translate(${x * scale}px, ${y}px) translate(-50%, -50%)`;
    });
    let live = true;
    const done = () => {
      if (!live) return;
      live = false;
      finish();
    };
    const flight = animate(node, { transform: points, opacity: [0, 1, 1, 1, 1, 0] }, { duration, ease: "easeInOut" });
    flight.then(done);
    const timer = window.setTimeout(done, duration * 1000 + 240);
    media.addEventListener("change", done);
    return () => {
      live = false;
      window.clearTimeout(timer);
      media.removeEventListener("change", done);
      flight.stop();
    };
  }, [transferring]);

  return <span className="relay-flight" ref={dot}>{transferring && <SendIcon />}</span>;
}

export function HandoffRelay({ origin, options, selected, unavailable, locked, transferring, onSelect, onFinish }: RelayProps) {
  const marker = useId().replace(/[^a-zA-Z0-9]/g, "");
  const [moving, setMoving] = useState<number>();
  const index = options.findIndex((option) => option.id === selected?.id);
  const height = ROW_HEIGHT * (options.length + (unavailable ? 1 : 0));
  const connecting = !locked && selected && moving === selected.id;
  useLayoutEffect(() => {
    if (locked || !selected) setMoving(undefined);
  }, [locked, selected]);

  return (
    <div className="relay" data-transferring={transferring || undefined}>
      <div className="relay-side">
        <small>{t("holdsTheTask")}</small>
        <div className="relay-card"><AgentLabel agent={origin} /></div>
      </div>
      <div className="relay-lines" aria-hidden="true" style={{ height }}>
        <svg width="100%" height={height} viewBox={`0 0 160 ${height}`} preserveAspectRatio="none">
          <defs>
            {["idle", "active"].map((state) => (
              <marker id={marker + state} key={state} markerUnits="userSpaceOnUse" markerWidth="10" markerHeight="14" refX="8" refY="7" orient="auto">
                <path d="M2 2 L8 7 L2 12" fill="none" stroke={state === "idle" ? "var(--fl-muted)" : "var(--fl-accent-ink)"} strokeWidth="2" />
              </marker>
            ))}
          </defs>
          {unavailable && <path pathLength="1" d={`M 6 ${height / 2} L 152 ${targetY(options.length)}`} className="relay-idle" />}
          {options.map((agent, i) => {
            const y = targetY(i);
            const state = i === index ? "active" : "idle";
            return (
              <path
                key={agent.id}
                d={`M 6 ${height / 2} C 80 ${height / 2} 80 ${y} 152 ${y}`}
                fill="none"
                pathLength="1"
                className={`relay-${state}`}
                markerEnd={`url(#${marker + state})`}
              />
            );
          })}
        </svg>
        {selected && (transferring || connecting) && (
          <Flight
            key={`${selected.id}-${index}-${height}`}
            transferring={transferring}
            onFinish={transferring ? onFinish : () => setMoving(undefined)}
          />
        )}
      </div>
      <div className="relay-side">
        <small>{t("recipient")}</small>
        <div role="radiogroup" aria-label={t("assignToAgent")}>
          {options.map((agent, i) => (
            <button
              key={agent.id}
              type="button"
              role="radio"
              aria-checked={i === index}
              disabled={locked}
              tabIndex={i === Math.max(index, 0) ? 0 : -1}
              className="relay-card"
              onClick={() => {
                if (i !== index) {
                  setMoving(agent.id);
                  onSelect(agent);
                }
              }}
              onKeyDown={(event) => {
                if (!["ArrowDown", "ArrowUp", "ArrowRight", "ArrowLeft"].includes(event.key)) return;
                event.preventDefault();
                const step = event.key === "ArrowDown" || event.key === "ArrowRight" ? 1 : -1;
                const target = event.currentTarget.parentElement!.children[(i + step + options.length) % options.length] as HTMLButtonElement;
                target.focus();
                target.click();
              }}
            >
              <AgentLabel agent={agent} />
              {i === index && (transferring ? <SendIcon /> : <CheckIcon />)}
            </button>
          ))}
        </div>
        {unavailable && (
          <div className="relay-card" role="status">
            <AgentBrandIcon family={unavailable.agent.family} size={22} />
            <span>
              <b>{unavailable.agent.name} {sessionNumber(unavailable.agent.id)}</b>
              <small>{unavailable.reason}</small>
            </span>
          </div>
        )}
      </div>
    </div>
  );
}
