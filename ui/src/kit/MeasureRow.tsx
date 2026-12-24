import { clamp } from "./classes";
import { Tag } from "./Tag";

interface MeasureRowProps {
  label: string;
  target: string;
  value: string;
  share: number;
  targetShare: number;
  passed: boolean;
  resultLabel: string;
}

export function MeasureRow({ label, target, value, share, targetShare, passed, resultLabel }: MeasureRowProps) {
  const tone = passed ? "pass" : "fail";
  return (
    <div className="fl-row fl-measure">
      <div>
        <b>{label}</b>
        <small>{target}</small>
      </div>
      <span className="fl-meter" data-tone={tone} aria-hidden="true">
        <i style={{ width: `${clamp(share, 0, 1) * 100}%` }} />
        <u style={{ left: `${clamp(targetShare, 0, 1) * 100}%` }} />
      </span>
      <span className="fl-number">{value}</span>
      <Tag tone={tone}>{resultLabel}</Tag>
    </div>
  );
}
