import readline from 'node:readline';
import { fitLine } from './prompts.mjs';

const clean = value => String(value || '').replace(/[\x00-\x1f\x7f-\x9f]/g, ' ');

export function chooseSession(sessions, { input = process.stdin, output = process.stdout, initialQuery = '' } = {}) {
  return new Promise(resolve => {
    let query = initialQuery, page = 0, index = 0, focus = 'list', searching = false, drawn = 0;
    const originalRaw = !!input.isRaw;
    const matches = () => sessions.filter(s => `${s.agent} ${s.name} ${s.cwd} ${s.id}`.toLocaleLowerCase().includes(query.toLocaleLowerCase()));
    const paint = () => {
      const all = matches(), pages = Math.max(1, Math.ceil(all.length / 10));
      page = Math.max(0, Math.min(page, pages - 1));
      const shown = all.slice(page * 10, page * 10 + 10);
      index = Math.max(0, Math.min(index, shown.length - 1));
      const lines = [`FLOW sessions  ·  ${all.length} matches  ·  page ${page + 1}/${pages}`, `Search: ${clean(query)}${searching ? '▏' : ''}`, ''];
      if (!shown.length) lines.push('  No matching sessions');
      for (let i = 0; i < shown.length; i++) {
        const s = shown[i];
        lines.push(`${focus === 'list' && i === index ? '❯' : ' '} ${String(page * 10 + i + 1).padStart(2)}  [${clean(s.agent)}] ${clean(s.name)}${s.archived ? ' [archived]' : ''}`);
        lines.push(`      ${clean(s.updated).slice(0, 16).replace('T', ' ')}  ${clean(s.cwd)}`);
      }
      lines.push('', `${focus === 'previous' ? '❯' : ' '} Previous     ${focus === 'next' ? '❯' : ' '} Next     ${focus === 'search' ? '❯' : ' '} Search`, '↑/↓ select  ·  Tab focus  ·  ←/→ page  ·  / search  ·  Enter open  ·  Esc quit');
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
