import { useEffect, useRef, useState } from "react";
import { checkForUpdates, readUpdateSettings, setUpdateChecks, failureReason } from "../core";
import type { UpdateStatus } from "../core";
import { exactTime, shortAge } from "../format";
import { Button, BellIcon, RefreshIcon, SettingRow, Switch } from "../kit";
import { scheduleUpdateChecks } from "../updates";
import { useStable } from "./useStable";
import { t } from "../language";

export function useUpdates() {
  const [status, setStatus] = useState<UpdateStatus>();
  const [problem, setProblem] = useState<string>();
  const [checking, setChecking] = useState(false);
  const [saving, setSaving] = useState(false);
  const revision = useRef(0);

  useEffect(() => {
    readUpdateSettings().then(setStatus, (reason: unknown) => setProblem(failureReason(reason)));
  }, []);

  const check = useStable(async () => {
    if (!status?.enabled || checking || saving) return;
    const turn = revision.current;
    setChecking(true);
    try {
      const result = await checkForUpdates();
      if (turn === revision.current) {
        setStatus(result);
        setProblem(undefined);
      }
    } catch (reason) {
      if (turn === revision.current) setProblem(failureReason(reason));
    } finally {
      if (turn === revision.current) setChecking(false);
    }
  });

  useEffect(() => {
    if (status?.enabled) return scheduleUpdateChecks(() => void check());
  }, [status?.enabled, check]);

  const toggle = async (enabled: boolean) => {
    setSaving(true);
    try {
      const result = await setUpdateChecks(enabled);
      revision.current++;
      setStatus(result);
      setProblem(undefined);
      setChecking(false);
    } catch (reason) {
      setProblem(failureReason(reason));
    } finally {
      setSaving(false);
    }
  };
  return { status, problem, checking, saving, toggle, check };
}

function labelFor(status: UpdateStatus | undefined, checking: boolean) {
  if (!status) return t("readingSettings");
  if (!status.enabled) return t("offUpdateSettings");
  if (checking) return t("checkingSessionChanges");
  if (status.reason) return t("checkFailed");
  if (!status.checked_at_ms) return t("notCheckedUpdateSettings");
  if (status.available) return t("versionVVersionIsAvailable", { version: status.latest! });
  return status.latest ? t("upToDate") : t("noReleasesYet");
}

export function UpdateSettings({ status, problem, checking, saving, toggle, check }: ReturnType<typeof useUpdates>) {
  const [, tick] = useState(0);
  useEffect(() => {
    const timer = setInterval(() => tick((value) => value + 1), 60_000);
    return () => clearInterval(timer);
  }, []);
  const at = status?.checked_at_ms;
  return (
    <SettingRow
      icon={<BellIcon />}
      label={status ? t("checkForUpdatesToFlowV", { version: status.current }) : t("checkForUpdates")}
      labelId="update-checks"
      detail={t("whenDeskOpensAndEvery24")}
      detailId="update-details"
      error={problem ?? status?.reason ?? undefined}
    >
      <span role="status" className="st-note">
        {problem ? t("failedUpdateSettings") : labelFor(status, checking)}
        {at && !checking ? <time data-tip={exactTime(at)}> ({shortAge(at)})</time> : null}
      </span>
      <Button icon={<RefreshIcon />} disabled={!status?.enabled || checking || saving} onClick={() => void check()}>{t("checkNow")}</Button>
      <Switch labelledBy="update-checks" describedBy="update-details" checked={status?.enabled ?? false} disabled={!status || saving} onChange={(next) => void toggle(next)} />
    </SettingRow>
  );
}
