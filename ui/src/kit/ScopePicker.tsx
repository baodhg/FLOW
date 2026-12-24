import { useId, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import { createPortal, flushSync } from "react-dom";
import { ChevronDownIcon, FolderIcon, OnlyIcon, SearchIcon, SelectAllIcon, SelectNoneIcon } from "./icons";
import { Kbd } from "./Kbd";
import { SegmentedControl } from "./SegmentedControl";
import { useMorph } from "./useMorph";

export interface ScopeRepo {
  id: string;
  name: string;
  folder?: string;
  origin?: string;
  branch?: string;
  files: number;
  error?: string;
}

export interface ScopeLabels {
  dialog: string;
  filter: string;
  close: string;
  byFolder: string;
  byOrigin: string;
  all: string;
  none: string;
  only: string;
  loose: string;
  toggleKey: string;
  expand: string;
  collapse: string;
  onlyKey: string;
  files: (count: number) => string;
  matches: (count: number) => string;
  repos: (count: number) => string;
  value: (selected: number, total: number, single?: string) => string;
  reading: (files: number, repos: number) => string;
  empty: (query: string) => string;
}

export const LOOSE = "~loose";

type Grouping = "folder" | "origin";
type Row =
  | { kind: "group"; key: string; name: string; members: ScopeRepo[] }
  | { kind: "repo"; repo: ScopeRepo; label: string; nested: boolean }
  | { kind: "loose" };

const fold = (text: string) => text.normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/đ/g, "d").replace(/Đ/g, "D").toLowerCase();

function Check({ state }: { state: "on" | "off" | "mixed" }) {
  return (
    <span className="fl-check" data-state={state} aria-hidden="true">
      <svg viewBox="0 0 16 16">{state === "mixed" ? <path d="M4.5 8h7" /> : <path d="M4 8.4l2.6 2.6 5.4-6" />}</svg>
    </span>
  );
}

export function ScopeLine({ root, value, note }: { root: string; value: string; note?: ReactNode }) {
  return (
    <div className="fl-scope" data-static="">
      <FolderIcon />
      <b data-tip-overflow="">{value}</b>
      <small data-tip-overflow=""><bdi dir="ltr">{root}</bdi></small>
      {note}
    </div>
  );
}

interface ScopePickerProps {
  root: string;
  repos: ScopeRepo[];
  loose?: number;
  selected: Set<string>;
  onChange: (next: Set<string>) => void;
  matches?: Map<string, number>;
  labels: ScopeLabels;
}

export function ScopePicker({ root, repos, loose = 0, selected, onChange, matches, labels }: ScopePickerProps) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [grouping, setGrouping] = useState<Grouping>("folder");
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [active, setActive] = useState(0);
  const [anchor, setAnchor] = useState({ left: 0, top: 0, width: 0, height: 0, panel: 420 });
  const trigger = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const id = useId();
  const { panel, closing, grow, shrink } = useMorph<HTMLDivElement>(".fl-scope-tools, .fl-scope-panel ul, .fl-scope-foot, .fl-scope-empty, .fl-palette-close");

  const readable = repos.filter((repo) => !repo.error);
  const chosen = readable.filter((repo) => selected.has(repo.id));
  const origins = new Set(repos.map((repo) => repo.origin ?? repo.name)).size;
  const canGroupByOrigin = origins > 1 && origins < repos.length;
  const words = fold(query.trim()).split(/\s+/).filter(Boolean);
  const shown = repos.filter((repo) => words.every((word) => fold(`${repo.id} ${repo.origin ?? ""} ${repo.branch ?? ""}`).includes(word)));
  const keyOf = (repo: ScopeRepo) => (grouping === "origin" ? (repo.origin ?? repo.name) : (repo.folder ?? ""));
  const buckets = new Map<string, ScopeRepo[]>();
  for (const repo of shown) buckets.set(keyOf(repo) || `~${repo.id}`, [...(buckets.get(keyOf(repo) || `~${repo.id}`) ?? []), repo]);
  const childLabel = (repo: ScopeRepo) => (grouping === "origin" ? (repo.folder ?? repo.name) : repo.name);
  const allOpen = words.length > 0 || repos.length <= 12;
  const rows: Row[] = [];
  for (const [key, members] of buckets) {
    if (members.length < 2 || key.startsWith("~")) {
      members.forEach((repo) => rows.push({ kind: "repo", repo, label: repo.id, nested: false }));
      continue;
    }
    rows.push({ kind: "group", key, name: key, members });
    if (allOpen || expanded.has(key)) members.forEach((repo) => rows.push({ kind: "repo", repo, label: childLabel(repo), nested: true }));
  }
  if (loose > 0 && words.length === 0) rows.push({ kind: "loose" });
  const current = Math.min(active, Math.max(0, rows.length - 1));
  const rowKey = (row: Row) => (row.kind === "group" ? `g:${row.key}` : row.kind === "repo" ? `r:${row.repo.id}` : LOOSE);

  const idsOf = (row: Row) => (row.kind === "group" ? row.members.filter((repo) => !repo.error).map((repo) => repo.id) : row.kind === "repo" ? (row.repo.error ? [] : [row.repo.id]) : [LOOSE]);
  const stateOf = (row: Row): "on" | "off" | "mixed" => {
    const ids = idsOf(row);
    const on = ids.filter((key) => selected.has(key)).length;
    return ids.length > 0 && on === ids.length ? "on" : on === 0 ? "off" : "mixed";
  };
  const toggle = (row: Row) => {
    const ids = idsOf(row);
    if (ids.length === 0) return;
    const next = new Set(selected);
    const on = stateOf(row) !== "on";
    ids.forEach((key) => (on ? next.add(key) : next.delete(key)));
    onChange(next);
  };
  const only = (row: Row) => {
    const ids = idsOf(row);
    if (ids.length > 0) onChange(new Set(ids));
  };
  const everything = () => onChange(new Set([...readable.map((repo) => repo.id), ...(loose > 0 ? [LOOSE] : [])]));
  const expand = (row: Row, on: boolean) => {
    if (row.kind !== "group" || allOpen) return;
    const next = new Set(expanded);
    if (on) next.add(row.key);
    else next.delete(row.key);
    setExpanded(next);
  };

  const countOf = (members: ScopeRepo[]) => {
    const live = members.filter((repo) => selected.has(repo.id) && !repo.error);
    if (matches && live.length > 0) {
      const found = live.reduce((sum, repo) => sum + (matches.get(repo.id) ?? 0), 0);
      return { text: labels.matches(found), hit: true, quiet: found === 0 };
    }
    return { text: labels.files(members.reduce((sum, repo) => sum + repo.files, 0)), hit: false, quiet: Boolean(matches) };
  };

  const show = () => {
    const rect = trigger.current!.getBoundingClientRect();
    const width = Math.min(Math.max(rect.width + 12, 420), innerWidth - rect.left - 2);
    setAnchor({ left: rect.left - 6, top: rect.top - 6, width: rect.width + 12, height: rect.height + 12, panel: width });
    closing.current = false;
    setQuery("");
    setActive(0);
    setOpen(true);
  };
  const hide = () =>
    shrink(anchor, () => {
      flushSync(() => setOpen(false));
      requestAnimationFrame(() => trigger.current?.focus());
    });

  useLayoutEffect(() => {
    if (open) grow(anchor);
  }, [open]);

  useLayoutEffect(() => {
    if (panel.current && !("moving" in panel.current.dataset)) list.current?.querySelector('[data-active]')?.scrollIntoView({ block: "nearest" });
  }, [current, open]);

  const onKeyDown = (event: KeyboardEvent) => {
    const row = rows[current];
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step !== undefined && rows.length > 0) {
      event.preventDefault();
      setActive((current + step + rows.length) % rows.length);
    } else if ((event.key === "Home" || event.key === "End") && rows.length > 0) {
      event.preventDefault();
      setActive(event.key === "Home" ? 0 : rows.length - 1);
    } else if ((event.key === "ArrowRight" || event.key === "ArrowLeft") && !query && row) {
      event.preventDefault();
      expand(row, event.key === "ArrowRight");
    } else if (event.key === "Enter" && row) {
      event.preventDefault();
      if (event.altKey || event.metaKey || event.ctrlKey) only(row);
      else toggle(row);
    } else if (event.key === "Escape") {
      event.preventDefault();
      hide();
    }
  };

  const total = readable.length;
  const single = chosen.length === 1 ? chosen[0]?.id : undefined;
  const value = labels.value(chosen.length, total, single);
  const files = chosen.reduce((sum, repo) => sum + repo.files, 0) + (selected.has(LOOSE) ? loose : 0);

  return (
    <>
      <button ref={trigger} type="button" className="fl-scope" aria-haspopup="dialog" aria-expanded={open} onClick={show}>
        <FolderIcon />
        <b data-tip-overflow="">{value}</b>
        <small data-tip-overflow=""><bdi dir="ltr">{root}</bdi></small>
        <ChevronDownIcon />
      </button>
      {open &&
        createPortal(
          <div className="fl-palette-layer" onMouseDown={(event) => event.target === event.currentTarget && hide()}>
            <div ref={panel} className="fl-palette fl-scope-panel" role="dialog" aria-label={labels.dialog} style={{ left: anchor.left, top: anchor.top, width: anchor.panel }}>
              <label className="fl-palette-input">
                <SearchIcon />
                <input
                  autoFocus
                  role="combobox"
                  aria-label={labels.filter}
                  aria-expanded="true"
                  aria-controls={`${id}-list`}
                  aria-activedescendant={rows.length > 0 ? `${id}-${current}` : undefined}
                  placeholder={labels.filter}
                  value={query}
                  onChange={(event) => {
                    setQuery(event.target.value);
                    setActive(0);
                  }}
                  onKeyDown={onKeyDown}
                />
                <button type="button" className="fl-palette-close" onClick={hide}>
                  <Kbd>{labels.close}</Kbd>
                </button>
              </label>
              <div className="fl-scope-tools">
                {canGroupByOrigin && (
                  <SegmentedControl
                    label={labels.dialog}
                    value={grouping}
                    onChange={(next) => {
                      setGrouping(next as Grouping);
                      setActive(0);
                    }}
                    options={[
                      { value: "folder", label: labels.byFolder },
                      { value: "origin", label: labels.byOrigin },
                    ]}
                  />
                )}
                <span />
                <button type="button" className="fl-scope-link" disabled={chosen.length === readable.length && (loose === 0 || selected.has(LOOSE))} onClick={everything}>
                  <SelectAllIcon />
                  {labels.all}
                </button>
                <button type="button" className="fl-scope-link" disabled={selected.size === 0} onClick={() => onChange(new Set())}>
                  <SelectNoneIcon />
                  {labels.none}
                </button>
              </div>
              <ul ref={list} id={`${id}-list`} role="listbox" aria-multiselectable="true" aria-label={labels.dialog}>
                {rows.map((row, index) => {
                  const state = stateOf(row);
                  const members = row.kind === "group" ? row.members : row.kind === "repo" ? [row.repo] : [];
                  const count = row.kind === "loose" ? { text: labels.files(loose), hit: false, quiet: Boolean(matches) && state === "off" } : countOf(members);
                  const error = row.kind === "repo" ? row.repo.error : undefined;
                  const open = row.kind === "group" && (allOpen || expanded.has(row.key));
                  return (
                    <li
                      key={rowKey(row)}
                      id={`${id}-${index}`}
                      role="option"
                      aria-selected={state === "on"}
                      aria-checked={state === "mixed" ? "mixed" : state === "on"}
                      aria-expanded={row.kind === "group" ? open : undefined}
                      aria-disabled={error ? true : undefined}
                      data-active={index === current || undefined}
                      data-nested={(row.kind === "repo" && row.nested) || undefined}
                      data-quiet={count.quiet || undefined}
                      onMouseMove={() => index !== current && setActive(index)}
                      onMouseDown={(event) => event.preventDefault()}
                      onClick={(event) => (event.altKey ? only(row) : toggle(row))}
                    >
                      {row.kind === "group" ? (
                        <button
                          type="button"
                          tabIndex={-1}
                          className="fl-scope-fold"
                          aria-label={open ? labels.collapse : labels.expand}
                          disabled={allOpen}
                          onClick={(event) => {
                            event.stopPropagation();
                            expand(row, !open);
                          }}
                        >
                          <ChevronDownIcon />
                        </button>
                      ) : (
                        <span className="fl-scope-fold" />
                      )}
                      <Check state={error ? "off" : state} />
                      <span className="fl-scope-name">
                        <b data-tip-overflow=""><bdi dir="ltr">{row.kind === "group" ? row.name : row.kind === "repo" ? row.label : labels.loose}</bdi></b>
                        <small>{error ?? (row.kind === "group" ? labels.repos(row.members.length) : row.kind === "repo" ? row.repo.branch : undefined)}</small>
                      </span>
                      {!error && (
                        <button
                          type="button"
                          tabIndex={-1}
                          className="fl-scope-only"
                          onClick={(event) => {
                            event.stopPropagation();
                            only(row);
                          }}
                        >
                          <OnlyIcon />
                          {labels.only}
                        </button>
                      )}
                      {!error && <em data-hit={count.hit || undefined}>{count.text}</em>}
                    </li>
                  );
                })}
              </ul>
              {rows.length === 0 && (
                <p className="fl-palette-empty fl-scope-empty" role="status">
                  {labels.empty(query.trim())}
                </p>
              )}
              <div className="fl-scope-foot">
                <span role="status">{labels.reading(files, chosen.length)}</span>
                <span>
                  <Kbd>Enter</Kbd> {labels.toggleKey} <Kbd>⌥Enter</Kbd> {labels.onlyKey}
                </span>
              </div>
            </div>
          </div>,
          trigger.current?.closest(".fl-root") ?? document.body,
        )}
    </>
  );
}
