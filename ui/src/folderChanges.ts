import type { ChangedFile } from "./core";
import { t } from "./language.ts";
import { sessionNumber } from "./format.ts";

export interface ChangedRow extends ChangedFile {
  agents: string[];
}

export function changedRows(files: ChangedFile[], sessions: { id: number; name: string }[]): ChangedRow[] {
  return [...files]
    .sort((left, right) => right.changed_at - left.changed_at)
    .map((file) => ({ ...file, agents: file.sessions.map((id) => sessions.find((session) => session.id === id)?.name ?? t("sessionId", { id: sessionNumber(id) })) }));
}
