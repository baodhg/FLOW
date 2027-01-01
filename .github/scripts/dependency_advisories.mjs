import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const SERVICE = "https://api.osv.dev/v1";
const LOCK_FILES = ["Cargo.lock", "ui/package-lock.json"];
const ACCEPTED = ".github/accepted_advisories.json";
const DAY = /^\d{4}-\d{2}-\d{2}$/;

export function cargoPackages(text) {
  return text.split("[[package]]").slice(1).flatMap((block) => {
    const field = (name) => new RegExp(`^${name} = "(.+)"$`, "m").exec(block)?.[1];
    if (!field("source")) return [];
    return [{ ecosystem: "crates.io", name: field("name"), version: field("version") }];
  });
}

export function npmPackages(text) {
  const found = Object.entries(JSON.parse(text).packages).filter(([path, { link }]) => path && !link);
  return found.map(([path, { name, version }]) => ({ ecosystem: "npm", name: name ?? path.split("node_modules/").at(-1), version }));
}

export function packagesIn(path, text) {
  const packages = path.endsWith(".json") ? npmPackages(text) : cargoPackages(text);
  if (!packages.length || packages.some(({ name, version }) => !name || !version)) throw new Error(`cannot read the packages in ${path}`);
  return packages;
}

async function ask(fetcher, path, body) {
  const answer = await fetcher(`${SERVICE}/${path}`, {
    method: body ? "POST" : "GET",
    body: body && JSON.stringify(body),
    signal: AbortSignal.timeout(30_000),
  });
  if (!answer.ok) throw new Error(`${SERVICE}/${path} answered ${answer.status}`);
  return answer.json();
}

export async function findAdvisories(packages, fetcher = fetch) {
  const found = [];
  let waiting = packages.map((one) => ({ one }));
  while (waiting.length) {
    const queries = waiting.map(({ one, page }) => ({
      package: { ecosystem: one.ecosystem, name: one.name },
      version: one.version,
      ...(page && { page_token: page }),
    }));
    const { results } = await ask(fetcher, "querybatch", { queries });
    if (results?.length !== waiting.length) throw new Error(`asked about ${waiting.length} packages but got ${results?.length ?? 0} answers`);
    results.forEach(({ vulns = [] }, at) => vulns.forEach(({ id }) => found.push({ ...waiting[at].one, id })));
    waiting = results.flatMap(({ next_page_token: page }, at) => (page ? [{ one: waiting[at].one, page }] : []));
  }
  const ids = [...new Set(found.map(({ id }) => id))];
  const details = new Map(await Promise.all(ids.map(async (id) => [id, await ask(fetcher, `vulns/${encodeURIComponent(id)}`)])));
  return found.map((one) => ({ ...one, aliases: details.get(one.id).aliases ?? [], summary: details.get(one.id).summary ?? "no summary" }));
}

export function judge(advisories, accepted, today) {
  const names = ({ id, aliases }) => [id, ...aliases];
  const match = (entry, advisory) => entry.package === advisory.name && names(advisory).includes(entry.id);
  const invalid = accepted.filter(({ id, package: name, reason, review_by }) => !id || !name || !reason || !DAY.test(review_by ?? ""));
  const valid = accepted.filter((entry) => !invalid.includes(entry));
  const open = advisories.filter((advisory) => !valid.some((entry) => match(entry, advisory)));
  return {
    problems: [
      ...invalid.map((entry) => `${ACCEPTED} needs id, package, reason and review_by: ${JSON.stringify(entry)}`),
      ...open.map(({ name, version, id, summary }) => `${name} ${version} has ${id}: ${summary}`),
      ...valid.filter(({ review_by }) => review_by < today).map(({ id, package: name, review_by }) => `${name} was accepted with ${id} until ${review_by}; look at it again`),
      ...valid.filter((entry) => !advisories.some((advisory) => match(entry, advisory))).map(({ id, package: name }) => `${ACCEPTED} still lists ${name} ${id}, but it is no longer reported`),
    ],
    accepted: valid.filter((entry) => advisories.some((advisory) => match(entry, advisory))),
  };
}

export async function check({ locks, accepted, today, fetcher }) {
  let packages;
  let advisories;
  try {
    packages = locks.flatMap(({ path, text }) => packagesIn(path, text));
    advisories = await findAdvisories(packages, fetcher);
  } catch (error) {
    return { code: 2, lines: [`not checked: ${[error.message, error.cause?.message].filter(Boolean).join(": ")}`] };
  }
  const { problems, accepted: kept } = judge(advisories, accepted, today);
  return {
    code: problems.length ? 1 : 0,
    lines: [
      ...problems,
      ...kept.map(({ id, package: name, reason, review_by }) => `accepted until ${review_by}: ${name} ${id}, ${reason}`),
      `checked ${packages.length} packages in ${locks.length} lock files: ${problems.length} problems, ${kept.length} accepted`,
    ],
  };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");
  const { code, lines } = await check({
    locks: LOCK_FILES.map((path) => ({ path, text: read(path) })),
    accepted: JSON.parse(read(ACCEPTED)),
    today: new Date().toISOString().slice(0, 10),
  });
  for (const line of lines) (code ? console.error : console.log)(line);
  process.exitCode = code;
}
