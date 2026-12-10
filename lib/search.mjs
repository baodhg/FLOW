export const STOP = new Set([
  'va', 'la', 'cua', 'cho', 'co', 'khong', 'mot', 'nhung', 'cac', 'thi', 'de', 'o', 'voi', 'trong', 'khi', 'da', 'se', 'duoc', 'nay', 'do', 'nen', 'roi',
  'the', 'a', 'an', 'and', 'or', 'of', 'to', 'in', 'on', 'for', 'is', 'be', 'it', 'with', 'by', 'at', 'as',
]);

export function fold(text) {
  return String(text || '').normalize('NFD').replace(/[̀-ͯ]/g, '').replace(/đ/g, 'd').replace(/Đ/g, 'D').toLowerCase();
}

export function tokens(text) {
  return fold(text).split(/[^a-z0-9]+/).filter((t) => t && (t.length > 1 || /\d/.test(t)));
}

const stem = (t) => (t.length > 4 && t.endsWith('s') ? t.slice(0, -1) : t);

function terms(text) {
  const out = [];
  for (const word of String(text || '').toLowerCase().split(/[^\p{L}\p{N}]+/u)) {
    for (const t of tokens(word)) out.push(stem(t));
    const folded = fold(word);
    if (word && folded !== word && /^[\p{L}]+$/u.test(word)) out.push(`~${word}`);
  }
  return out;
}

const FIELD_WEIGHTS = { name: 3, description: 2, body: 1 };
const K1 = 1.2;
const B = 0.75;

export function rank(docs, query, { k = 8, weights = FIELD_WEIGHTS } = {}) {
  const all = terms(query);
  const wanted = [...new Set(all)].filter((t) => !STOP.has(t.replace(/^~/, '')) || all.length === 1);
  if (!wanted.length || !docs.length) return [];
  const plain = wanted.filter((t) => !t.startsWith('~'));
  const prepared = docs.map((d) => {
    const tf = new Map();
    let length = 0;
    for (const [field, text] of Object.entries(d.fields || {})) {
      const w = weights[field] ?? 1;
      for (const t of terms(text)) {
        tf.set(t, (tf.get(t) || 0) + w);
        if (!t.startsWith('~')) length += w;
      }
    }
    return { doc: d, tf, length };
  });
  const avg = prepared.reduce((a, p) => a + p.length, 0) / prepared.length || 1;
  const df = new Map(wanted.map((t) => [t, prepared.filter((p) => p.tf.has(t)).length]));
  const n = prepared.length;
  const scored = prepared.map((p) => {
    let score = 0;
    let matched = 0;
    for (const t of wanted) {
      const f = p.tf.get(t);
      if (!f) continue;
      if (!t.startsWith('~')) matched++;
      const idf = Math.log(1 + (n - df.get(t) + 0.5) / (df.get(t) + 0.5));
      score += idf * ((f * (K1 + 1)) / (f + K1 * (1 - B + (B * p.length) / avg)));
    }
    return { id: p.doc.id, doc: p.doc, score: score * (1 + matched / (plain.length || 1)), matched, coverage: plain.length ? matched / plain.length : 0 };
  });
  const strong = (s) => (s.matched * 2 >= plain.length ? 1 : 0);
  return scored
    .filter((s) => s.score > 0)
    .sort((a, b) => strong(b) - strong(a) || b.score - a.score || a.id.localeCompare(b.id))
    .slice(0, k === Infinity ? undefined : k);
}
