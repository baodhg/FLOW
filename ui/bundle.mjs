import { fileURLToPath } from "node:url";
import { xtermWithFrozenPrototype } from "./frozenPrototype.mjs";

export const at = (path) => fileURLToPath(new URL(path, import.meta.url));

export const page = {
  absWorkingDir: at("."),
  entryPoints: { app: "src/main.tsx", resources: "src/resources.tsx" },
  bundle: true,
  format: "esm",
  target: ["safari17", "chrome120"],
  jsx: "automatic",
  define: { "process.env.NODE_ENV": '"production"' },
  loader: { ".woff2": "file" },
  assetNames: "fonts/[name]",
  plugins: [xtermWithFrozenPrototype],
};
