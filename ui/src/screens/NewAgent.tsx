import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { FormEvent } from "react";
import { createPortal } from "react-dom";
import { planOf } from "../agentPlace";
import { PATH_PROBLEM, agentName, agentNote } from "../agentText";
import { createAgentSession, readWorktreeSetup, toFailure } from "../core";
import type { AgentSession, WorktreeChoice, WorktreeSetupConfig } from "../core";
import { AgentBrandIcon, AgentIcon, BranchIcon, Button, CheckIcon, FolderIcon, LockIcon, SegmentedControl, SettingsIcon, StatusIcon, Switch, TerminalIcon, WorktreeIcon } from "../kit";
import { ProviderMark } from "./AgentParts";
import { branchName } from "./ReviewContext";
import type { Agents } from "./useAgents";
import "./worktree-setup.css";

interface NewAgentProps {
  worktree: WorktreeChoice & { id: string };
  anchor: DOMRect | undefined;
  root: HTMLElement;
  agents: Agents;
  taken: string[];
  sharing: string[];
  onSettings: () => void;
  onCreated: (session: AgentSession) => Promise<void>;
  onClose: () => void;
}

type PlaceKind = "new_worktree" | "here";
const EDGE = 8;
const WIDTH = 320;

export function NewAgent({ worktree, anchor, root, agents, taken, sharing, onSettings, onCreated, onClose }: NewAgentProps) {
  const usable = (agents.agents ?? []).filter((agent) => agent.program_found);
  const enabled = usable.filter((agent) => agent.enabled);
  const [kind, setKind] = useState<PlaceKind>("new_worktree");
  const [wanted, setWanted] = useState<string>();
  const [typed, setTyped] = useState<string>();
  const [isBusy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string>();
  const [setup, setSetup] = useState<WorktreeSetupConfig | null>();
  const [runSetup, setRunSetup] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  const [top, setTop] = useState(anchor?.top ?? 96);
  const agent = enabled.find(({ name }) => name === wanted) ?? enabled[0];
  const name = typed ?? agentName(agent?.name ?? "", taken);
  const plan = planOf({ worktree, kind, name, directory: agents.directory ?? undefined, sharing });
  const needsFolder = plan.kind === "new_worktree" && !agents.directory;
  const canCreate = agent !== undefined && !needsFolder && !isBusy && (plan.kind === "here" || name !== "");

  useEffect(() => {
    let current = true;
    if (kind !== "new_worktree") { setSetup(null); return () => { current = false; }; }
    void readWorktreeSetup(worktree.id).then((value) => { if (current) { setSetup(value); setRunSetup(false); } }).catch((reason: unknown) => { if (current) setProblem(toFailure(reason).error.message); });
    return () => { current = false; };
  }, [kind, worktree.id]);

  useEffect(() => form.current?.querySelector<HTMLElement>("[data-first]")?.focus(), []);
  useLayoutEffect(() => {
    const height = form.current?.offsetHeight ?? 0;
    setTop(Math.max(EDGE, Math.min(anchor?.top ?? 96, innerHeight - height - EDGE)));
  });

  const create = async (event: FormEvent) => {
    event.preventDefault();
    if (!agent || !canCreate) return;
    setBusy(true);
    try {
      await onCreated(await createAgentSession(worktree.id, agent.name, plan.kind === "here" ? { kind: "here" } : { kind: "new_worktree", name, base: worktree.branch ?? worktree.base_branch ?? "HEAD" }, kind === "new_worktree" && runSetup));
      onClose();
    } catch (reason) {
      const { message, causes } = toFailure(reason).error;
      setProblem([message, ...causes].join(": "));
      setBusy(false);
    }
  };

  return createPortal(
    <div className="fl-palette-layer" onMouseDown={(event) => event.target === event.currentTarget && onClose()}>
      <form
        ref={form}
        className="ws-new"
        role="dialog"
        aria-label="Phiên agent mới"
        style={{ top, width: WIDTH, left: anchor ? Math.min(anchor.right + EDGE, innerWidth - WIDTH - EDGE) : (innerWidth - WIDTH) / 2 }}
        onSubmit={(event) => void create(event)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && (event.target as HTMLElement).role === "radio") {
            event.preventDefault();
            form.current?.requestSubmit();
          }
          if (event.key !== "Escape") return;
          event.stopPropagation();
          onClose();
        }}
      >
        {worktree.kind === "git" && <SegmentedControl
          label="Nơi chạy"
          value={kind}
          onChange={setKind}
          options={[
            { value: "new_worktree", label: "Worktree mới", icon: <WorktreeIcon /> },
            { value: "here", label: "Chạy tại đây", icon: <BranchIcon /> },
          ]}
        />}
        <div className="ws-new-agents" role="radiogroup" aria-label="Agent">
          {(agents.agents ?? []).map((item) => (
            <div key={item.name} className="ws-new-agent" data-off={!enabled.includes(item) || undefined}>
              <button
                type="button"
                role="radio"
                aria-checked={item === agent}
                disabled={!enabled.includes(item)}
                data-first={item === agent || undefined}
                onClick={() => {
                  setWanted(item.name);
                  setTyped(undefined);
                }}
              >
                <AgentBrandIcon family={item.family} />
                <span>
                  <b>
                    {item.name}
                    {item.program_found && <ProviderMark provider={item.provider} />}
                  </b>
                  {!item.program_found && <small>{agentNote(item)}</small>}
                </span>
                {item === agent && <CheckIcon />}
              </button>
              {item.program_found && !item.enabled && (
                <Button icon={<CheckIcon />} onClick={() => void agents.toggle(item.name, true)}>
                  Bật
                </Button>
              )}
            </div>
          ))}
          {usable.length === 0 && (
            <div className="ws-new-agent">
              <StatusIcon state="idle" />
              <span>{agents.agents ? "Chưa có agent nào chạy được" : "Đang tìm agent"}</span>
              <Button icon={<SettingsIcon />} onClick={onSettings}>
                Cài đặt
              </Button>
            </div>
          )}
        </div>
        {plan.kind === "new_worktree" && !needsFolder && (
          <label className="ws-new-name">
            <span>agent/</span>
            <input aria-label="Tên nhánh và thư mục" value={name} spellCheck={false} onChange={(event) => setTyped(event.target.value)} />
          </label>
        )}
        <p className="ws-new-from">
          <BranchIcon />
          <b data-tip-overflow="">{branchName(worktree)}</b>
        </p>
        {kind === "new_worktree" && setup && (
          <div className="ws-new-setup" data-tip={`Chép ${setup.copy.join(", ") || "—"}\nDùng chung ${setup.shared.join(", ") || "—"}`}>
            <TerminalIcon />
            <code id="ws-new-setup-label">{setup.setup ?? "—"}</code>
            {!setup.approved && <span aria-label="Cần duyệt"><LockIcon /></span>}
            <Switch labelledBy="ws-new-setup-label" checked={runSetup && setup.approved} disabled={!setup.approved} onChange={setRunSetup} />
          </div>
        )}
        <section className="ws-new-plan" aria-label="Sẽ làm">
          <b>Sẽ làm</b>
          <p><FolderIcon /><code data-tip-overflow="">{plan.path ?? worktree.path}</code></p>
          <p><BranchIcon /><span>{plan.branch ?? "Không có nhánh"}</span></p>
          {plan.sharing.length > 0 && <p className="ws-new-shared"><AgentIcon /><span>Dùng chung tệp với {plan.sharing.join(", ")}</span></p>}
        </section>
        {agents.pathError && (
          <p className="ws-problem" role="alert" data-tip={agents.pathError.message}>
            <StatusIcon state="failed" />
            <span>{PATH_PROBLEM}</span>
          </p>
        )}
        {(problem ?? agents.failure?.error.message) && (
          <p className="ws-problem" role="alert">
            <StatusIcon state="failed" />
            <span>{problem ?? agents.failure?.error.message}</span>
          </p>
        )}
        {needsFolder ? (
          <Button icon={<FolderIcon />} variant="primary" data-first="" onClick={() => void agents.chooseDirectory()}>
            Chọn thư mục worktree
          </Button>
        ) : (
          <Button type="submit" icon={<AgentIcon />} variant="primary" shortcutLabel="↵" disabled={!canCreate}>
            {worktree.kind === "folder" ? "Chạy trong thư mục" : plan.kind === "here" ? "Chạy tại đây" : "Tạo và chạy"}
          </Button>
        )}
      </form>
    </div>,
    root,
  );
}
