import { Fragment, useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import { createPortal, flushSync } from "react-dom";
import type { Failure, WorktreeList } from "../core";
import { count } from "../format";
import { BranchIcon, FileIcon, FolderIcon, Kbd, SearchIcon, SegmentedControl, StatusIcon, useMorph } from "../kit";
import type { Command } from "../kit";
import { matchFiles, parseQuery, rankOf, sectionsOf } from "../quickOpen";
import type { Section, TreeFiles } from "../quickOpen";
import { nameIn } from "../searchHits";
import { tabKey } from "../workspaceLayout";
import type { WorkTab } from "../workspaceLayout";
import { branchName } from "./ReviewContext";
import type { TabFace } from "./TabGroups";
import { SKIP_LABELS } from "./skipLabels";
import { useFileLists } from "./useFileLists";
import type { Answer } from "./useReview";
import { byRepository, pendingIn, placeLabel } from "./worktrees";
import { t } from "../language";

const LIMIT = 50;
const PREVIEW = 6;
const TAB_KINDS = { diff: "Diff", agent: "Agent", terminal: "Terminal", get command() { return t("worktreeCommands"); }, get history() { return t("pastSessions"); } };
const CLOSED_ANCHOR = { left: 8, top: 8, width: 48, height: 48 };

type Scope = "here" | "all";

interface Item {
  id: string;
  icon?: ReactNode;
  name: string;
  detail: string;
  owner?: string;
  changed?: number;
  shortcut?: string;
  reason?: string;
  isMore?: boolean;
  run: () => void;
}

interface QuickOpenProps {
  root: string | undefined;
  commands: Command[];
  tabs: WorkTab[];
  current: WorkTab | undefined;
  face: (tab: WorkTab) => TabFace;
  isWaiting: (tab: WorkTab) => boolean;
  list: Answer<WorktreeList>;
  place: string;
  onCommand: (id: string) => void;
  onTab: (tab: WorkTab) => void;
  onWorktree: (id: string) => void;
  onFile: (worktree: string, path: string, line?: number) => void;
}

const causeOf = ({ error }: Failure) => [error.message, ...error.causes].join(": ");

function section(title: string, items: Item[], words: string[], cap: number): Section<Item> {
  const found = items
    .flatMap((item, order) => {
      const rank = rankOf(item.name, `${item.owner ?? ""}/${item.detail}`, words);
      return rank === undefined ? [] : [{ item, order, rank }];
    })
    .sort((one, other) => one.rank - other.rank || one.order - other.order);
  return { title, total: found.length, items: found.slice(0, cap) };
}

export function QuickOpen({ root, commands, tabs, current, face, isWaiting, list, place, onCommand, onTab, onWorktree, onFile }: QuickOpenProps) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState<string>();
  const [scope, setScope] = useState<Scope>("here");
  const [grown, setGrown] = useState<string[]>([]);
  const [anchor, setAnchor] = useState(CLOSED_ANCHOR);
  const { panel, closing, grow, shrink } = useMorph<HTMLDivElement>(".fl-palette-close, .fl-palette ul, .fl-palette-empty, .qo-foot");
  const trigger = useRef<HTMLButtonElement>(null);
  const rows = useRef<HTMLUListElement>(null);
  const returnFocus = useRef<HTMLElement | null>(null);
  const id = useId();

  const { isCommands, text, words, line } = useMemo(() => parseQuery(query), [query]);
  const isSeeking = !isCommands && words.length > 0;
  const choices = useMemo(() => list.data?.worktrees ?? [], [list.data]);
  const ownerOf = (worktree: string) => {
    const found = choices.find((item) => item.id === worktree);
    return found ? `${found.repository} / ${branchName(found)}` : worktree;
  };
  const wanted = scope === "here" ? [place] : [...new Set([place, ...choices.flatMap((item) => item.id ?? [])])];
  const listings = useFileLists(root, wanted, open);
  const shownListings = wanted.flatMap((worktree) => listings.get(worktree) ?? []);

  const files = useMemo(() => {
    if (!open || !isSeeking) return { items: [], total: 0 };
    const opened = new Set(tabs.flatMap((tab) => (tab.kind === "file" ? [tab.path] : [])));
    const trees = wanted.flatMap((worktree): TreeFiles[] => {
      const known = listings.get(worktree)?.files;
      return known ? [{ worktree, owner: scope === "all" ? ownerOf(worktree) : "", files: known }] : [];
    });
    return matchFiles(trees, words, opened, LIMIT);
  }, [open, isSeeking, words, listings, scope, place, choices, tabs]);

  const tabItems = (): Item[] =>
    tabs
      .filter((tab) => isSeeking || !current || tabKey(tab) !== tabKey(current))
      .sort((one, other) => Number(isWaiting(other)) - Number(isWaiting(one)))
      .map((tab) => {
        const { icon, name } = face(tab);
        const isFile = tab.kind === "file";
        return {
          id: tabKey(tab),
          icon,
          name,
          detail: isFile ? placeLabel(tab.worktree, tab.path).folder : TAB_KINDS[tab.kind],
          owner: ownerOf(tab.worktree),
          run: () => (isFile && line !== undefined ? onFile(tab.worktree, nameIn(tab.worktree, tab.path), line) : onTab(tab)),
        };
      });
  const worktreeItems = (): Item[] =>
    choices.map((item) => ({
      id: `worktree:${item.path}`,
      icon: <BranchIcon />,
      name: branchName(item),
      detail: item.repository,
      changed: pendingIn(item),
      reason: item.id === null ? t("outsideTheOpenFolderOrDeleted", { path: item.path }) : undefined,
      run: () => item.id !== null && onWorktree(item.id),
    }));
  const repositoryItems = (): Item[] => [
    ...byRepository(choices).map(({ name, worktrees }) => {
      const first = worktrees.find((item) => item.id !== null)?.id;
      return {
        id: `repo:${name}`,
        icon: <FolderIcon />,
        name,
        detail: t("countWorktrees", { count: count(worktrees.length) }),
        reason: first ? undefined : t("everyWorktreeIsOutsideTheOpen"),
        run: () => first && onWorktree(first),
      };
    }),
    ...(list.data?.unreadable ?? []).map(({ path, reason }) => ({
      id: `unreadable:${path}`,
      icon: <FolderIcon />,
      name: path.split("/").at(-1)!,
      detail: reason,
      reason: `${reason}\n${path}`,
      run: () => undefined,
    })),
  ];
  const fileSection = (): Section<Item> => ({
    title: t("files"),
    total: files.total,
    items: files.items.map(({ worktree, owner, file, rank }) => ({
      rank,
      item: { id: `file:${worktree}:${file.path}`, icon: <FileIcon path={file.path} />, name: file.name, detail: file.folder, owner, run: () => onFile(worktree, file.path, line) },
    })),
  });

  const sections = (() => {
    if (!open) return [];
    if (isCommands) return sectionsOf([section(t("commands"), commands.map(({ id: command, label, group, icon, shortcut }) => ({ id: command, icon, name: label, detail: group, shortcut, run: () => onCommand(command) })), words, Infinity)]);
    const part = (title: string, items: Item[]) => section(title, items, words, grown.includes(title) ? Infinity : isSeeking ? PREVIEW : LIMIT);
    const parts = [part(t("openTabs"), tabItems()), part(t("worktrees"), worktreeItems())];
    return sectionsOf(isSeeking ? [...parts, part(t("repos"), repositoryItems()), fileSection()] : parts);
  })();
  const groups = sections.map(({ title, total, items }) => {
    const left = total - items.length;
    const more: Item[] = left > 0 && title !== t("files") ? [{ id: `more:${title}`, name: t("countMore", { count: count(left) }), detail: "", isMore: true, run: () => setGrown([...grown, title]) }] : [];
    return { title, total, shown: items.length, items: [...items.map(({ item }) => item), ...more] };
  });
  const matches = groups.flatMap(({ items }) => items);
  const at = Math.max(0, matches.findIndex((item) => item.id === active));

  const isWaitingForFiles = isSeeking && root !== undefined && wanted.some((worktree) => !listings.has(worktree));
  const failures = isCommands
    ? []
    : [
        ...(list.failure ? [{ id: "worktrees", title: t("cannotListWorktrees"), cause: causeOf(list.failure) }] : []),
        ...(isSeeking ? wanted.flatMap((worktree) => {
          const failure = listings.get(worktree)?.failure;
          return failure ? [{ id: worktree, title: scope === "all" ? t("cannotReadFilesOfOwner", { owner: ownerOf(worktree) }) : t("cannotReadFiles"), cause: causeOf(failure) }] : [];
        }) : []),
      ];
  const omitted = new Map<string, number>();
  for (const listing of shownListings) for (const [reason, total] of Object.entries(listing.omitted)) omitted.set(reason, (omitted.get(reason) ?? 0) + total);
  const omittedTotal = [...omitted.values()].reduce((sum, value) => sum + value, 0);
  const omittedTip = [...[...omitted].map(([reason, total]) => `${SKIP_LABELS[reason] ?? reason}: ${count(total)}`), t("eachFolderCountsAsOneItem"), t("filesInsideAreNotCounted")].join("\n");
  const capped = shownListings.reduce((sum, listing) => sum + listing.capped, 0);
  const listed = shownListings.reduce((sum, listing) => sum + (listing.files?.length ?? 0), 0);

  const search = (next: string) => {
    setQuery(next);
    setActive(undefined);
    setGrown([]);
  };
  const show = (start: string) => {
    returnFocus.current = document.activeElement as HTMLElement | null;
    const rect = trigger.current?.getBoundingClientRect();
    setAnchor(rect && rect.width > 0 ? { left: rect.left - 6, top: rect.top - 6, width: rect.width + 12, height: rect.height + 12 } : CLOSED_ANCHOR);
    closing.current = false;
    search(start);
    setScope("here");
    setOpen(true);
  };
  const focusFirst = (candidates: (HTMLElement | null | undefined)[]) => candidates.find((element) => element && element !== document.body && element.isConnected && element.offsetParent)?.focus();
  const focusBack = () => focusFirst([returnFocus.current, trigger.current, trigger.current?.closest(".fl-root")?.querySelector<HTMLElement>(".fl-sidebar-toggle")]);
  const focusTab = () => {
    const page = trigger.current?.closest(".fl-root");
    const group = page?.querySelector(".ws-group[data-active]") ?? page?.querySelector(".ws-group");
    focusFirst([group?.querySelector<HTMLElement>(".xterm-helper-textarea, .cs-file-view"), group?.querySelector<HTMLElement>(".ws-tab-current [role=tab]"), trigger.current]);
  };
  useLayoutEffect(() => {
    if (open) grow(anchor);
  }, [open]);
  const reopen = () => {
    grow(anchor);
    requestAnimationFrame(() => panel.current?.querySelector("input")?.focus());
  };
  const close = (after: () => void) =>
    shrink(anchor, () => {
      flushSync(() => setOpen(false));
      requestAnimationFrame(after);
    });
  const hide = () => close(focusBack);
  const run = (item: Item | undefined) => {
    if (!item || item.reason !== undefined || closing.current) return;
    item.run();
    if (item.isMore) return;
    close(() => {
      if (document.activeElement && document.activeElement !== document.body) return;
      if (isCommands) focusBack();
      else focusTab();
    });
  };

  useEffect(() => {
    const onShortcut = (event: globalThis.KeyboardEvent) => {
      if (!event.metaKey || event.ctrlKey || event.altKey) return;
      const key = event.key.toLowerCase();
      if (key !== "p" && (key !== "k" || event.shiftKey)) return;
      event.preventDefault();
      const wantsCommands = key === "k" || event.shiftKey;
      const start = wantsCommands ? ">" : "";
      if (!open) return show(start);
      if (wantsCommands !== isCommands) search(start);
      else if (!closing.current) return hide();
      if (closing.current) reopen();
    };
    window.addEventListener("keydown", onShortcut);
    return () => window.removeEventListener("keydown", onShortcut);
  });
  useLayoutEffect(() => {
    if (panel.current && !("moving" in panel.current.dataset)) rows.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
  }, [active, query]);

  const toggleScope = (next: Scope) => {
    setScope(next);
    setActive(undefined);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step !== undefined) setActive(matches[(at + step + matches.length) % matches.length]?.id);
    else if (event.key === "Home" || event.key === "End") setActive(matches.at(event.key === "Home" ? 0 : -1)?.id);
    else if (event.key === "Enter") run(matches[at]);
    else if (event.key === "Escape") hide();
    else if (event.key === "Tab" && !isCommands && root !== undefined) toggleScope(scope === "here" ? "all" : "here");
    else return;
    event.preventDefault();
  };

  let index = -1;
  const row = (item: Item) => {
    index += 1;
    const isSelected = index === at;
    return (
      <li
        key={item.id}
        id={`${id}-${index}`}
        role="option"
        className={item.isMore ? "qo-row qo-more" : "qo-row"}
        aria-selected={isSelected}
        aria-disabled={item.reason !== undefined || undefined}
        data-tip={item.reason}
        onMouseMove={() => !isSelected && setActive(item.id)}
        onMouseDown={(event) => event.preventDefault()}
        onClick={() => run(item)}
      >
        {item.icon && <span className="fl-palette-icon">{item.icon}</span>}
        <b data-tip-overflow="">{item.name}</b>
        <small data-tip-overflow="">
          <bdi dir="ltr">{item.detail}</bdi>
        </small>
        {item.owner && <i data-tip-overflow="">{item.owner}</i>}
        {(item.changed ?? 0) > 0 && <em data-tip={t("countChangedFiles", { count: count(item.changed!) })}>{count(item.changed!)}</em>}
        {item.shortcut && <Kbd>{item.shortcut}</Kbd>}
      </li>
    );
  };

  return (
    <>
      <button ref={trigger} type="button" className="fl-palette-trigger" aria-label={t("goTo")} data-tip-key="⌘P" data-tip-side="right" aria-haspopup="dialog" aria-expanded={open} onClick={() => show("")}>
        <SearchIcon />
        <span>{t("goTo")}</span>
        <Kbd>⌘P</Kbd>
      </button>
      {open &&
        createPortal(
          <div className="fl-palette-layer" onMouseDown={(event) => event.target === event.currentTarget && hide()}>
            <div
              ref={panel}
              className="fl-palette qo"
              role="dialog"
              aria-label={t("goTo")}
              style={{ left: anchor.left, top: anchor.top, minWidth: anchor.width, maxWidth: `calc(100vw - ${anchor.left + 8}px)`, maxHeight: `min(520px, calc(100dvh - ${anchor.top + 12}px))` }}
            >
              <label className="fl-palette-input">
                <SearchIcon />
                <input
                  autoFocus
                  role="combobox"
                  aria-label={t("goTo")}
                  aria-expanded="true"
                  aria-controls={`${id}-list`}
                  aria-activedescendant={matches.length > 0 ? `${id}-${at}` : undefined}
                  aria-autocomplete="list"
                  placeholder={t("tabWorktreeRepoFile")}
                  value={query}
                  onChange={(event) => search(event.target.value)}
                  onKeyDown={onKeyDown}
                />
                <button type="button" className="fl-palette-close" aria-label={t("close")} onClick={hide}>
                  <Kbd>Esc</Kbd>
                </button>
              </label>
              <ul ref={rows} id={`${id}-list`} role="listbox" aria-label={t("goTo")}>
                {groups.map(({ title, total, shown, items }) => (
                  <Fragment key={title}>
                    <li role="presentation" className="qo-title">
                      <b>{title}</b>
                      {(words.length > 0 || shown < total) && <em>{shown < total ? `${count(shown)}/${count(total)}` : count(total)}</em>}
                    </li>
                    {items.map(row)}
                  </Fragment>
                ))}
                {isWaitingForFiles && (
                  <li role="presentation" className="qo-state">
                    <StatusIcon state="current" />
                    {t("readingFiles")}
                  </li>
                )}
                {failures.map(({ id: key, title, cause }) => (
                  <li key={key} role="presentation" className="qo-state qo-failed">
                    <StatusIcon state="failed" />
                    <span>
                      <b>{title}</b>
                      {cause}
                    </span>
                  </li>
                ))}
              </ul>
              {matches.length === 0 && !isWaitingForFiles && failures.length === 0 && (
                <p className="fl-palette-empty" role="status">
                  {words.length > 0 ? t("nothingMatchesText", { text }) : t("noTabsOrWorktrees")}
                </p>
              )}
              {!isCommands && root !== undefined && (
                <footer className="qo-foot">
                  <SegmentedControl
                    label={t("searchFilesIn")}
                    value={scope}
                    onChange={(next) => {
                      toggleScope(next);
                      panel.current?.querySelector("input")?.focus();
                    }}
                    options={[
                      { value: "here", label: t("thisWorktree") },
                      { value: "all", label: t("allWorktrees") },
                    ]}
                  />
                  <Kbd>⇥</Kbd>
                  <i />
                  {isSeeking && capped > 0 && (
                    <span className="rv-warn" data-tip={t("searchingOnlyShownTotalFiles", { shown: count(listed), total: count(listed + capped) })}>
                      {t("countCut", { count: count(capped) })}
                    </span>
                  )}
                  {isSeeking && omittedTotal > 0 && <span data-tip={omittedTip}>{t("countHidden", { count: count(omittedTotal) })}</span>}
                </footer>
              )}
            </div>
          </div>,
          trigger.current?.closest(".fl-root") ?? document.body,
        )}
    </>
  );
}
