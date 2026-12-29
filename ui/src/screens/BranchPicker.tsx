import { useEffect, useState } from "react";
import type { KeyboardEvent } from "react";
import type { Branches, GitAction } from "../core";
import { BranchIcon, Button, CloseIcon, CloudIcon, IconButton, LayersIcon, PlusIcon } from "../kit";
import { branchOptions } from "../gitBranches";
import type { BranchPurpose } from "../gitBranches";
import { labels, t } from "../language";

const HINTS: Record<BranchPurpose, string> = labels({ switch: "findOrNameANewBranch", merge: "branchToMergeIntoThisOne", rebase: "branchToRebaseOnto", delete: "branchToDelete" });

interface Props {
  branches: Branches;
  current: string | null;
  purpose: BranchPurpose;
  onOpened: () => void;
  onPick: (action: GitAction) => void;
  onClose: () => void;
}

export function BranchPicker({ branches, current, purpose, onOpened, onPick, onClose }: Props) {
  useEffect(onOpened, []);
  const [text, setText] = useState("");
  const [active, setActive] = useState(0);
  const options = branchOptions(branches, current, purpose, text);
  const at = Math.min(active, options.length - 1);
  const onKeyDown = (event: KeyboardEvent) => {
    const option = options[at];
    if (event.key === "ArrowDown") setActive(Math.min(at + 1, options.length - 1));
    else if (event.key === "ArrowUp") setActive(Math.max(at - 1, 0));
    else if (event.key === "Enter") option && !option.heldBy && onPick(option.action);
    else if (event.key === "Escape") onClose();
    else return;
    event.preventDefault();
    event.stopPropagation();
  };
  return (
    <div className="lc-picker" onKeyDown={onKeyDown}>
      <div>
        <input autoFocus role="combobox" aria-expanded aria-controls="lc-branches" aria-label={HINTS[purpose]} placeholder={HINTS[purpose]} spellCheck={false} value={text} onChange={(event) => { setText(event.target.value); setActive(0); }} />
        <IconButton label={t("close")} onClick={onClose}><CloseIcon /></IconButton>
      </div>
      <ul id="lc-branches" role="listbox" aria-label={t("branch")}>
        {options.map((option, index) => (
          <li key={option.key} role="option" aria-selected={index === at} aria-disabled={option.heldBy !== undefined || undefined} ref={(row) => { if (index === at) row?.scrollIntoView({ block: "nearest" }); }}
            data-tip={option.heldBy && t("openInPlace", { place: option.heldBy })} onClick={() => !option.heldBy && onPick(option.action)}>
            {option.isNew ? <PlusIcon /> : option.isRemote ? <CloudIcon /> : <BranchIcon />}
            <b data-tip-overflow="">{option.label}</b>
            {option.commit && <small className="lc-sha">{option.commit.slice(0, 7)}</small>}
            {option.heldBy && <small>{t("anotherWorktree")}</small>}
            {option.isNew && <small>{t("newBranch")}</small>}
          </li>
        ))}
        {options.length === 0 && <li className="lc-empty">{t("noMatchingBranches")}</li>}
      </ul>
    </div>
  );
}

export function StashForm({ onStash, onClose }: { onStash: (message: string) => void; onClose: () => void }) {
  const [message, setMessage] = useState("");
  return (
    <form className="lc-picker" onSubmit={(event) => { event.preventDefault(); onStash(message); }} onKeyDown={(event) => { if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); onClose(); } }}>
      <div>
        <input autoFocus aria-label={t("stashName")} placeholder={t("stashName")} value={message} onChange={(event) => setMessage(event.target.value)} />
        <Button type="submit" icon={<LayersIcon />}>Stash</Button>
        <IconButton label={t("close")} onClick={onClose}><CloseIcon /></IconButton>
      </div>
    </form>
  );
}
