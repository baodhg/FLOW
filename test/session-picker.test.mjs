import test from 'node:test';
import assert from 'node:assert/strict';
import { PassThrough } from 'node:stream';
import { chooseSession } from '../lib/session-picker.mjs';

const uuid = n => `${String(n).padStart(8, 'a')}-0a1b-4c2d-8e3f-a1b2c3d4e5f6`;

function fixture(sessions) {
  const input = new PassThrough(), output = new PassThrough();
  input.isTTY = true;
  input.setRawMode = value => { input.isRaw = value; };
  output.columns = 160;
  let screen = '';
  output.on('data', chunk => { screen += chunk; });
  sessions ||= Array.from({ length: 21 }, (_, i) => ({ id: uuid(i + 1), agent: 'codex', name: `Session ${i + 1}`, cwd: '/repo', updated: '2026-12-02T10:00:00Z' }));
  return { input, output, sessions, screen: () => screen, last: () => screen.slice(Math.max(0, screen.lastIndexOf('\x1b[J'))) };
}
const press = (input, name, sequence = '', extra = {}) => input.emit('keypress', sequence, { name, ...extra });
const mixed = () => [
  { id: uuid(1), agent: 'codex', name: 'Codex work', cwd: '/repo', updated: '2026-12-03T10:00:00Z' },
  { id: uuid(2), agent: 'claude', name: 'Claude work', cwd: '/repo', updated: '2026-12-02T10:00:00Z' },
  { id: uuid(3), agent: 'agy', name: 'Agy work', cwd: '/repo', updated: '2026-12-01T10:00:00Z', mappedFrom: 'C:\\Users\\Admin\\repo', launchCwd: '/repo' },
];

test('Tab moves between platform tabs and Enter opens options with full-access resume first', async () => {
  const f = fixture(mixed());
  const selection = chooseSession(f.sessions, { ...f, project: 'repo' });
  assert.match(f.last(), /All 3/);
  assert.match(f.last(), /Claude 1/);
  assert.match(f.last(), /Gemini 0/);
  assert.match(f.last(), /repo/);
  press(f.input, 'tab');
  assert.match(f.last(), /Claude work/);
  assert.doesNotMatch(f.last(), /Codex work/);
  press(f.input, 'return');
  assert.match(f.last(), /Resume \(full-access\)/);
  assert.match(f.last(), /--dangerously-skip-permissions/);
  press(f.input, 'return');
  const choice = await selection;
  assert.equal(choice.session.id, uuid(2));
  assert.equal(choice.action, 'resume');
  assert.equal(f.input.isRaw, false);
});

test('Shift-Tab wraps to an empty tab that still shows', async () => {
  const f = fixture(mixed());
  const selection = chooseSession(f.sessions, f);
  press(f.input, 'tab', '', { shift: true });
  assert.match(f.last(), /No sessions/);
  press(f.input, 'escape');
  assert.equal(await selection, null);
});

test('arrows page within a tab and the chosen row is resumed', async () => {
  const f = fixture();
  const selection = chooseSession(f.sessions, f);
  press(f.input, 'right');
  assert.match(f.last(), /page 2\/3/);
  press(f.input, 'down');
  press(f.input, 'return');
  press(f.input, 'return');
  const choice = await selection;
  assert.equal(choice.session.id, uuid(12));
  assert.equal(choice.action, 'resume');
});

test('options offer fork only where supported, warn about mapped folders, and Esc goes back', async () => {
  const f = fixture(mixed());
  const selection = chooseSession(f.sessions, f);
  press(f.input, 'return');
  assert.match(f.last(), /Fork \(full-access\)/);
  press(f.input, 'escape');
  assert.match(f.last(), /Codex work/);
  press(f.input, 'tab'); press(f.input, 'tab'); press(f.input, 'tab');
  assert.match(f.last(), /\[agy 1\]/);
  press(f.input, 'return');
  assert.doesNotMatch(f.last(), /Fork/);
  assert.match(f.last(), /C:\\Users\\Admin\\repo/);
  press(f.input, 'down');
  press(f.input, 'return');
  const choice = await selection;
  assert.equal(choice.action, 'copy');
  assert.equal(choice.session.agent, 'agy');
});

test('search filters the session list and escape exits without selection', async () => {
  const f = fixture();
  const selection = chooseSession(f.sessions, f);
  press(f.input, '/', '/');
  for (const ch of 'Session 20') press(f.input, ch, ch);
  assert.match(f.last(), /All 1/);
  press(f.input, 'return');
  press(f.input, 'return');
  press(f.input, 'return');
  assert.equal((await selection).session.id, uuid(20));
  const f2 = fixture();
  const cancelled = chooseSession(f2.sessions, f2);
  press(f2.input, 'escape');
  assert.equal(await cancelled, null);
});

test('a session with an unusable ID shows the problem instead of crashing', async () => {
  const f = fixture([{ id: 'not-a-uuid', agent: 'claude', name: 'Odd', cwd: '/repo', updated: '2026-12-02T10:00:00Z' }]);
  const selection = chooseSession(f.sessions, f);
  press(f.input, 'return');
  assert.match(f.last(), /Invalid session ID/);
  press(f.input, 'escape'); press(f.input, 'escape');
  assert.equal(await selection, null);
  assert.equal(f.input.isRaw, false);
});
