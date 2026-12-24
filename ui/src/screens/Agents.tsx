import { useEffect, useState } from "react";
import type { AgentSession, ConfiguredAgent, OpenedFolder } from "../core";
import { createAgentSession, listAgentSessions, removeAgentWorktree, stopAgentSession } from "../core";
import { Button, EmptyState, FolderIcon, Pane, PlusIcon, SettingsIcon, SplitPane, StatusIcon, StopIcon, TrashIcon } from "../kit";
import type { SplitLayout } from "../kit";

interface AgentsProps {
  folder: OpenedFolder | null;
  agents: ConfiguredAgent[];
  split: SplitLayout;
  onSplit: (layout: SplitLayout) => void;
  onOpenSettings: () => void;
}

function stateIcon(session: AgentSession) {
  if (session.state === "running") return "current" as const;
  if (session.state === "waiting") return "waiting" as const;
  return session.state === "failed" ? "failed" as const : "done" as const;
}

function providerLabel(provider: string) {
  return ["local", "tại máy"].includes(provider.trim().toLocaleLowerCase("vi")) ? "Chạy tại máy" : `Gửi mã tới ${provider}`;
}

export function Agents({ folder, agents, split, onSplit, onOpenSettings }: AgentsProps) {
  const [sessions, setSessions] = useState<AgentSession[]>([]);
  const [activeId, setActiveId] = useState<number>();
  const [creating, setCreating] = useState(false);
  const [agentName, setAgentName] = useState(agents.find((agent) => agent.enabled)?.name ?? "");
  const [name, setName] = useState("");
  const [base, setBase] = useState("main");
  const [failure, setFailure] = useState("");
  const [confirmId, setConfirmId] = useState<number>();
  const active = sessions.find((session) => session.id === activeId) ?? sessions[0];
  const activeIndex = active ? sessions.findIndex((session) => session.id === active.id) + 1 : 0;
  const enabled = agents.filter((agent) => agent.enabled && agent.program_found);

  const refresh = async () => {
    try {
      const next = await listAgentSessions();
      setSessions(next);
      if (!activeId && next.length) setActiveId(next[0]!.id);
    } catch (error) {
      setFailure(error instanceof Error ? error.message : String(error));
    }
  };

  useEffect(() => {
    void refresh();
    const timer = window.setInterval(() => void refresh(), 1000);
    return () => window.clearInterval(timer);
  }, []);

  const create = async () => {
    try {
      const session = await createAgentSession(agentName, name, base);
      setSessions((items) => [session, ...items]);
      setActiveId(session.id);
      setCreating(false);
      setName("");
      setFailure("");
    } catch (error) {
      setFailure(error instanceof Error ? error.message : String(error));
    }
  };

  const stop = async (id: number) => {
    try { await stopAgentSession(id); await refresh(); }
    catch (error) { setFailure(error instanceof Error ? error.message : String(error)); }
  };

  const remove = async (id: number, confirmed: boolean) => {
    try {
      await removeAgentWorktree(id, confirmed);
      setSessions((items) => items.filter((session) => session.id !== id));
      setActiveId(undefined);
      setConfirmId(undefined);
      setFailure("");
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      const count = Number(message.match(/(\d+) changed files?/)?.[1]);
      if (!confirmed && Number.isFinite(count)) setConfirmId(id);
      else setFailure(message);
    }
  };

  if (!folder) return <section className="ag-empty"><EmptyState title="Chưa mở repo" /></section>;

  return (
    <div className="ag-workspace">
      <SplitPane layout={split} onLayoutChange={onSplit} separatorLabel="Độ rộng danh sách phiên"
        primary={<Pane title="Phiên agent" collapseLabel="Gập danh sách phiên" restoreLabel="Mở danh sách phiên">
          <div className="ag-toolbar">
            <Button icon={<PlusIcon />} variant="primary" disabled={!enabled.length} onClick={() => { setAgentName(enabled[0]?.name ?? ""); setCreating(true); }}>Tạo phiên</Button>
          </div>
          {!enabled.length && <EmptyState title="Chưa bật agent nào"><Button icon={<SettingsIcon />} onClick={onOpenSettings}>Cài đặt</Button></EmptyState>}
          <div className="ag-list" role="listbox" aria-label="Phiên agent">
            {sessions.map((session) => <button key={session.id} type="button" className="ag-row" role="option" aria-selected={session.id === active?.id} onClick={() => setActiveId(session.id)}>
              <StatusIcon state={stateIcon(session)} />
              <span className="ag-row-main"><b>{session.name}</b><small>{providerLabel(session.provider)}</small><span>{session.branch}</span></span>
              <em>+{session.added_lines} −{session.removed_lines}</em>
            </button>)}
          </div>
        </Pane>}
        secondary={<Pane title={active?.name ?? "Chi tiết phiên"} subtitle={active ? providerLabel(active.provider) : undefined} swapLabel="Đảo hai cột" collapseLabel="Gập chi tiết phiên" restoreLabel="Mở chi tiết phiên">
          {!active && <EmptyState title="Chưa có phiên agent" />}
          {active && <>
            <div className="ag-facts"><StatusIcon state={stateIcon(active)} /><span>{activeIndex}/{sessions.length}</span><span><b>{active.branch}</b></span><span>+{active.added_lines} −{active.removed_lines}</span><span>{active.changed_files} tệp</span></div>
            {failure && <p className="ag-error" role="alert">{failure}</p>}
            {active.discarded_output_bytes > 0 && <p className="ag-output-note">+{active.discarded_output_bytes} byte bỏ qua</p>}
            <pre className="ag-output" aria-label="Đầu ra gần nhất của agent">{active.last_output || "Chưa có đầu ra."}</pre>
            <div className="ag-danger-actions">
              {(active.state === "running" || active.state === "waiting") && <Button icon={<StopIcon />} variant="danger" onClick={() => void stop(active.id)}>Dừng agent</Button>}
              <Button icon={<TrashIcon />} variant="danger" onClick={() => void remove(active.id, false)}>Xoá worktree</Button>
            </div>
            {confirmId === active.id && <div className="ag-confirm" role="alertdialog" aria-label="Xác nhận xoá worktree">
              <b>Còn {active.changed_files} tệp đã đổi.</b>
              <p>Xoá worktree sẽ bỏ các thay đổi chưa commit.</p>
              <Button icon={<TrashIcon />} variant="danger" onClick={() => void remove(active.id, true)}>Xoá thay đổi và worktree</Button>
              <Button icon={<FolderIcon />} onClick={() => setConfirmId(undefined)}>Giữ lại</Button>
            </div>}
          </>}
        </Pane>}
      />
      {creating && <div className="ag-modal-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setCreating(false); }}>
        <section className="ag-modal" role="dialog" aria-modal="true" aria-labelledby="ag-create-title">
          <h2 id="ag-create-title">Tạo phiên agent</h2>
          <label>Agent<select value={agentName} onChange={(event) => setAgentName(event.target.value)}>{enabled.map((agent) => <option key={agent.name} value={agent.name}>{agent.name} · {agent.provider}</option>)}</select></label>
          <label>Nhánh gốc<input value={base} onChange={(event) => setBase(event.target.value)} /></label>
          <label>Tên agent<input value={name} onChange={(event) => setName(event.target.value)} placeholder="agent-one" /></label>
          <div className="ag-modal-actions"><Button icon={<PlusIcon />} variant="primary" disabled={!agentName || !name || !base} onClick={() => void create()}>Tạo và chạy</Button></div>
        </section>
      </div>}
    </div>
  );
}
