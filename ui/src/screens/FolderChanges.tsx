import { useEffect, useState } from "react";
import { readFolderChanges, toFailure } from "../core";
import type { FolderChanges as FolderChangesData } from "../core";
import { changedRows } from "../folderChanges";
import { count, shortAge } from "../format";
import { FileIcon, FolderIcon } from "../kit";
import { PathName, StatusLetter } from "./ReviewFiles";
import { labels, t } from "../language";

const omissionNames: Record<string, string> = labels({ ignored: "ignoredByGit", not_regular: "notARegularFile", nested_repository: "nestedRepo", secret_path: "mayContainSecretsFolderChanges", hidden: "hidden", build_directory: "buildDirectory", lock_or_minified: "lockfileOrMinified", too_large: "tooLarge", not_text: "notText", unreadable: "unreadableFolderChanges" });

interface FolderChangesProps {
  name: string;
  worktree: string;
  sessions: { id: number; name: string; started_at: number }[];
  since: number | undefined;
  onOpen: (path: string) => void;
}

export function FolderChanges({ name, worktree, sessions, since, onOpen }: FolderChangesProps) {
  const [data, setData] = useState<FolderChangesData>();
  const [problem, setProblem] = useState<string>();
  useEffect(() => {
    let current = true;
    const refresh = async () => {
      try {
        const answer = await readFolderChanges(worktree);
        if (current) { setData(answer); setProblem(undefined); }
      } catch (reason) {
        if (current) setProblem(toFailure(reason).error.message);
      }
    };
    void refresh();
    const timer = window.setInterval(() => void refresh(), 1000);
    return () => { current = false; window.clearInterval(timer); };
  }, [worktree]);
  const rows = changedRows(data?.files ?? [], sessions);
  const omitted = Object.values(data?.omitted ?? {}).reduce((total, count) => total + count, 0) + (data?.capped ?? 0);
  return (
    <div className="ws-folder-changes">
      <header>
        <FolderIcon />
        <b data-tip-overflow="">{name}</b>
        <span>
          {t("countFilesChangedSince", { count: count(rows.length + omitted), since: since === undefined ? "" : t("age", { age: shortAge(since) }) })}
        </span>
        <em data-tip={t("runGitInitInThisFolder")}>{t("noGitYet")}</em>
      </header>
      {problem && <p className="ws-problem" role="alert">{problem}</p>}
      <ul>
        {rows.map((row) => (
          <li key={row.path}>
            <button type="button" data-tip={row.path} onClick={() => onOpen(row.path)}>
              <StatusLetter file={{ status: row.status, old_path: null }} />
              <FileIcon path={row.path} status={row.status} />
              <span className="ws-folder-path">
                <PathName path={row.path} />
              </span>
              <small data-tip={row.agents.length > 1 ? t("severalAgentsWereRunningWhenThe") : undefined}>{row.agents.join(", ")}</small>
              <time>{shortAge(row.changed_at)}</time>
            </button>
          </li>
        ))}
      </ul>
      {omitted > 0 && <p className="ws-folder-omitted" data-tip={[...Object.entries(data?.omitted ?? {}).map(([reason, amount]) => `${omissionNames[reason] ?? reason}: ${amount}`), (data?.capped ?? 0) > 0 && t("overTheLimitCount", { count: data!.capped })].filter(Boolean).join("\n")}>{t("countFilesHidden", { count: count(omitted) })}</p>}
      {rows.length + omitted === 0 && <p className="ws-folder-omitted">{t("noFilesChangedSinceTheAgent")}</p>}
    </div>
  );
}
