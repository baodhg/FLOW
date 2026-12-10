const marker = 'flow-harness-hook';

async function launchFlowHook() {
  const fs = require('node:fs');
  const os = require('node:os');
  const path = require('node:path');
  const { pathToFileURL } = require('node:url');
  const [, , subcommand, original] = process.argv;
  const packageName = 'flow-harness';
  const entryParts = [packageName, 'bin', 'flow.mjs'];
  const windows = process.platform === 'win32';
  const binDirs = (process.env.PATH || '').split(path.delimiter).filter(dir => path.isAbsolute(dir));
  if (windows && process.env.APPDATA) binDirs.push(path.join(process.env.APPDATA, 'npm'));
  const npmModules = windows ? ['node_modules'] : ['..', 'lib', 'node_modules'];
  const candidates = [
    Buffer.from(original, 'base64url').toString('utf8'),
    ...binDirs.map(dir => path.join(dir, ...npmModules, ...entryParts)),
    path.join(os.homedir(), '.local', 'share', ...entryParts),
  ];
  const entry = candidates.find(file => path.isAbsolute(file) && fs.statSync(file, { throwIfNoEntry: false })?.isFile());
  if (!entry) {
    console.error('FLOW hook could not find flow-harness on this machine. Install it and rerun flow install --hooks in the original scope.');
    process.exitCode = 1;
    return;
  }
  process.argv = [process.execPath, entry, 'hook', subcommand];
  await import(pathToFileURL(entry).href);
}

export function flowHookCommand(entry, subcommand) {
  const launcher = `(${launchFlowHook.toString().replace(/\n\s*/g, ' ')})()`;
  const original = Buffer.from(entry).toString('base64url');
  return `node --input-type=commonjs -e "${launcher}" -- ${marker} ${subcommand} ${original}`;
}

export function isFlowHookCommand(command) {
  return typeof command === 'string' && (
    /^node "[^"\r\n]*[/\\]flow(?:ctl)?\.mjs" hook (?:session|pretool)$/.test(command) ||
    /^node --input-type=commonjs -e ".*" -- flow-harness-hook (?:session|pretool) [\w-]+$/.test(command)
  );
}
