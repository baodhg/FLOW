import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { cpus } from "node:os";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("../..", import.meta.url));
const BASELINE = fileURLToPath(new URL("desk_budget.json", import.meta.url));
const TOLERANCE = 1.1;
const MEASUREMENTS = [
  ["flow-local", ["--lib"], "process::tests::đo_bộ_nhớ_cấu_hình_sau_200_repo"],
  ["flow-desk", ["--lib"], "agents::supervisor::running_model::tests::đo_dò_tệp_đang_mở_của_codex_và_agy"],
  ["flow-desk", ["--test", "workspace"], "đo_trạng_thái_và_diff_khi_nhiều_cây_cùng_sửa"],
];
const COMPARED = ["rss_added_kib", "entries", "p50_us", "cpu_ms_per_edit", "rss_kib", "descriptors_peak", "shown_p50_ms", "diff_p50_ms"];

export function readings(output) {
  const found = {};
  for (const [, name, values] of output.matchAll(/^.*?budget (\S+) (.+)$/gm)) {
    for (const [, key, value] of values.matchAll(/(\w+)=(\d+)/g)) found[`${name} ${key}`] = Number(value);
  }
  return found;
}

function ranked(runs, pick) {
  const names = [...new Set(runs.flatMap((run) => Object.keys(run)))];
  return Object.fromEntries(names.map((name) => {
    const sorted = runs.map((run) => run[name] ?? Infinity).sort((a, b) => a - b);
    return [name, sorted[pick(sorted.length)]];
  }));
}

export const best = (runs) => ranked(runs, () => 0);
export const middle = (runs) => ranked(runs, (count) => Math.floor(count / 2));

export const compared = (values) => Object.fromEntries(Object.entries(values).filter(([name]) => COMPARED.includes(name.split(" ")[1])));

export function regressions(baseline, measured) {
  return Object.entries(baseline).flatMap(([name, before]) => {
    const now = measured[name];
    if (now === undefined) return [`${name} was not measured`];
    return now > before * TOLERANCE ? [`${name} went from ${before} to ${now}`] : [];
  });
}

function measure() {
  return readings(MEASUREMENTS.map(([name, target, test]) => {
    const done = spawnSync("cargo", ["test", "--locked", "-p", name, ...target, "--", "--ignored", "--exact", "--nocapture", test], { cwd: ROOT, encoding: "utf8" });
    if (done.error) throw done.error;
    if (done.status !== 0) throw new Error(`${test} failed\n${done.stdout}${done.stderr}`);
    if (!/^budget |\bbudget \S+ \w+=/m.test(done.stdout)) throw new Error(`${test} printed no measurement`);
    return done.stdout;
  }).join("\n"));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const chip = cpus()[0].model;
    const isSaving = process.argv[2] === "save";
    const baseline = isSaving ? undefined : JSON.parse(readFileSync(BASELINE, "utf8"));
    if (baseline && baseline.chip !== chip) throw new Error(`the baseline was measured on ${baseline.chip}, this machine is ${chip}; run with "save" on the older build first`);
    const runs = [];
    for (let run = 1; run <= 3; run += 1) {
      console.error(`run ${run} of 3`);
      runs.push(measure());
    }
    const values = best(runs);
    for (const [name, value] of Object.entries(values)) console.log(`${name} ${value}  (${runs.map((run) => run[name]).join(", ")})`);
    if (isSaving) writeFileSync(BASELINE, `${JSON.stringify({ chip, values: compared(middle(runs)) }, null, 2)}\n`);
    const problems = baseline ? regressions(baseline.values, values) : [];
    for (const problem of problems) console.error(`regression: ${problem}`);
    process.exitCode = problems.length ? 1 : 0;
  } catch (error) {
    console.error(`error: ${error.message}`);
    process.exitCode = 2;
  }
}
