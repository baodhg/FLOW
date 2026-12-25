import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Button, ChevronDownIcon, IconButton, Kbd, Pane, RefreshIcon, ScopeLine, SearchIcon, SplitPane, codeRows } from "../kit";
import type { Hit, SplitLayout } from "../kit";
import type { Meta, OpenedFolder } from "../core";
import { count } from "../format";
import { bestLine, markedRanges, queryTerms } from "../terms";
import { FailureNotice } from "./FailureNotice";
import { useFile } from "./useFile";
import { useSearch } from "./useSearch";
import { useStepKeys } from "./useStepKeys";

const SNIPPET_LEAD = 20;
const OPTIONS = [
  { key: "case", glyph: "Aa", label: "Phân biệt hoa thường" },
  { key: "word", glyph: "ab", label: "Khớp nguyên từ" },
  { key: "regex", glyph: ".*", label: "Biểu thức chính quy" },
] as const;

function Marked({ text, terms, isCurrent }: { text: string; terms: Set<string>; isCurrent?: boolean }) {
  const parts = [];
  let at = 0;
  for (const [start, end] of markedRanges(text, terms)) {
    if (start > at) parts.push(text.slice(at, start));
    parts.push(
      <mark key={start} data-current={isCurrent || undefined}>
        {text.slice(start, end)}
      </mark>,
    );
    at = end;
  }
  parts.push(text.slice(at));
  return <>{parts}</>;
}

function Snippet({ text, terms }: { text: string; terms: Set<string> }) {
  const first = markedRanges(text, terms)[0]?.[0] ?? 0;
  const indent = text.length - text.trimStart().length;
  const from = Math.max(indent, first - SNIPPET_LEAD);
  return (
    <code>
      {from > indent && "…"}
      <Marked text={text.slice(from)} terms={terms} />
    </code>
  );
}

interface CodeSearchProps {
  folder: OpenedFolder;
  query: string;
  onQuery: (query: string) => void;
  split: SplitLayout;
  onSplit: (layout: SplitLayout) => void;
  onRead: (meta: Meta) => void;
}

export function CodeSearch({ folder, query, onQuery, split, onSplit, onRead }: CodeSearchProps) {
  const [options, setOptions] = useState({ case: false, word: false, regex: false });
  const { hits, answered, isBusy, meta, warnings, failure, retry, more } = useSearch(query, onRead, options);
  const [current, setCurrent] = useState(0);
  const [closed, setClosed] = useState<Set<string>>(new Set());
  const root = useRef<HTMLDivElement>(null);
  const viewer = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const kept = useRef({ view: 0, list: 0 });

  const terms = useMemo(() => queryTerms(answered), [answered]);
  const rows = useMemo(
    () =>
      hits.map((hit) => {
        const lines = hit.text.split("\n");
        const best = bestLine(lines, terms);
        return { hit, line: hit.start_line + best, text: lines[best] ?? "" };
      }),
    [hits, terms],
  );
  const byFile = useMemo(() => {
    const groups = new Map<string, number[]>();
    hits.forEach((hit, index) => groups.set(hit.path, [...(groups.get(hit.path) ?? []), index]));
    return groups;
  }, [hits]);

  useEffect(() => {
    setCurrent(0);
    setClosed(new Set());
  }, [answered]);

  const active = rows[Math.min(current, rows.length - 1)];
  const { file: opened, failure: fileFailure } = useFile(active?.hit.path, meta?.request_id);
  const file = opened?.path === active?.hit.path ? opened : undefined;
  const inFile = active ? byFile.get(active.hit.path)! : [];
  const total = meta?.page?.total ?? 0;

  const step = (delta: number) => {
    if (rows.length === 0) return;
    if (current + delta >= rows.length && more) return more();
    const next = (current + delta + rows.length) % rows.length;
    setCurrent(next);
    setClosed((paths) => new Set([...paths].filter((path) => path !== rows[next]!.hit.path)));
  };

  const toggle = (path: string) =>
    setClosed((paths) => {
      const next = new Set(paths);
      if (!next.delete(path)) next.add(path);
      return next;
    });

  useStepKeys(step, root);

  useLayoutEffect(() => {
    if (viewer.current) viewer.current.scrollTop = kept.current.view;
    if (list.current) list.current.scrollTop = kept.current.list;
  }, [split.flipped]);

  useLayoutEffect(() => {
    viewer.current?.querySelector("[data-current-line]")?.scrollIntoView({ block: "center" });
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
  }, [file, active?.line]);

  const summary = (() => {
    if (!query.trim()) return "Gõ từ cần tìm.";
    if (isBusy || answered !== query.trim()) return "Đang tìm.";
    if (rows.length === 0) return `Không có đoạn khớp trong repo ${folder.name}.`;
    if (more) return `Đang hiện ${count(rows.length)} trên ${count(total)} đoạn khớp.`;
    return `${count(total)} đoạn khớp trong ${count(byFile.size)} tệp.`;
  })();
  const capped = warnings.find((warning) => warning.code === "results_capped");
  const scanned = meta?.workspace;
  const skipped = scanned && Object.values(scanned.skipped).reduce((sum, value) => sum + value, 0);

  return (
    <div ref={root} className="cs-root">
      <SplitPane
        layout={split}
        onLayoutChange={onSplit}
        separatorLabel="Độ rộng hai cột"
        primary={
          <Pane title="Tìm trong mã" swapLabel="Đảo hai cột">
            <div className="cs-head">
              <form className="fl-search cs-query" role="search" onSubmit={(event) => event.preventDefault()}>
                <label>
                  <SearchIcon />
                  <input type="search" aria-label="Tìm trong mã" placeholder="Từ, tên hàm hoặc câu ngắn" value={query} onChange={(event) => onQuery(event.target.value)} autoFocus />
                  {OPTIONS.map((option) => (
                    <button key={option.key} type="button" className="cs-toggle" aria-label={option.label} aria-pressed={options[option.key]} onClick={() => setOptions((previous) => ({ ...previous, [option.key]: !previous[option.key] }))}>
                      {option.glyph}
                    </button>
                  ))}
                </label>
              </form>
              <ScopeLine root={folder.path} value={folder.name} />
              {!failure && (
                <div className="cs-status">
                  <p className="cs-summary" role="status">
                    {summary}
                  </p>
                </div>
              )}
              {capped && (
                <p className="cs-warn">
                  Mỗi tệp chỉ hiện hai đoạn khớp nhất. <span lang="en">{capped.message}.</span>
                </p>
              )}
              {scanned && (
                <dl className="cs-facts">
                  <div><dt>Tệp đã đọc</dt><dd>{count(scanned.files)}</dd></div>
                  <div><dt>Bỏ qua</dt><dd>{count(skipped ?? 0)}</dd></div>
                  <div><dt>Dòng bị che</dt><dd>{scanned.redacted_lines_exact ? count(scanned.redacted_lines) : `≥ ${count(scanned.redacted_lines)}`}</dd></div>
                </dl>
              )}
            </div>
            {failure && (
              <FailureNotice title="Chưa tìm được" failure={failure}>
                <Button icon={<RefreshIcon />} onClick={retry}>
                  Tìm lại
                </Button>
              </FailureNotice>
            )}
            <div className="cs-results" ref={list} onScroll={(event) => (kept.current.list = event.currentTarget.scrollTop)} role="listbox" aria-label="Đoạn khớp theo tệp">
              {[...byFile].map(([path, indexes]) => {
                const slash = path.lastIndexOf("/");
                const isOpen = !closed.has(path);
                return (
                  <section key={path} className="cs-file">
                    <button type="button" className="cs-file-head" aria-expanded={isOpen} onClick={() => toggle(path)}>
                      <ChevronDownIcon />
                      <b>{path.slice(slash + 1)}</b>
                      <span data-tip-overflow=""><bdi dir="ltr">{path.slice(0, slash + 1)}</bdi></span>
                      <em>{indexes.length}</em>
                    </button>
                    {isOpen &&
                      indexes.map((index) => (
                        <div key={index} role="option" aria-selected={index === current} className="cs-hit" onClick={() => setCurrent(index)}>
                          <i>{rows[index]!.line}</i>
                          <Snippet text={rows[index]!.text} terms={terms} />
                        </div>
                      ))}
                  </section>
                );
              })}
              {more && (
                <Button className="cs-more" icon={<ChevronDownIcon />} onClick={more}>
                  Xem thêm
                </Button>
              )}
            </div>
          </Pane>
        }
        secondary={
          <Pane title={active ? active.hit.path : "Tệp"} isPath={Boolean(active)} subtitle={file ? `${count(file.lines.length)} dòng` : undefined} swapLabel="Đảo hai cột">
            {!active && <p className="pane-note">Chọn một đoạn khớp để mở cả tệp tại đúng dòng.</p>}
            {active && fileFailure && <FailureNotice title="Chưa mở được tệp" failure={fileFailure} />}
            {active && file && (
              <>
                <div className="cs-nav">
                  <span role="status">
                    Đoạn khớp <b>{inFile.indexOf(current) + 1}</b> trong <b>{inFile.length}</b> của tệp này
                  </span>
                  <span className="cs-total">
                    {count(current + 1)} / {count(total)} toàn bộ
                  </span>
                  <IconButton label="Chỗ khớp trước" shortcut="⇧⌘G" className="cs-prev" onClick={() => step(-1)}>
                    <ChevronDownIcon />
                  </IconButton>
                  <IconButton label="Chỗ khớp sau" shortcut="⌘G" onClick={() => step(1)}>
                    <ChevronDownIcon />
                  </IconButton>
                  <Kbd>⌘G</Kbd>
                </div>
                {hasMoved(file.lines, active.hit) && <p className="cs-warn cs-moved">Tệp đã đổi sau lần tìm, dòng đánh dấu có thể lệch.</p>}
                <div className="fl-code cs-file-view" ref={viewer} onScroll={(event) => (kept.current.view = event.currentTarget.scrollTop)} role="region" tabIndex={0} aria-label={file.path}>
                  {codeRows(file.lines.join("\n"), 1).map((row) => {
                    if (row.kind === "redacted") {
                      const range = row.first === row.last ? `Dòng ${row.first}` : `Dòng ${row.first} đến ${row.last}`;
                      return (
                        <p key={row.first} className="fl-code-redacted">
                          {range} bị che vì giống bí mật
                        </p>
                      );
                    }
                    const isInHit = row.number >= active.hit.start_line && row.number <= active.hit.end_line;
                    const isCurrent = row.number === active.line;
                    return (
                      <div key={row.number} className="fl-code-line" data-hit={isInHit || undefined} data-current-line={isCurrent || undefined}>
                        <i>{row.number}</i>
                        <span>{isInHit ? <Marked text={row.text} terms={terms} isCurrent={isCurrent} /> : row.text || " "}</span>
                      </div>
                    );
                  })}
                </div>
              </>
            )}
          </Pane>
        }
      />
    </div>
  );
}

function hasMoved(lines: string[], hit: Hit): boolean {
  return lines.slice(hit.start_line - 1, hit.end_line).join("\n") !== hit.text;
}
