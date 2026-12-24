export function FlowMark({ size = "small" }: { size?: "small" | "large" }) {
  return (
    <span className={`fl-mark fl-mark-${size}`} aria-hidden="true">
      <i className="fl-puff" />
      <i className="fl-puff" />
      <i className="fl-puff" />
    </span>
  );
}
