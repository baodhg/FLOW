import { StatusIcon } from "./StatusIcon";

export type StepState = "done" | "current" | "waiting" | "failed";

export interface Step {
  id: string;
  label: string;
  target?: string;
  targetTip?: string;
  detail?: string;
  state: StepState;
}

interface StepListProps {
  label: string;
  steps: Step[];
  stateLabels: Record<StepState, string>;
  isGrowing?: boolean;
}

export function StepList({ label, steps, stateLabels, isGrowing }: StepListProps) {
  const current = steps.find((step) => step.state === "current");
  return (
    <div className="fl-steps-frame">
      <ol className="fl-steps" data-growing={isGrowing || undefined} aria-label={label}>
        {steps.map((step) => (
          <li key={step.id} data-state={step.state} aria-current={step.state === "current" ? "step" : undefined}>
            <StatusIcon state={step.state} />
            <span>
              {step.label}
              {step.target && <code data-tip={step.targetTip}>{step.target}</code>}
              <span className="fl-hidden">, {stateLabels[step.state]}</span>
            </span>
            {step.detail && <small>{step.detail}</small>}
          </li>
        ))}
      </ol>
      <span className="fl-hidden" role="status">{current && `${[current.label, current.target].filter(Boolean).join(" ")}, ${stateLabels.current}`}</span>
    </div>
  );
}
