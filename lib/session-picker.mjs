import readline from 'node:readline';
import { fitLine, palette, symbolsFor } from './prompts.mjs';
import { pickLanguage } from './lang.mjs';
import { AGENTS, AGENT_LABELS, canFork, commandLine } from './session-command.mjs';
import os from 'node:os';
import path from 'node:path';

const clean = value => String(value || '').replace(/[\x00-\x1f\x7f-\x9f]/g, ' ');
const PAGE = 10;
const TABS = ['all', ...AGENTS];

// Returns { session, action } with action one of resume, fork, copy, handoff;
// or null when the user quits.
export function chooseSession(sessions, { input = process.stdin, output = process.stdout, initialQuery = '', project = '', initialAgent } = {}) {
  return new Promise(resolve => {
    let query = initialQuery, tab = Math.max(0, TABS.indexOf(initialAgent)), page = 0, index = 0, searching = false, menu = null, drawn = 0;
    const originalRaw = !!input.isRaw;
    const vi = pickLanguage(process.env) === 'vi';
    const color = output.isTTY && !('NO_COLOR' in process.env) && process.env.TERM !== 'dumb';
    const p = palette(color);
    const symbols = symbolsFor(process.env);
    const tr = (en, vn) => vi ? vn : en;
    const shortPath = value => { const dir = clean(value); return dir === os.homedir() ? '~' : dir.startsWith(os.homedir() + path.sep) ? '~' + dir.slice(os.homedir().length) : dir; };
    const localTime = value => { const date = new Date(value); return Number.isNaN(date.getTime()) ? '' : new Intl.DateTimeFormat(vi ? 'vi-VN' : 'en-GB', { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' }).format(date); };
    const label = agent => agent === 'all' ? tr('All', 'Tất cả') : AGENT_LABELS[agent] || clean(agent);
    const searched = () => sessions.filter(s => `${s.agent} ${s.name} ${s.cwd} ${s.id}`.toLocaleLowerCase().includes(query.toLocaleLowerCase()));
    const inTab = (list, name = TABS[tab]) => name === 'all' ? list : list.filter(s => s.agent === name);
    const menuItems = session => [
      { id: 'resume', text: tr('Resume (full-access)', 'Tiếp tục (full-access)') },
      ...(canFork(session.agent) ? [{ id: 'fork', text: tr('Fork (full-access)', 'Tách nhánh (full-access)') }] : []),
      { id: 'copy', text: tr('Copy command', 'Chép lệnh') },
      { id: 'handoff', text: tr('Hand off to another agent', 'Bàn giao cho agent khác') },
      { id: 'back', text: tr('Back', 'Quay lại') },
    ];
    const paint = () => {
      const found = searched(), all = inTab(found), pages = Math.max(1, Math.ceil(all.length / PAGE));
      page = Math.max(0, Math.min(page, pages - 1));
      const shown = all.slice(page * PAGE, page * PAGE + PAGE);
      index = Math.max(0, Math.min(index, shown.length - 1));
      const rule = `  ${p.dim('─'.repeat(Math.min(60, Math.max(16, (output.columns || 80) - 5))))}`;
      const tabs = TABS.map((name, i) => { const text = `${label(name)} ${inTab(found, name).length}`; return i === tab ? p.accent(p.bold(`[${text}]`)) : p.dim(` ${text} `); }).join(' ');
      const lines = [
        `  ${p.bold(tr('Sessions', 'Session'))}${project ? `  ${p.accent(clean(project))}` : ''}  ${p.dim(`·  ${all.length} session${vi || all.length === 1 ? '' : 's'}  ·  ${tr('page', 'trang')} ${page + 1}/${pages}`)}`,
        `  ${tabs}`,
        rule,
      ];
      if (menu) {
        const s = menu.session;
        lines.push(`  ${p.bold(clean(s.name) || tr('Untitled session', 'Session chưa có tên'))}`);
        lines.push(`  ${p.dim(`${label(s.agent)}  ·  ${shortPath(s.launchCwd || s.cwd)}  ·  ${localTime(s.updated)}`)}`);
        if (s.mappedFrom) lines.push(`  ${p.warn(`! ${tr('Folder mapped from', 'Thư mục ánh xạ từ')} ${clean(s.mappedFrom)}`)}`);
        lines.push('');
        menu.items.forEach((item, i) => {
          const selected = i === menu.index;
          lines.push(`  ${selected ? p.accent(symbols.pointer) : ' '} ${selected ? p.bold(item.text) : item.text}`);
          if (selected && ['resume', 'fork', 'copy'].includes(item.id)) {
            let preview;
            try { preview = p.dim(clean(commandLine(s, item.id === 'copy' ? 'resume' : item.id))); } catch (error) { preview = p.warn(clean(error.message)); }
            lines.push(`      ${preview}`);
          }
        });
        lines.push('', `  ${p.dim(tr('↑↓ choose  ·  Enter confirm  ·  Esc back', '↑↓ chọn  ·  Enter xác nhận  ·  Esc quay lại'))}`);
      } else {
        lines.push(`  ${searching ? p.accent(symbols.pointer) : ' '} ${p.dim(tr('Search', 'Tìm'))}  ${clean(query) || p.dim(tr('press / to search', 'nhấn / để tìm'))}${searching ? p.accent('▏') : ''}`, '');
        if (!shown.length) lines.push(`    ${p.dim(tr('No sessions here', 'Không có session ở đây'))}`);
        for (let i = 0; i < shown.length; i++) {
          const s = shown[i], selected = !searching && i === index;
          const name = clean(s.name) || tr('Untitled session', 'Session chưa có tên');
          const where = s.cwd ? (s.cwd === os.homedir() ? '~' : clean(s.cwd).split(/[\\/]/).filter(Boolean).pop() || '/') : '?';
          const suffix = `· ${label(s.agent)} · ${where}${s.mappedFrom ? ` · ${tr('mapped', 'ánh xạ')}` : ''}${s.archived ? ' · archived' : ''}`;
          const room = Math.max(8, (output.columns || 80) - suffix.length - 8);
          const clipped = Array.from(name).length > room ? `${Array.from(name).slice(0, room - 1).join('')}…` : name;
          lines.push(`  ${selected ? p.accent(symbols.pointer) : ' '} ${selected ? p.bold(clipped) : clipped}  ${p.dim(suffix)}`);
          if (selected) lines.push(`      ${p.dim(`${shortPath(s.cwd)}  ·  ${localTime(s.updated)}`)}`);
        }
        lines.push('', `  ${p.dim(tr('Tab platform  ·  ↑↓ select  ·  ←→ page  ·  / search  ·  Enter options  ·  Esc quit', 'Tab nền tảng  ·  ↑↓ chọn  ·  ←→ trang  ·  / tìm  ·  Enter tuỳ chọn  ·  Esc thoát'))}`);
      }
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
      if (menu) {
        if (key.name === 'escape' || key.name === 'left') menu = null;
        else if (key.name === 'up') menu.index = Math.max(0, menu.index - 1);
        else if (key.name === 'down') menu.index = Math.min(menu.items.length - 1, menu.index + 1);
        else if (key.name === 'return' || key.name === 'enter') {
          const item = menu.items[menu.index];
          if (item.id !== 'back') return finish({ session: menu.session, action: item.id });
          menu = null;
        }
        return paint();
      }
      if (searching) {
        if (key.name === 'escape' || key.name === 'return' || key.name === 'enter') searching = false;
        else if (key.name === 'backspace') query = Array.from(query).slice(0, -1).join('');
        else if (sequence && !key.ctrl && !key.meta && !/[\x00-\x1f\x7f-\x9f]/.test(sequence)) query += sequence;
        page = 0; index = 0; return paint();
      }
      if (key.name === 'escape' || key.name === 'q') return finish(null);
      if (key.name === 'tab') { tab = (tab + (key.shift ? TABS.length - 1 : 1)) % TABS.length; page = 0; index = 0; }
      else if (sequence === '/') searching = true;
      else if (key.name === 'up') index = Math.max(0, index - 1);
      else if (key.name === 'down') index = Math.min(PAGE - 1, inTab(searched()).length - page * PAGE - 1, index + 1);
      else if (key.name === 'left' || key.name === 'right') { page += key.name === 'left' ? -1 : 1; index = 0; }
      else if (key.name === 'return' || key.name === 'enter') {
        const selected = inTab(searched())[page * PAGE + index];
        if (selected) menu = { session: selected, items: menuItems(selected), index: 0 };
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
