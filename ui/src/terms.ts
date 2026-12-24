export type Range = [start: number, end: number];

const PIECE = /\p{Lu}+(?!\p{Ll})\p{N}*|\p{Lu}?(?:(?![\p{Lu}])[\p{L}\p{N}])+/gu;

function folded(text: string): { text: string; origins: number[] } {
  let output = "";
  const origins: number[] = [];
  let at = 0;
  for (const char of text) {
    const plain = char.normalize("NFD").replace(/\p{M}/gu, "").replace("đ", "d").replace("Đ", "D");
    for (let index = 0; index < plain.length; index += 1) origins.push(at);
    output += plain;
    at += char.length;
  }
  origins.push(text.length);
  return { text: output, origins };
}

export function queryTerms(query: string): Set<string> {
  return new Set([...folded(query).text.matchAll(PIECE)].map(([piece]) => piece.toLowerCase()));
}

export function markedRanges(text: string, terms: Set<string>): Range[] {
  const plain = folded(text);
  const ranges: Range[] = [];
  let previousEnd = -1;
  for (const found of plain.text.matchAll(PIECE)) {
    if (!terms.has(found[0].toLowerCase())) continue;
    const start = found.index;
    const end = start + found[0].length;
    const last = ranges.at(-1);
    const isJoined = last && plain.text.slice(previousEnd, start).replaceAll("_", "") === "";
    if (isJoined) last[1] = plain.origins[end]!;
    else ranges.push([plain.origins[start]!, plain.origins[end]!]);
    previousEnd = end;
  }
  return ranges;
}

export function bestLine(lines: string[], terms: Set<string>): number {
  let best = Math.max(0, lines.findIndex((line) => line.trim() !== ""));
  let most = 0;
  lines.forEach((line, index) => {
    const matched = new Set([...folded(line).text.matchAll(PIECE)].map(([piece]) => piece.toLowerCase()).filter((piece) => terms.has(piece))).size;
    if (matched > most) {
      best = index;
      most = matched;
    }
  });
  return best;
}
