import { contextExcerpt } from "./agentWorkflow.ts";
import type { ContextAttachment } from "./agentWorkflow.ts";
import { withOrigins } from "./contextOrigin.ts";
import type { ReadTree } from "./contextOrigin.ts";
import { failureReason } from "./core.ts";

export interface StaleContext {
  index: number;
  current?: ContextAttachment;
  problem?: string;
}

type ReadLines = (file: string) => Promise<string[]>;

const isAt = (lines: string[], start: number, wanted: string[]): boolean => start >= 0 && start + wanted.length <= lines.length && wanted.every((line, offset) => lines[start + offset] === line);

function onlyPlace(lines: string[], wanted: string[]): number | undefined {
  const starts = lines.flatMap((line, start) => (line === wanted[0] && isAt(lines, start, wanted) ? [start] : []));
  return starts.length === 1 ? starts[0] : undefined;
}

function currentSpan({ first, lines: picked }: ContextAttachment, lines: string[]): [number, number] {
  const start = first - 1;
  if (isAt(lines, start, picked)) return [start, start + picked.length];
  const moved = onlyPlace(lines, picked);
  if (moved !== undefined) return [moved, moved + picked.length];
  const top = onlyPlace(lines, picked.slice(0, 1));
  const bottom = onlyPlace(lines, picked.slice(-1));
  if (picked.length > 1 && top !== undefined && bottom !== undefined && bottom > top) return [top, bottom + 1];
  return [start, start + picked.length];
}

function currentOf(attachment: ContextAttachment, lines: string[]): ContextAttachment {
  if (attachment.isWhole) return { ...attachment, lines };
  const [start, end] = currentSpan(attachment, lines);
  return { ...attachment, first: start + 1, lines: lines.slice(start, end) };
}

const isUnchanged = (picked: ContextAttachment, current: ContextAttachment): boolean =>
  picked.isWhole ? contextExcerpt(picked).content === contextExcerpt(current).content : picked.lines.length === current.lines.length && isAt(current.lines, 0, picked.lines);

export async function recheckContext(attachments: ContextAttachment[], read: ReadLines): Promise<{ attachments: ContextAttachment[]; stale: StaleContext[] }> {
  const checked = await Promise.all(
    attachments.map(async (attachment, index): Promise<{ attachment: ContextAttachment; stale?: StaleContext }> => {
      if (attachment.file === undefined || attachment.isKept) return { attachment };
      try {
        const current = currentOf(attachment, await read(attachment.file));
        return isUnchanged(attachment, current) ? { attachment: current } : { attachment, stale: { index, current } };
      } catch (reason) {
        return { attachment, stale: { index, problem: failureReason(reason) } };
      }
    }),
  );
  return { attachments: checked.map(({ attachment }) => attachment), stale: checked.flatMap(({ stale }) => stale ?? []) };
}

export async function currentContext(attachments: ContextAttachment[], read: ReadLines, readTree: ReadTree): Promise<{ attachments: ContextAttachment[]; stale: StaleContext[] }> {
  const before = await recheckContext(attachments, read);
  const after = await recheckContext(await withOrigins(before.attachments, readTree), read);
  const changed = new Set([...before.stale, ...after.stale].map(({ index }) => index));
  return {
    attachments: after.attachments.map((attachment, index) => (changed.has(index) ? attachments[index]! : attachment)),
    stale: [...changed].sort((a, b) => a - b).map((index) => (after.stale.find((item) => item.index === index) ?? before.stale.find((item) => item.index === index))!),
  };
}

export const keepPicked = (attachment: ContextAttachment): ContextAttachment => ({ ...attachment, isKept: true });
