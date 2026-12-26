import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { failureReason, readSessionDiff } from "../core";
import type { SessionDiff } from "../core";
import type { DiffSource } from "../sessionDiff";
import { BranchIcon, ChevronDownIcon, IconButton, MenuButton, RefreshIcon, SegmentedControl } from "../kit";
import "./sessionChanges.css";

interface Props {
  active: DiffSource;
  others: DiffSource[];
  included: number[];
  toggle: (id: number) => void;
  children: ReactNode;
}

export function SessionChanges({ active, others, included, toggle, children }: Props) {
  const [mode, setMode] = useState<"session" | "tree">("session");
  const [refresh, setRefresh] = useState(0);
  const sources = [active, ...others.filter((source) => included.includes(source.id))];
  return <section className="ws-session-changes" aria-label="Thay đổi theo phiên">
    <SegmentedControl label="Phạm vi thay đổi" value={mode} onChange={setMode}
      options={[{ value: "session", label: "Theo phiên" }, { value: "tree", label: "Cả cây" }]} />
    {mode === "tree" ? children : <div className="fl-card ws-session-diffs">
      <div className="ws-session-tools">
        <MenuButton label="Chọn phiên xem cùng" className="fl-scope rv-compare" disabled={!others.length}
          items={others.map((source) => ({ id: String(source.id), icon: <BranchIcon />, label: source.branch, badge: source.name + " #" + source.id, tip: source.path, disabled: sources.length >= 4 && !included.includes(source.id), checked: included.includes(source.id) }))}
          onPick={(id) => toggle(Number(id))}>
          <BranchIcon /><b>{sources.length === 1 ? "Xem cùng phiên khác" : sources.length + " phiên"}</b><ChevronDownIcon />
        </MenuButton>
        <IconButton label="Đọc lại thay đổi của phiên" onClick={() => setRefresh((value) => value + 1)}><RefreshIcon /></IconButton>
      </div>
      <div className="ws-session-scroll">
        {sources.map((source) => <SessionFiles key={JSON.stringify([source.id,source.path,source.worktree])} source={source} refresh={refresh} />)}
      </div>
    </div>}
  </section>;
}

function SessionFiles({ source, refresh }: { source: DiffSource; refresh: number }) {
  const [result, setResult] = useState<SessionDiff | string>();
  const { id, worktree } = source;
  useEffect(() => {
    let cancelled = false;
    let timer: number;
    const read = async () => {
      if (!document.hidden) {
        try {
          const reply = await readSessionDiff(id, worktree);
          if (!cancelled) setResult(reply);
        } catch (error) {
          if (!cancelled) setResult(failureReason(error));
        }
      }
      if (!cancelled) timer = window.setTimeout(read, 3000);
    };
    void read();
    return () => { cancelled = true; window.clearTimeout(timer); };
  }, [id, worktree, refresh]);
  return <section className="ws-session-source" aria-label={source.name + " #" + id}>
    <header><strong>{source.name} #{id}</strong><span title={source.path}>{source.branch}</span></header>
    {result === undefined ? <p>Đang kiểm tra…</p> : typeof result === "string" ? <p role="alert">{result}</p> : <>
      {!result.files.length && <p>Chưa có thay đổi đã xác minh. Gõ <code>:track đường-dẫn</code> trước khi sửa.</p>}
      {result.files.map((file) => <article key={file.path}>
        <b>{file.path}</b>
        {file.problem ? <p>{file.problem === "Limit" ? "Tệp vượt giới hạn hiển thị." : "Không xác minh được bản hiện tại."}</p>
          : !file.added.length && !file.removed.length ? <p>Không còn thay đổi của phiên này.</p>
          : <div className="ws-session-code">{(["removed", "added"] as const).map((kind) =>
            file[kind].map(([line, text]) => <div key={kind + line} className={"fl-code-" + kind}><span>{line} {kind === "added" ? "+" : "−"}</span><code>{text}</code></div>))}</div>}
      </article>)}
      {result.omitted > 0 && <p>Còn {result.omitted} tệp ngoài giới hạn hiển thị.</p>}
    </>}
  </section>;
}
