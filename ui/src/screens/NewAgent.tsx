import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { FormEvent } from "react";
import { createPortal } from "react-dom";
import { planOf } from "../agentPlace";
import { pathProblem, agentName, agentNote, takenBranch } from "../agentText";
import { createAgentSession, readWorktreeSetup, toFailure } from "../core";
import type { AgentSession, WorktreeChoice, WorktreeSetupConfig } from "../core";
import { AgentIcon, BranchIcon, Button, CheckIcon, CloseIcon, FolderIcon, IconButton, LockIcon, SegmentedControl, SettingsIcon, StatusIcon, Switch, TerminalIcon, TooltipLayer, WorktreeIcon } from "../kit";
import { LaunchNotice, type LaunchIssue } from "./FailureNotice";
import { AgentChoice } from "./AgentParts";
import { branchName } from "./ReviewContext";
import type { Agents } from "./useAgents";
import { focusTab } from "./focusTab";
import { radioKeys } from "./radioKeys";
import { t } from "../language";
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
const WIDTH = 360;

export function NewAgent({ worktree, anchor, root, agents, taken, sharing, onSettings, onCreated, onClose }: NewAgentProps) {
  const usable = (agents.agents ?? []).filter((agent) => agent.program_found);
  const enabled = usable.filter((agent) => agent.enabled);
  const [kind, setKind] = useState<PlaceKind>("new_worktree");
  const [wanted, setWanted] = useState<string>();
  const [typed, setTyped] = useState<string>();
  const [isBusy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string>();
  const [issue, setIssue] = useState<LaunchIssue>();
  const [refused, setRefused] = useState<string[]>([]);
  const [setup, setSetup] = useState<WorktreeSetupConfig | null>();
  const [stdioAgent, setStdioAgent] = useState<string>();
  const [runSetup, setRunSetup] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null);
  const form = useRef<HTMLFormElement>(null);
  const hasStarted = useRef(false);
  const [top, setTop] = useState(anchor?.top ?? 96);
  const agent = enabled.find(({ name }) => name === wanted) ?? enabled[0];
  const supportsStdio = agent?.family === "codex" && agent.arguments.length === 0;
  const useStdio = supportsStdio && stdioAgent === agent.name;
  const name = typed ?? agentName(agent?.name ?? "", [...taken, ...refused]);
  const plan = planOf({ worktree, kind, name, directory: agents.directory ?? undefined, sharing });
  const needsFolder = plan.kind === "new_worktree" && !agents.directory;
  const canCreate = agent !== undefined && !needsFolder && !isBusy && (plan.kind === "here" || name !== "");

  useEffect(() => {
    let current = true;
    if (kind !== "new_worktree") { setSetup(null); return () => { current = false; }; }
    void readWorktreeSetup(worktree.id).then((value) => { if (current) { setSetup(value); setRunSetup(false); } }).catch((reason: unknown) => { if (current) setProblem(toFailure(reason).error.message); });
    return () => { current = false; };
  }, [kind, worktree.id]);

  useEffect(() => {
    const previous = document.activeElement;
    const element = dialog.current!;
    element.showModal();
    return () => {
      element.close();
      requestAnimationFrame(() => {
        if (hasStarted.current) return focusTab(document.querySelector(".fl-root"));
        if (document.activeElement !== document.body || !(previous instanceof HTMLElement) || !previous.isConnected) return;
        previous.focus();
        if (document.activeElement === document.body && previous.hasAttribute("data-new-agent")) {
          previous.parentElement?.querySelector("button")?.focus();
        }
      });
    };
  }, []);
  useLayoutEffect(() => {
    if (isBusy) dialog.current?.focus();
  }, [isBusy]);
  useEffect(() => {
    if (!issue && !isBusy) form.current?.querySelector<HTMLElement>("[data-first]")?.focus();
  }, [issue, isBusy]);
  useLayoutEffect(() => {
    const place = () => {
      const height = form.current?.offsetHeight ?? 0;
      setTop(Math.max(EDGE, Math.min(anchor?.top ?? 96, innerHeight - height - EDGE)));
    };
    place();
    const observer = new ResizeObserver(place);
    if (form.current) observer.observe(form.current);
    window.addEventListener("resize", place);
    return () => { observer.disconnect(); window.removeEventListener("resize", place); };
  }, [anchor?.top]);

  const create = async () => {
    if (!agent || !canCreate) return;
    setBusy(true);
    setIssue(undefined);
    setProblem(undefined);
    let launched = false;
    try {
      const session = await createAgentSession(worktree.id, agent.name, plan.kind === "here" ? { kind: "here" } : { kind: "new_worktree", name, base: worktree.branch ?? worktree.base_branch ?? "HEAD" }, kind === "new_worktree" && runSetup, useStdio);
      launched = true;
      await onCreated(session);
      hasStarted.current = true;
      onClose();
    } catch (reason) {
      const failure = toFailure(reason);
      const { message, causes } = failure.error;
      const branch = takenBranch(message);
      if (branch) setRefused((names) => [...names, branch]);
      if (!launched && !branch && failure.recovery) setIssue({ failure, failedAt: Date.now() });
      else setProblem(branch ? t("branchBranchAlreadyExists", { branch }) : [message, ...causes].join(": "));
      setBusy(false);
    }
  };

  return createPortal(
    <dialog ref={dialog} className="fl-palette-layer ws-launch-layer" aria-label={t("newAgentSession")}
      onCancel={(event) => { event.preventDefault(); if (!isBusy) onClose(); }}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.key !== "Escape") return;
        event.preventDefault();
        if (!isBusy) onClose();
      }}
      onMouseDown={(event) => !isBusy && event.target === event.currentTarget && onClose()}>
      <form
        ref={form}
        className="ws-new"
        style={{ top, width: WIDTH, left: `clamp(${EDGE}px, ${anchor ? `${anchor.right + EDGE}px` : `calc((100vw - ${WIDTH}px) / 2)`}, calc(100vw - ${WIDTH + EDGE}px))` }}
        onSubmit={(event: FormEvent) => {
          event.preventDefault();
          if (!issue) void create();
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter" && event.repeat) {
            event.preventDefault();
            return;
          }
          if (event.key === "Enter" && (event.target as HTMLElement).role === "radio") {
            event.preventDefault();
            form.current?.requestSubmit();
          }
        }}
      >
        <header className="ws-new-head">
          <AgentIcon />
          <h2>{t("newAgentSession")}</h2>
          <IconButton label={t("close")} disabled={isBusy} onClick={onClose}><CloseIcon /></IconButton>
        </header>
        <div className="ws-launch-options" inert={!!issue || isBusy}>
          {worktree.kind === "git" && <SegmentedControl
            label={t("location")}
            value={kind}
            onChange={setKind}
            options={[
              { value: "new_worktree", label: t("newWorktree"), icon: <WorktreeIcon /> },
              { value: "here", label: t("runHere"), icon: <BranchIcon /> },
            ]}
          />}
          <div className="ws-new-agents" role="radiogroup" aria-label="Agent" onKeyDown={radioKeys}>
            {(agents.agents ?? []).map((item) => (
              <div key={item.name} className="ws-new-agent" data-off={!enabled.includes(item) || undefined}>
                <AgentChoice
                  family={item.family}
                  name={item.name}
                  provider={item.program_found ? item.provider : undefined}
                  detail={item.program_found ? undefined : agentNote(item)}
                  isPicked={item === agent}
                  disabled={!enabled.includes(item)}
                  data-first={item === agent || undefined}
                  onClick={() => {
                    if (item !== agent) setStdioAgent(undefined);
                    setWanted(item.name);
                    setTyped(undefined);
                  }}
                />
                {item.program_found && !item.enabled && (
                  <Button icon={<CheckIcon />} onClick={() => void agents.toggle(item.name, true)}>
                    {t("on")}
                  </Button>
                )}
              </div>
            ))}
            {usable.length === 0 && (
              <div className="ws-new-agent">
                <StatusIcon state="idle" />
                <span>{agents.agents ? t("noAgentCanRunYet") : t("lookingForAgents")}</span>
                <Button icon={<SettingsIcon />} onClick={onSettings}>
                  {t("settings")}
                </Button>
              </div>
            )}
          </div>
          {plan.kind === "new_worktree" && !needsFolder && (
            <label className="ws-new-name">
              <span>agent/</span>
              <input aria-label={t("branchAndFolderName")} value={name} spellCheck={false} onChange={(event) => setTyped(event.target.value)} />
            </label>
          )}
          <p className="ws-new-from">
            <BranchIcon />
            <b data-tip-overflow="">{branchName(worktree)}</b>
          </p>
          {supportsStdio && (
            <div className="ws-new-setup">
              <code id="ws-codex-stdio">Codex App Server · stdio</code>
              <Switch labelledBy="ws-codex-stdio" checked={useStdio} onChange={(value) => setStdioAgent(value ? agent.name : undefined)} />
            </div>
          )}
          {kind === "new_worktree" && setup && (
            <div className="ws-new-setup" data-tip={t("copiesCopiedSharesShared", { copied: setup.copy.join(", ") || "—", shared: setup.shared.join(", ") || "—" })}>
              <TerminalIcon />
              <code id="ws-new-setup-label">{setup.setup ?? "—"}</code>
              {!setup.approved && <span aria-label={t("needsApproval")}><LockIcon /></span>}
              <Switch labelledBy="ws-new-setup-label" checked={runSetup && setup.approved} disabled={!setup.approved} onChange={setRunSetup} />
            </div>
          )}
          <section className="ws-new-plan" aria-label={t("plan")}>
            <b>{t("plan")}</b>
            <p><FolderIcon /><code data-tip-overflow="">{plan.path ?? worktree.path}</code></p>
            <p><BranchIcon /><span>{plan.branch ?? t("noBranch")}</span></p>
            {plan.sharing.length > 0 && <p className="ws-new-shared"><AgentIcon /><span>{t("sharesFilesWithAgents", { agents: plan.sharing.join(", ") })}</span></p>}
          </section>
        </div>
        {agents.pathError && (
          <p className="ws-problem" role="alert" data-tip={agents.pathError.message}>
            <StatusIcon state="failed" />
            <span>{pathProblem()}</span>
          </p>
        )}
        {(problem ?? agents.failure?.error.message) && (
          <p className="ws-problem" role="alert">
            <StatusIcon state="failed" />
            <span>{problem ?? agents.failure?.error.message}</span>
          </p>
        )}
        {issue ? <LaunchNotice key={JSON.stringify([agent?.name, agent?.model, name, plan.path, runSetup, useStdio])} issue={issue} action={t("createSession")} disabled={!canCreate}
          detail={plan.kind === "here" ? t("runAgentInTheCurrentFolder", { agent: agent?.name ?? "" })
            : t("createWorktreeNameAndRunAgent", { name, agent: agent?.name ?? "", setup: runSetup ? t("alsoRunsTheSetupCommand") : "" })}
          retry={() => void create()} dismiss={() => setIssue(undefined)} settings={onSettings} /> : needsFolder ? (
          <Button icon={<FolderIcon />} variant="primary" data-first="" onClick={() => void agents.chooseDirectory()}>
            {t("chooseWorktreeFolder")}
          </Button>
        ) : (
          <Button type="submit" icon={<AgentIcon />} variant="primary" shortcutLabel="↵" disabled={!canCreate}>
            {worktree.kind === "folder" ? t("runInFolder") : plan.kind === "here" ? t("runHere") : t("createAndRun")}
          </Button>
        )}
      </form>
      <TooltipLayer />
    </dialog>,
    root,
  );
}
