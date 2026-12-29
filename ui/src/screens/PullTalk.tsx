import { useState } from "react";
import type { ReactNode } from "react";
import type { CodeThread, PullEntry, PullNote, PullRequest } from "../core";
import { count, exactTime, shortAge } from "../format";
import { AskIcon, CheckIcon, ChevronDownIcon, DiffIcon, DiffView, EyeIcon, FileIcon, MinusIcon, PullRequestIcon } from "../kit";
import { omittedTip } from "../omitted";
import { REVIEW_LABELS } from "../pullRequest";
import { Markdown } from "./Markdown";
import { toRow } from "./reviewFile";
import { t } from "../language";
import "./pullTalk.css";

const REVIEW_ICONS: Record<string, ReactNode> = { approved: <CheckIcon />, changes_requested: <DiffIcon />, dismissed: <MinusIcon /> };
const CODE_LABELS = { comment: "", get redacted() { return t("redacted"); }, get redactedReason() { return t("mayContainSecrets"); } };
const NO_CARDS = new Map<number, ReactNode>();
const ignore = () => undefined;

export function PullTalk({ pull }: { pull: PullRequest }) {
  return (
    <div className="pr-body" tabIndex={0} role="region" aria-label={t("descriptionCommentsAndReviews")}>
      <ol className="pr-talk">
        <li data-kind="description">
          <span className="pr-node"><PullRequestIcon /></span>
          <Card note={pull.description} deed={t("openedThePr")} empty={t("noDescription")} />
        </li>
        {pull.talk.map((entry, index) => <Entry key={index} entry={entry} />)}
      </ol>
      {pull.omitted > 0 && <p className="lc-empty">{t("countOlderItemsNotShown", { count: count(pull.omitted) })}</p>}
    </div>
  );
}

function Entry({ entry: { note, verdict, threads } }: { entry: PullEntry }) {
  if (verdict === null) return (
    <li data-kind="comment">
      <span className="pr-node"><AskIcon /></span>
      <Card note={note} deed={t("commented")} />
    </li>
  );
  const deed = REVIEW_LABELS[verdict] ?? verdict;
  return (
    <li data-kind="review" data-verdict={verdict}>
      <span className="pr-node">{REVIEW_ICONS[verdict] ?? <EyeIcon />}</span>
      {note.text.trim() ? <Card note={note} deed={deed} /> : <article className="pr-event"><Byline note={note} deed={deed} /></article>}
      {threads.map((thread, index) => <Thread key={index} thread={thread} />)}
    </li>
  );
}

function Card({ note, deed, empty }: { note: PullNote; deed: string; empty?: string }) {
  const text = note.text.trim();
  return (
    <article className="pr-card">
      <Byline note={note} deed={deed} />
      {text ? <Markdown text={text} /> : <p className="lc-empty">{empty}</p>}
    </article>
  );
}

function Byline({ note: { author, is_bot, written_at }, deed }: { note: PullNote; deed?: string }) {
  const at = Date.parse(written_at ?? "");
  const name = author ?? t("deletedAccount");
  return (
    <header>
      <span className="pr-face" data-bot={is_bot || undefined} aria-hidden="true">{name.slice(0, 1).toUpperCase()}</span>
      <b data-tip-overflow="">{name}</b>
      {is_bot && <span className="pr-tag">bot</span>}
      {deed && <span className="pr-deed">{deed}</span>}
      {!Number.isNaN(at) && <time data-tip={exactTime(at)}>{shortAge(at)}</time>}
    </header>
  );
}

function Thread({ thread: { path, line, is_resolved, is_outdated, code, code_omitted, code_hidden, notes } }: { thread: CodeThread }) {
  const [isOpen, setOpen] = useState(!is_resolved);
  return (
    <section className="pr-thread" aria-label={t("commentOnPath", { path })} data-resolved={is_resolved || undefined}>
      <button type="button" aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}>
        <ChevronDownIcon />
        <FileIcon path={path} />
        <code data-tip-overflow="">{path}{line !== null && <b>:{line}</b>}</code>
        {is_outdated && <span className="pr-tag">{t("outdated")}</span>}
        {is_resolved && <span className="pr-tag" data-done=""><CheckIcon />{t("resolved")}</span>}
        <span className="pr-count"><AskIcon />{count(notes.length)}</span>
      </button>
      {isOpen && <>
        {code_hidden && <p className="lc-empty">{omittedTip({ path, reason: code_hidden })}</p>}
        {code.length > 0 && <div className="pr-code" data-wrap="">
          <DiffView rows={code.map((item) => toRow({ ...item, hunk: 0 }))} headers={code_omitted > 0 ? [t("countLinesAbove", { count: count(code_omitted) })] : []} mode="inline" labels={CODE_LABELS} span={undefined} cards={NO_CARDS} onPick={ignore} />
        </div>}
        <ol>{notes.map((note, index) => <li key={index}><Byline note={note} deed={index > 0 ? t("replied") : undefined} /><Markdown text={note.text.trim()} /></li>)}</ol>
      </>}
    </section>
  );
}
