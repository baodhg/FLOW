import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { count } from "../format";
import type { ExactHit } from "../core";
import { AttachIcon, BranchIcon, Button, ChevronDownIcon, IconButton, LOOSE, Pane, RefreshIcon, ScopePicker, SearchIcon, SelectAllIcon } from "../kit";
import type { ScopeLabels } from "../kit";
import { byOwner, nameIn, snippetParts } from "../searchHits";
import { FailureNotice } from "./FailureNotice";
import { Marked } from "./FileTab";
import type { CodeSearchState } from "./useCodeSearch";
import { useStepKeys } from "./useStepKeys";
import { placeLabel } from "./worktrees";
import { t } from "../language";

const TOGGLES = [
  { key: "case", glyph: "Aa", get label() { return t("matchCase"); } },
  { key: "word", glyph: "ab", get label() { return t("matchWholeWord"); } },
  { key: "regex", glyph: ".*", get label() { return t("useRegularExpression"); } },
] as const;

const SCOPE_LABELS: ScopeLabels = {
  get dialog() { return t("searchScope"); },
  get filter() { return t("filterReposOrBranches"); },
  close: "Esc",
  get byFolder() { return t("byFolder"); },
  get byOrigin() { return t("byRepo"); },
  get all() { return t("all"); },
  get none() { return t("clearAll"); },
  get only() { return t("onlyThisItem"); },
  get loose() { return t("filesOutsideRepos"); },
  get toggleKey() { return t("select"); },
  get onlyKey() { return t("onlyThisItemSearchPanel"); },
  get expand() { return t("expandGroup"); },
  get collapse() { return t("collapseGroup"); },
  files: () => "",
  matches: (found) => count(found),
  repos: (total) => t("countWorktrees", { count: count(total) }),
  value: (selected, total, single) => single ?? (selected === total ? t("allCountWorktrees", { count: count(total) }) : t("selectedTotalWorktrees", { selected: count(selected), total: count(total) })),
  reading: (_, total) => t("countWorktrees", { count: count(total) }),
  empty: (query) => t("nothingMatchesQuery", { query }),
};

export function SearchPanel({ root, search, focusTurn, onContext }: { root: string; search: CodeSearchState; focusTurn: number; onContext: (hit: ExactHit) => void }) {
  const { query, hits, answered, isBusy, meta, warnings, failure, retry, more, repos, scope, hasLoose, current } = search;
  const [closed, setClosed] = useState<Set<string>>(new Set());
  const panel = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLInputElement>(null);
  useStepKeys(search.step, panel);
  const owners = byOwner(hits);
  const wanted = query.trim();
  const isAnswered = wanted !== "" && !isBusy && answered === wanted;
  const capped = warnings.find(({ code }) => code === "results_capped");
  const matches = isAnswered && !more ? new Map(owners.map(({ owner, count: found }) => [owner === "." && hasLoose ? LOOSE : owner, found])) : undefined;
  const total = `${count(meta?.page?.total ?? 0)}${meta?.page?.total_exact === false ? "+" : ""}`;

  useEffect(() => field.current?.focus(), [focusTurn]);
  useEffect(() => setClosed(new Set()), [answered]);
  useLayoutEffect(() => {
    panel.current?.querySelector('[role="option"][aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
  }, [current]);

  const toggle = (path: string) =>
    setClosed((paths) => {
      const next = new Set(paths);
      if (!next.delete(path)) next.add(path);
      return next;
    });
  const everything = () => search.setScope(new Set([...repos.filter((repo) => !repo.error).map(({ id }) => id), ...(hasLoose ? [LOOSE] : [])]));

  return (
    <div ref={panel} className="rv-panel">
      <Pane title={t("codeSearch")}>
        <div className="cs-head">
          <form
            className="fl-search cs-query"
            role="search"
            onSubmit={(event) => {
              event.preventDefault();
              search.step(1);
            }}
          >
            <label>
              <SearchIcon />
              <input ref={field} type="search" aria-label={t("searchCode")} placeholder={t("search")} value={query} onChange={(event) => search.setQuery(event.target.value)} />
              {TOGGLES.map(({ key, glyph, label }) => (
                <button key={key} type="button" className="cs-toggle" aria-label={label} aria-pressed={search.toggles[key]} onClick={() => search.toggle(key)}>
                  {glyph}
                </button>
              ))}
            </label>
          </form>
          {search.scopeReady && <ScopePicker key={root} root={root} repos={repos} loose={hasLoose ? 1 : 0} selected={scope} onChange={search.setScope} matches={matches} labels={SCOPE_LABELS} />}
          <div className="ws-found" role="status" aria-busy={isBusy}>
            {isAnswered && !failure && (
              <span>
                {hits.length === 0 ? t("noResults") : t("hitsInFilesMoreFiles", { hits: total, files: count(new Set(hits.map(({ path }) => path)).size), more: more ? "+" : "" })}
              </span>
            )}
            {isAnswered && capped && (
              <span className="rv-warn" lang="en" data-tip={capped.message}>
                {t("cut")}
              </span>
            )}
          </div>
        </div>
        {failure && (
          <FailureNotice title={search.scopeReady ? t("searchFailed") : t("cannotReadTheSearchScope")} failure={failure}>
            <Button icon={<RefreshIcon />} onClick={retry}>
              {search.scopeReady ? t("searchAgain") : t("reload")}
            </Button>
          </FailureNotice>
        )}
        {search.scopeReady && scope.size === 0 && (
          <div className="rv-notice">
            <Button icon={<SelectAllIcon />} onClick={everything}>
              {t("selectAll")}
            </Button>
          </div>
        )}
        <div className="cs-results" role="listbox" aria-label={t("matchesByFile")}>
          {owners.map(({ owner, count: found, files }) => (
            <section key={owner}>
              {scope.size > 1 && (
                <h3 className="ws-owner">
                  <BranchIcon />
                  <b data-tip-overflow="">{owner === "." && hasLoose ? SCOPE_LABELS.loose : (repos.find(({ id }) => id === owner)?.name ?? owner)}</b>
                  <small>{repos.find(({ id }) => id === owner)?.branch}</small>
                  <em>{count(found)}</em>
                </h3>
              )}
              {files.map(({ path, indexes }) => {
                const { name, folder } = placeLabel(owner, path);
                const isOpen = !closed.has(path) || indexes.includes(current);
                return (
                  <section key={path} className="cs-file" aria-label={nameIn(owner, path)}>
                    <button type="button" className="cs-file-head" aria-expanded={isOpen} onClick={() => toggle(path)}>
                      <ChevronDownIcon />
                      <b>{name}</b>
                      <span data-tip-overflow="">
                        <bdi dir="ltr">{folder}</bdi>
                      </span>
                      <em>{count(indexes.length)}</em>
                    </button>
                    {isOpen &&
                      indexes.map((index) => (
                        <div key={index} role="option" aria-selected={index === current} className="cs-hit" onClick={() => search.select(index)}>
                          <i>{hits[index]!.start_line}</i>
                          <code>
                            <Marked parts={snippetParts(hits[index]!)} />
                          </code>
                          <IconButton className="aw-hit-attach" label={t("assignTaskWithPlaceLine", { place: nameIn(owner, path), line: hits[index]!.start_line })} onClick={(event) => { event.stopPropagation(); onContext(hits[index]!); }}>
                            <AttachIcon />
                          </IconButton>
                        </div>
                      ))}
                  </section>
                );
              })}
            </section>
          ))}
          {more && (
            <Button className="cs-more" icon={<ChevronDownIcon />} onClick={more}>
              {t("showMore")}
            </Button>
          )}
        </div>
      </Pane>
    </div>
  );
}
