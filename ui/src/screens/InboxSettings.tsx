import { useEffect, useState } from "react";
import { readInboxSettings, saveInboxSettings, failureReason } from "../core";
import type { InboxKind, InboxSettings as Settings } from "../core";
import { mutedChoices, treeLabel } from "../inbox";
import { CheckIcon, CloseIcon, QuestionIcon, SettingRow, Switch, WorktreeIcon } from "../kit";
import { useWorktrees } from "./useReview";
import { t } from "../language";
import "./inbox.css";

const KINDS: { kind: Exclude<InboxKind, "release">; label: string; icon: typeof CheckIcon }[] = [
  { kind: "waiting", get label() { return t("whenItNeedsYou"); }, icon: QuestionIcon },
  { kind: "done", get label() { return t("whenItFinishes"); }, icon: CheckIcon },
  { kind: "failed", get label() { return t("whenItFails"); }, icon: CloseIcon },
];

export const inboxWords = () => [t("notifications"), t("muteByWorktree"), ...KINDS.map(({ label }) => label)];

export function InboxSettings({ folder }: { folder: string | undefined }) {
  const [settings, setSettings] = useState<Settings>();
  const [problem, setProblem] = useState<string>();
  const [isBusy, setBusy] = useState(false);
  const list = useWorktrees(folder);
  const trees = list.data?.worktrees ?? [];

  useEffect(() => {
    readInboxSettings().then(setSettings, (reason: unknown) => setProblem(failureReason(reason)));
  }, []);

  const save = async (next: Settings) => {
    setBusy(true);
    try {
      setSettings(await saveInboxSettings(next));
      setProblem(undefined);
    } catch (reason) {
      setProblem(failureReason(reason));
    }
    setBusy(false);
  };
  const paths = settings ? mutedChoices(trees, settings.muted_worktrees) : [];

  return (
    <div className="fl-setting-group ib-settings" role="group" aria-label={t("notifications")}>
      <h3>{t("notifications")}</h3>
      {problem && (
        <p className="ib-error" role="alert">
          {problem}
        </p>
      )}
      {settings &&
        KINDS.map(({ kind, label, icon: Icon }) => (
          <SettingRow key={kind} icon={<Icon />} label={label} labelId={`ib-${kind}`}>
            <Switch labelledBy={`ib-${kind}`} checked={settings[kind]} disabled={isBusy} onChange={(isOn) => void save({ ...settings, [kind]: isOn })} />
          </SettingRow>
        ))}
      {(paths.length > 0 || list.failure) && <h4 id="ib-muted">{t("muteByWorktree")}</h4>}
      {list.failure && (
        <p className="ib-error" role="alert">
          {failureReason(list.failure)}
        </p>
      )}
      {settings &&
        paths.map((path, index) => (
          <SettingRow key={path} icon={<WorktreeIcon />} label={treeLabel(path, trees)} labelId={`ib-mute-${index}`}>
            <Switch
              labelledBy={`ib-muted ib-mute-${index}`}
              checked={settings.muted_worktrees.includes(path)}
              disabled={isBusy}
              onChange={(isMuted) => void save({ ...settings, muted_worktrees: isMuted ? [...settings.muted_worktrees, path] : settings.muted_worktrees.filter((item) => item !== path) })}
            />
          </SettingRow>
        ))}
    </div>
  );
}
