import { readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const source = process.argv[2];
if (!source) throw new Error("usage: node setiIcons.mjs <seti-ui checkout>");
const read = (path) => readFile(`${source}/${path}`, "utf8");

const ALIASES = { go2: "go" };
const EXTRA_FILES = { ".mts": "typescript", ".cts": "typescript", ".jsonc": "json", ".lock": "lock", ".plist": "xml", ".icns": "image", ".env": "config", ".yml": "yml", ".yaml": "yml" };
const PREFIXES = ["dockerfile", "license", "licence", "copying", "contributing", "makefile", "gemfile"];
const MARGIN = 125;
const EM = 1000;

const font = await read("styles/_fonts/seti/seti.svg");
const glyphs = new Map([...font.matchAll(/<glyph glyph-name="([^"]+)"\s+unicode="[^"]*"\s+horiz-adv-x="(\d+)" d="([^"]*)"/g)].map(([, name, width, path]) => [name, { width: Number(width), path }]));

const PAIRS = { M: 2, L: 2, C: 6, S: 4, Q: 4, T: 2 };
function upright(path) {
  return path.replace(/([A-Za-z])([^A-Za-z]*)/g, (_, command, tail) => {
    const values = (tail.match(/-?\d*\.?\d+(?:e-?\d+)?/g) ?? []).map(Number);
    const flipped = (value) => Math.round(EM - value);
    if (command === "z" || command === "Z") return "z";
    if (command === "H") return `H${values.map(Math.round).join(" ")}`;
    if (command === "V") return `V${values.map(flipped).join(" ")}`;
    if (command === "A") {
      if (values.length % 7 !== 0) throw new Error(`unexpected arc: ${tail}`);
      return `A${values.map((value, index) => [Math.round, Math.round, (turn) => -turn, Number, (sweep) => 1 - sweep, Math.round, flipped][index % 7](value)).join(" ")}`;
    }
    if (!(command in PAIRS) || values.length % PAIRS[command] !== 0) throw new Error(`unexpected command: ${command}${tail}`);
    return `${command}${values.map((value, index) => (index % 2 === 0 ? Math.round(value) : flipped(value))).join(" ")}`;
  });
}

async function shapeOf(name) {
  const glyph = glyphs.get(name);
  if (glyph) return { box: `${(glyph.width - EM) / 2 + MARGIN} ${MARGIN} ${EM - 2 * MARGIN} ${EM - 2 * MARGIN}`, path: upright(glyph.path) };
  const svg = await read(`icons/${name}.svg`);
  if (/transform=|<(circle|ellipse|rect|use|polygon)/.test(svg)) throw new Error(`${name}.svg is not made of plain paths`);
  return { box: svg.match(/viewBox="([^"]+)"/)[1], path: [...svg.matchAll(/ d="([^"]+)"/g)].map(([, path]) => path).join("") };
}

const mapping = await read("styles/components/icons/mapping.less");
const files = { ...EXTRA_FILES };
for (const [, key, name] of mapping.matchAll(/^\.icon-(?:set|partial)\("([^"]+)", "([^"]+)"/gm)) {
  if (name !== "default") files[key.toLowerCase()] = ALIASES[name] ?? name;
}
const icons = {};
for (const name of [...new Set(Object.values(files))].sort()) icons[name] = await shapeOf(name);
const sorted = Object.fromEntries(Object.entries(files).sort(([a], [b]) => (a < b ? -1 : 1)));
const prefixes = Object.fromEntries(PREFIXES.map((prefix) => [prefix, files[prefix] ?? files[`${prefix}.md`]]));
await writeFile(fileURLToPath(new URL("src/kit/seti/icons.json", import.meta.url)), `${JSON.stringify({ icons, files: sorted, prefixes }, null, 1)}\n`);
console.log(`${Object.keys(icons).length} icons, ${Object.keys(files).length} names`);
