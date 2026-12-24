import { StatusIcon } from "./StatusIcon";

export type StepState = "done" | "current" | "waiting" | "failed";

export interface Step {
  id: string;
  label: string;
  detail?: string;
  state: StepState;
}

interface StepListProps {
  label: string;
  steps: Step[];
  stateLabels: Record<StepState, string>;
}

export function StepList({ label, steps, stateLabels }: StepListProps) {
  const current = steps.find((step) => step.state === "current");
  return (
    <div className="fl-steps-frame">
      <ol className="fl-steps" aria-label={label}>
        {steps.map((step) => (
          <li key={step.id} data-state={step.state} aria-current={step.state === "current" ? "step" : undefined}>
            <StatusIcon state={step.state} />
            <span>
              {step.label}
              <span className="fl-hidden">, {stateLabels[step.state]}</span>
            </span>
            {step.detail && <small>{step.detail}</small>}
          </li>
        ))}
      </ol>
      <span className="fl-hidden" role="status">{current && `${current.label}, ${stateLabels.current}`}</span>
    </div>
  );
}
