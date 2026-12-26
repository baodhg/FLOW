import type { ReactNode } from "react";
import { CheckIcon, CloseIcon, MinusIcon, UnlinkIcon } from "../kit";
import type { ModelMarkState } from "../modelState";

const GLYPHS: Record<ModelMarkState, ReactNode> = {
  ready: <CheckIcon />,
  loading: <i className="model-mark-spin" />,
  unreachable: <UnlinkIcon />,
  failed: <CloseIcon />,
  checking: <MinusIcon />,
};

export const ModelMark = ({ state }: { state: ModelMarkState }) => (
  <span className="model-mark" data-model={state} aria-hidden="true">
    {GLYPHS[state]}
  </span>
);
