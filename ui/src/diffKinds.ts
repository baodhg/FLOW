import type { DiffFile, DiffReport } from "./core";

const IMAGE = /\.(png|jpe?g|gif|webp|ico|avif)$/i;
const UNREAD = ["binary", "not_text", "too_large"];
const POINTER = /^Subproject commit [0-9a-f]{40,64}(-dirty)?$/;

export const isImage = ({ path, reason }: { path: string; reason?: string }) => reason !== undefined && UNREAD.includes(reason) && IMAGE.test(path);

export const imagesOf = ({ omitted }: Pick<DiffReport, "omitted">) => omitted.filter(isImage);

export function isSubmodule(file: Pick<DiffFile, "hunks"> | undefined): boolean {
  return file?.hunks.length === 1 && file.hunks[0]!.lines.every(({ text }) => POINTER.test(text));
}
