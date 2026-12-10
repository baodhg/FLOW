// Groups friction notes from plan ledgers that describe the same cause, so
// a problem met twice becomes a rule, a gate or a skill change instead of a
// third note.
import { STOP, tokens } from './search.mjs';

const ENTRY = /^- (\d{4}-\d{2}-\d{2}) \[([a-z-]+)\] (.*)$/;
const MIN_SHARED = 3;
const MIN_OVERLAP = 0.5;

const stem = (t) => (t.length > 4 && t.endsWith('s') ? t.slice(0, -1) : t);
const words = (text) => new Set(tokens(text).filter((t) => !STOP.has(t)).map(stem));

export function parseLedgerLine(line) {
  const m = ENTRY.exec(line);
  return m ? { date: m[1], kind: m[2], text: m[3] } : null;
}

function same(a, b) {
  let shared = 0;
  for (const w of a) if (b.has(w)) shared++;
  return shared >= MIN_SHARED && shared / Math.min(a.size, b.size) >= MIN_OVERLAP;
}

export function suggestFix(texts) {
  const all = texts.join(' ');
  if (/`?[\w.-]+\/[\w./*-]+`?/.test(all)) return { kind: 'luật', how: 'flow rules new --scope <thư mục>/** — luật gắn vào đúng vùng tệp' };
  if (/\b(test|verify|ci|build|lint|check|migration|deploy)\b/i.test(all)) return { kind: 'gate', how: '.flow/gates/<tên>.md với when: […] — bước kiểm bắt buộc ở explore/execute/post' };
  if (/\bflow[- ][a-z]+|\bskill\b/i.test(all)) return { kind: 'skill', how: 'đề xuất sửa bộ skill qua PR (mục ranh giới ở skill flow-learn)' };
  return { kind: 'memory', how: 'flow memory new --type feedback — một ý, có Vì sao và Áp dụng' };
}

// entries: [{ plan, date, text }]; returns groups of at least `min`, largest first.
export function ledgerRepeats(entries, { min = 2 } = {}) {
  const items = entries.map((e) => ({ ...e, words: words(e.text) }));
  const parent = items.map((_, i) => i);
  const find = (i) => (parent[i] === i ? i : (parent[i] = find(parent[i])));
  for (let i = 0; i < items.length; i++) {
    for (let j = i + 1; j < items.length; j++) if (same(items[i].words, items[j].words)) parent[find(i)] = find(j);
  }
  const groups = new Map();
  items.forEach((it, i) => {
    const root = find(i);
    if (!groups.has(root)) groups.set(root, []);
    groups.get(root).push(it);
  });
  return [...groups.values()]
    .filter((g) => g.length >= min)
    .map((g) => {
      const counts = new Map();
      for (const it of g) for (const w of it.words) counts.set(w, (counts.get(w) || 0) + 1);
      const common = [...counts].filter(([, n]) => n === g.length).map(([w]) => w);
      return { count: g.length, common, entries: g.map(({ words: _w, ...rest }) => rest), fix: suggestFix(g.map((x) => x.text)) };
    })
    .sort((a, b) => b.count - a.count);
}
