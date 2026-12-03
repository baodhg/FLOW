import readline from 'node:readline';
import { fitLine, palette, symbolsFor } from './prompts.mjs';
import { pickLanguage } from './lang.mjs';
import os from 'node:os';
import path from 'node:path';

const clean = value => String(value || '').replace(/[\x00-\x1f\x7f-\x9f]/g, ' ');

export function chooseSession(sessions, { input = process.stdin, output = process.stdout, initialQuery = '' } = {}) {
  return new Promise(resolve => {
    let query = initialQuery, page = 0, index = 0, focus = 'list', searching = false, drawn = 0;
    const originalRaw = !!input.isRaw;
    const vi = pickLanguage(process.env) === 'vi';
    const color = output.isTTY && !('NO_COLOR' in process.env) && process.env.TERM !== 'dumb';
    const p = palette(color);
    const symbols = symbolsFor(process.env);
    const tr = (en, vn) => vi ? vn : en;
    const shortPath = value => { const dir = clean(value); return dir === os.homedir() ? '~' : dir.startsWith(os.homedir() + path.sep) ? '~' + dir.slice(os.homedir().length) : dir; };
    const localTime = value => { const date = new Date(value); return Number.isNaN(date.getTime()) ? '' : new Intl.DateTimeFormat(vi ? 'vi-VN' : 'en-GB', { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' }).format(date); };
    const matches = () => sessions.filter(s => `${s.agent} ${s.name} ${s.cwd} ${s.id}`.toLocaleLowerCase().includes(query.toLocaleLowerCase()));
    const paint = () => {
      const all = matches(), pages = Math.max(1, Math.ceil(all.length / 10));
      page = Math.max(0, Math.min(page, pages - 1));
      const shown = all.slice(page * 10, page * 10 + 10);
      index = Math.max(0, Math.min(index, shown.length - 1));
      const lines = [
        `  ${p.bold(tr('Resume a session', 'Tiếp tục session'))}  ${p.dim(`·  ${all.length} ${vi ? 'session' : all.length === 1 ? 'session' : 'sessions'}  ·  ${tr('page', 'trang')} ${page + 1}/${pages}`)}`,
        `  ${p.dim('─'.repeat(Math.min(52, Math.max(16, (output.columns || 80) - 5))))}`,
        `  ${searching || focus === 'search' ? p.accent(symbols.pointer) : ' '} ${p.dim(tr('Search', 'Tìm'))}  ${clean(query) || p.dim(tr('press / to search', 'nhấn / để tìm'))}${searching ? p.accent('▏') : ''}`,
        '',
      ];
      if (!shown.length) lines.push(`    ${p.dim(tr('No matching sessions', 'Không tìm thấy session phù hợp'))}`);
      for (let i = 0; i < shown.length; i++) {
        const s = shown[i], selected = focus === 'list' && i === index;
        const label = clean(s.name) || tr('Untitled session', 'Session chưa có tên');
        const agent = ({ codex: 'Codex', claude: 'Claude', gemini: 'Gemini' })[s.agent] || clean(s.agent);
        const project = s.cwd ? (s.cwd === os.homedir() ? '~' : path.basename(s.cwd)) : '?';
        const suffix = `· ${agent} · ${clean(project)}${s.archived ? ' · archived' : ''}`;
        const room = Math.max(8, (output.columns || 80) - suffix.length - 8);
        const clipped = Array.from(label).length > room ? `${Array.from(label).slice(0, room - 1).join('')}…` : label;
        lines.push(`  ${selected ? p.accent(symbols.pointer) : ' '} ${selected ? p.bold(clipped) : clipped}  ${p.dim(suffix)}`);
        if (selected) lines.push(`      ${p.dim(`${shortPath(s.cwd)}  ·  ${localTime(s.updated)}`)}`);
      }
      const button = (id, label, enabled) => focus === id ? p.accent(`${symbols.pointer} ${label}`) : p.dim(`  ${label}${enabled ? '' : ' ·'}`);
      lines.push('', `  ${button('previous', tr('Previous', 'Trước'), page > 0)}   ${button('next', tr('Next', 'Tiếp'), page + 1 < pages)}   ${button('search', tr('Search', 'Tìm'), true)}`);
      lines.push(`  ${p.dim(tr('↑↓ select  ·  ←→ page  ·  Tab focus  ·  / search  ·  Enter open  ·  Esc quit', '↑↓ chọn  ·  ←→ trang  ·  Tab chuyển vùng  ·  / tìm  ·  Enter mở  ·  Esc thoát'))}`);
      const width = Math.max(20, (output.columns || 80) - 1);
      if (drawn) output.write(`\x1b[${drawn}A\r\x1b[J`);
      output.write(lines.map(line => fitLine(line, width)).join('\n') + '\n');
      drawn = lines.length;
    };
    const restoreCursor = () => output.write('\x1b[?25h');
    const onEnd = () => finish(null);
    const finish = value => {
      input.off('keypress', keypress);
      input.off('end', onEnd);
      process.off('exit', restoreCursor);
      if (input.isTTY && typeof input.setRawMode === 'function') input.setRawMode(originalRaw);
      input.pause();
      restoreCursor();
      resolve(value);
    };
    function keypress(sequence, key = {}) {
      if (key.ctrl && key.name === 'c') return finish(null);
      if (searching) {
        if (key.name === 'escape' || key.name === 'return' || key.name === 'enter') { searching = false; focus = 'list'; }
        else if (key.name === 'backspace') query = Array.from(query).slice(0, -1).join('');
        else if (sequence && !key.ctrl && !key.meta && !/[\x00-\x1f\x7f-\x9f]/.test(sequence)) query += sequence;
        page = 0; index = 0; paint(); return;
      }
      if (key.name === 'escape' || key.name === 'q') return finish(null);
      if (key.name === 'tab') {
        const order = ['list', 'previous', 'next', 'search'];
        focus = order[(order.indexOf(focus) + (key.shift ? 3 : 1)) % order.length];
      } else if (sequence === '/') { searching = true; focus = 'search'; }
      else if (key.name === 'up') { focus = 'list'; index = Math.max(0, index - 1); }
      else if (key.name === 'down') { focus = 'list'; index = Math.min(9, matches().length - page * 10 - 1, index + 1); }
      else if (key.name === 'left' || key.name === 'right') { page += key.name === 'left' ? -1 : 1; index = 0; focus = 'list'; }
      else if (key.name === 'return' || key.name === 'enter') {
        if (focus === 'search') searching = true;
        else if (focus === 'previous' || focus === 'next') { page += focus === 'previous' ? -1 : 1; index = 0; focus = 'list'; }
        else { const selected = matches()[page * 10 + index]; if (selected) return finish(selected); }
      }
      paint();
    }
    readline.emitKeypressEvents(input);
    if (input.isTTY && typeof input.setRawMode === 'function') input.setRawMode(true);
    input.on('keypress', keypress);
    input.on('end', onEnd);
    process.on('exit', restoreCursor);
    input.resume();
    output.write('\x1b[?25l');
    paint();
  });
}
