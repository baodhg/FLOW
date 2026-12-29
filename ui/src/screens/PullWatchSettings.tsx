import { useEffect, useState } from "react";
import { failureReason, readPullWatch, setPullWatch } from "../core";
import { PullRequestIcon, SettingRow, Switch } from "../kit";
import { forgetWatched } from "./usePullWatch";
import { t } from "../language";

export function PullWatchSettings() {
  const [isOn, setOn] = useState<boolean>();
  const [isSaving, setSaving] = useState(false);
  const [problem, setProblem] = useState<string>();
  useEffect(() => {
    readPullWatch().then(setOn, (reason: unknown) => setProblem(failureReason(reason)));
  }, []);
  const toggle = async (enabled: boolean) => {
    setSaving(true);
    setProblem(undefined);
    try {
      setOn(await setPullWatch(enabled));
      forgetWatched();
    } catch (reason) {
      setProblem(failureReason(reason));
    } finally {
      setSaving(false);
    }
  };
  return (
    <SettingRow
      icon={<PullRequestIcon />}
      label={t("watchThePrAndCiOf")}
      labelId="pull-watch"
      detail={t("whileTheWindowIsOpenGithub")}
      detailId="pull-watch-details"
      error={problem}
    >
      <Switch labelledBy="pull-watch" describedBy="pull-watch-details" checked={isOn ?? false} disabled={isOn === undefined || isSaving} onChange={(next) => void toggle(next)} />
    </SettingRow>
  );
}
