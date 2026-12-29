import seti from "./seti/icons.json";

export const shapes: Record<string, { box: string; path: string }> = seti.icons;
const files: Record<string, string> = seti.files;
const prefixes: Record<string, string> = seti.prefixes;

const pick = (table: Record<string, string>, key: string) => (Object.hasOwn(table, key) ? table[key] : undefined);

export function fileTypeOf(path: string): string | undefined {
  const name = path.slice(path.lastIndexOf("/") + 1).toLowerCase();
  const exact = pick(files, name);
  if (exact) return exact;
  for (let dot = name.indexOf("."); dot >= 0; dot = name.indexOf(".", dot + 1)) {
    const type = pick(files, name.slice(dot));
    if (type) return type;
  }
  if (name.startsWith(".env.")) return pick(files, ".env");
  return pick(prefixes, name.split(/[.-]/, 1)[0]!);
}
