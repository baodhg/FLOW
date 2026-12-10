// Contracts between skills: every output block names who reads it, and a
// skill named as the reader acknowledges that input.

const OUTPUT = /^## (Khối output|Báo cáo)\s*$/gm;
const READER = /^Người đọc: (.+)$/m;

export function skillContractProblems(skills) {
  const byName = new Map(skills.map((s) => [s.name, s]));
  const out = [];
  for (const s of skills) {
    for (const m of s.body.matchAll(OUTPUT)) {
      const rest = s.body.slice(m.index + m[0].length);
      const section = rest.slice(0, rest.search(/^## /m) === -1 ? undefined : rest.search(/^## /m));
      const head = section.trim().split('\n').slice(0, 2).join('\n');
      const reader = READER.exec(head);
      if (!reader) {
        out.push(`${s.name}: mục "${m[1]}" chưa ghi "Người đọc: …" ngay dưới tiêu đề`);
        continue;
      }
      for (const [, name] of reader[1].matchAll(/skill `([a-z0-9-]+)`/g)) {
        const target = byName.get(name);
        if (!target) out.push(`${s.name}: "${m[1]}" ghi người đọc là skill không tồn tại ${name}`);
        else if (!/^Đầu vào: .*/m.test(target.body) || !target.body.match(/^Đầu vào: (.*)$/m)[1].includes(`\`${s.name}\``)) {
          out.push(`${name}: là người đọc "${m[1]}" của ${s.name} nhưng dòng "Đầu vào: …" chưa nhắc \`${s.name}\``);
        }
      }
      if (!/skill `|người dùng/.test(reader[1])) out.push(`${s.name}: "Người đọc" của "${m[1]}" phải là một skill hoặc người dùng`);
    }
  }
  return out;
}
