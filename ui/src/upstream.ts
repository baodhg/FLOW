import type { WorktreeChoice } from "./core";
import { count } from "./format.ts";
import { t } from "./language.ts";

type Place = Pick<WorktreeChoice, "kind" | "branch" | "upstream" | "is_upstream_gone" | "ahead" | "behind">;

export interface UpstreamMark {
  text: string;
  tip: string;
  isQuiet: boolean;
}

export function upstreamMark(place: Place, isRemoteUsed: boolean): UpstreamMark | undefined {
  if (place.kind === "folder" || place.branch === null) return;
  if (place.upstream === null) return isRemoteUsed ? { text: "local", tip: t("noUpstream"), isQuiet: true } : undefined;
  if (place.is_upstream_gone) return { text: "gone", tip: `${place.upstream}: gone`, isQuiet: true };
  const parts = [
    { arrow: "↑", commits: place.ahead, says: t("countCommitsAhead", { count: count(place.ahead) }) },
    { arrow: "↓", commits: place.behind, says: t("countCommitsBehind", { count: count(place.behind) }) },
  ].filter(({ commits }) => commits > 0);
  if (parts.length === 0) return;
  return { text: parts.map(({ arrow, commits }) => arrow + count(commits)).join(" "), tip: [place.upstream, ...parts.map(({ says }) => says)].join("\n"), isQuiet: false };
}
