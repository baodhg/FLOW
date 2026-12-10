// The package handed to an independent reviewer: what the change must do,
// the rules it must keep, tool results and the diff. The writer's reasoning
// (decisions, pre-flight notes, ledger) stays out so it cannot anchor the
// reviewer.

const KEEP = /^## (2\. Tasks|6\. Kiểm chứng)\b/;

export function planCriteria(text) {
  const title = /^title:\s*(.+)$/m.exec(text)?.[1]?.replace(/^["']|["']$/g, '') || '';
  const parts = [];
  for (const block of String(text).split(/^(?=## )/m)) if (KEEP.test(block)) parts.push(block.trim());
  return { title, body: parts.join('\n\n') };
}

const fence = (s) => {
  const ticks = '`'.repeat(Math.max(3, ...(String(s).match(/`+/g) || ['']).map((x) => x.length + 1)));
  return `${ticks}\n${String(s).replace(/\s+$/, '')}\n${ticks}`;
};

export function renderReviewPack({ goal, brief, tools, diffs, maxDiff = 60000 }) {
  const out = ['# Gói soát', '', 'Soát độc lập theo skill flow-review. Chỉ dựa vào gói này và mã trong repo; người viết không giải thích thêm.', ''];
  out.push('## Mục tiêu', '');
  if (goal) out.push(`Plan: ${goal.slug}${goal.title ? ` — ${goal.title}` : ''}`, '', goal.body || '(plan chưa có task)', '');
  else out.push('Không có plan đang chạy. Hỏi người giao việc một câu mục tiêu trước khi kết luận "Đúng plan".', '');
  out.push('## Luật và ngữ cảnh', '');
  for (const r of brief.rules) out.push(`- ${r.id} [${r.severity}] ${r.title}${r.gist && r.gist !== r.title ? ` — ${r.gist}` : ''}`);
  for (const c of brief.contexts) out.push(`- ${c.file}${c.gist ? ` — ${c.gist}` : ''}`);
  for (const g of brief.gates) out.push(`- gate ${g.name} — ${g.title}`);
  if (!brief.rules.length && !brief.contexts.length && !brief.gates.length) out.push('- (không luật, ngữ cảnh hay gate nào khớp)');
  out.push('', `Cỡ: ${brief.size.size} — ${brief.size.why}`, '');
  out.push('## Kết quả công cụ', '');
  for (const t of tools) out.push(`### ${t.name} (mã thoát ${t.status})`, '', fence(t.out.trim() || '(không in gì)'), '');
  out.push('## Diff', '');
  let budget = maxDiff;
  for (const d of diffs) {
    if (!d.text.trim()) continue;
    const text = d.text.length > budget ? `${d.text.slice(0, Math.max(0, budget))}\n… (cắt — xem đủ: ${d.command})` : d.text;
    budget -= text.length;
    out.push(`### ${d.repo} · \`${d.command}\``, '', fence(text), '');
  }
  if (!diffs.some((d) => d.text.trim())) out.push('(không có thay đổi)', '');
  return out.join('\n');
}
