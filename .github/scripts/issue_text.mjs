const DONE_WHEN = /^(done when|xong khi nào)$/i;
const CRITERION = /^\s*- \[[ x]\] (AC-\d+)\b(.*)$/i;

export function sections(body) {
  const found = [];
  let fenced = false;
  for (const line of (body ?? "").split(/\r?\n/)) {
    if (/^\s*(```|~~~)/.test(line)) fenced = !fenced;
    const heading = fenced ? null : line.match(/^#{2,4}\s+(.+?)\s*$/);
    if (heading) found.push({ heading: heading[1], lines: [] });
    else found.at(-1)?.lines.push(line);
  }
  return found.map(({ heading, lines }) => ({ heading, text: lines.join("\n").trim() }));
}

export function criteriaOf(body) {
  const lines = (sections(body).find(({ heading }) => DONE_WHEN.test(heading))?.text ?? "").split("\n");
  const criteria = [];
  for (const line of lines) {
    const start = line.match(CRITERION);
    if (start) criteria.push({ id: start[1].toUpperCase(), lines: [start[2]] });
    else criteria.at(-1)?.lines.push(line);
  }
  return criteria.map(({ id, lines: text }) => ({ id, text: text.join("\n") }));
}

export function hasDoneWhen(body) {
  return sections(body).some(({ heading }) => DONE_WHEN.test(heading));
}

export function unprovenCriteria(body, proof) {
  const ids = new Set(criteriaOf(body).map(({ id }) => id));
  return [...ids].filter((id) => !new RegExp(`\\b${id}\\b`, "i").test(proof));
}
