import { useEffect, useState } from "react";
import { failureReason, readConnection, setConnectionChecks } from "../core";
import { ServerIcon, SettingRow, Switch } from "../kit";
import { t } from "../language";

export function ConnectionSettings() {
  const [isOn, setOn] = useState<boolean>();
  const [isSaving, setSaving] = useState(false);
  const [problem, setProblem] = useState<string>();
  useEffect(() => {
    readConnection().then(({ enabled }) => setOn(enabled), (reason: unknown) => setProblem(failureReason(reason)));
  }, []);
  const toggle = async (enabled: boolean) => {
    setSaving(true);
    setProblem(undefined);
    try {
      setOn((await setConnectionChecks(enabled)).enabled);
    } catch (reason) {
      setProblem(failureReason(reason));
    } finally {
      setSaving(false);
    }
  };
  return (
    <SettingRow icon={<ServerIcon />} label={t("measureTheConnection")} labelId="connection-checks" detail={t("pingsTargetEveryTenSeconds")} detailId="connection-checks-details" error={problem}>
      <Switch labelledBy="connection-checks" describedBy="connection-checks-details" checked={isOn ?? false} disabled={isOn === undefined || isSaving} onChange={(next) => void toggle(next)} />
    </SettingRow>
  );
}
