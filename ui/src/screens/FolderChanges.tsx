import { useEffect, useState } from "react";
import { readFolderChanges, toFailure } from "../core";
import type { FolderChanges as FolderChangesData } from "../core";
import { changedRows } from "../folderChanges";
import { count, shortAge } from "../format";
import { FolderIcon } from "../kit";
import { PathName, StatusLetter } from "./ReviewFiles";

const omissionNames: Record<string, string> = { ignored: "bị gitignore", not_regular: "không phải tệp thường", nested_repository: "repo lồng", secret_path: "giống bí mật", hidden: "ẩn", build_directory: "thư mục build", lock_or_minified: "tệp khoá hoặc minified", too_large: "quá lớn", not_text: "không phải văn bản", unreadable: "không đọc được" };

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
          {count(rows.length + omitted)} tệp đổi{since === undefined ? "" : ` từ ${shortAge(since)}`}
        </span>
        <em data-tip="Chạy git init trong thư mục thì FLOW tự chuyển nó thành repo và có diff">không có diff · chưa có git</em>
      </header>
      {problem && <p className="ws-problem" role="alert">{problem}</p>}
      <ul>
        {rows.map((row) => (
          <li key={row.path}>
            <button type="button" data-tip={row.path} onClick={() => onOpen(row.path)}>
              <StatusLetter file={{ status: row.status, old_path: null }} />
              <span className="ws-folder-path">
                <PathName path={row.path} />
              </span>
              <small data-tip={row.agents.length > 1 ? "Nhiều agent chạy lúc tệp đổi" : undefined}>{row.agents.join(", ")}</small>
              <time>{shortAge(row.changed_at)}</time>
            </button>
          </li>
        ))}
      </ul>
      {omitted > 0 && <p className="ws-folder-omitted" data-tip={[...Object.entries(data?.omitted ?? {}).map(([reason, amount]) => `${omissionNames[reason] ?? reason}: ${amount}`), (data?.capped ?? 0) > 0 && `vượt giới hạn: ${data!.capped}`].filter(Boolean).join("\n")}>Không hiện {count(omitted)} tệp</p>}
      {rows.length + omitted === 0 && <p className="ws-folder-omitted">Chưa có tệp nào đổi từ lúc agent chạy</p>}
    </div>
  );
}
