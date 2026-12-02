import test from 'node:test';
import assert from 'node:assert/strict';
import { PassThrough } from 'node:stream';
import { chooseSession } from '../lib/session-picker.mjs';

function fixture() {
  const input = new PassThrough(), output = new PassThrough();
  input.isTTY = true;
  input.setRawMode = value => { input.isRaw = value; };
  output.columns = 120;
  let screen = '';
  output.on('data', chunk => { screen += chunk; });
  const sessions = Array.from({ length: 21 }, (_, i) => ({ id: `id-${i + 1}`, agent: 'codex', name: `Session ${i + 1}`, cwd: '/repo', updated: '2026-12-02T10:00:00Z' }));
  return { input, output, sessions, screen: () => screen };
}
const press = (input, name, sequence = '', extra = {}) => input.emit('keypress', sequence, { name, ...extra });

test('Tab focuses Next, Enter changes page, and arrows select the session to resume', async () => {
  const f = fixture();
  const selection = chooseSession(f.sessions, f);
  press(f.input, 'tab');
  press(f.input, 'tab');
  press(f.input, 'return');
  assert.match(f.screen(), /page 2\/3/);
  press(f.input, 'down');
  press(f.input, 'return');
  assert.equal((await selection).id, 'id-12');
  assert.equal(f.input.isRaw, false);
});

test('search filters the session list and escape exits without selection', async () => {
  const f = fixture();
  const selection = chooseSession(f.sessions, f);
  press(f.input, '/', '/');
  for (const ch of 'Session 20') press(f.input, ch, ch);
  assert.match(f.screen(), /1 session/);
  press(f.input, 'return');
  press(f.input, 'return');
  assert.equal((await selection).id, 'id-20');
  const f2 = fixture();
  const cancelled = chooseSession(f2.sessions, f2);
  press(f2.input, 'escape');
  assert.equal(await cancelled, null);
});
