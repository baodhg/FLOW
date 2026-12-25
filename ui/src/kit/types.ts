import type { ReactNode } from "react";

export type Tone = "pass" | "fail" | "idle";

export interface Hit {
  path: string;
  start_line: number;
  end_line: number;
  score: number;
  text: string;
}

export interface Command {
  id: string;
  label: string;
  group: string;
  icon: ReactNode;
  shortcut?: string;
}

export interface ErrorBody {
  code: string;
  message: string;
  hint: string | null;
  causes: string[];
}

export interface ShellLayout {
  width: number;
  collapsed: boolean;
}

export interface SplitLayout {
  ratio: number;
  flipped: boolean;
}
