import { Button, FileIcon, LockIcon, RulesIcon, SettingsIcon, ShareIcon, StatusBar, StatusFacts } from "../kit";
import type { StatusSegment } from "../kit";
import { failureReason } from "../core";
import type { Failure, Meta, OpenedFolder } from "../core";
import { count } from "../format";
import { modelStatus } from "../modelState";
import { accessText, harnessText } from "../projectStatus";
import { valueOf } from "./settingsCatalog";
import type { ModuleId, Overrides } from "./settingsCatalog";
import { ModelMark } from "./ModelMark";
import { ResourceStrip } from "./ResourceStrip";
import { SKIP_LABELS } from "./skipLabels";
import { useHarnessStatus, useMcpAccess } from "./useProjectStatus";
import { useModelState } from "./useResources";
import { currentLocale, t } from "../language";

interface AppStatusProps {
  folder: OpenedFolder | undefined;
  lastRead: Meta | undefined;
  overrides: Overrides;
  onSettings: (module: ModuleId) => void;
}

const waitingText = (folder: OpenedFolder | undefined, failure?: Failure) => (failure ? t("unreadable") : folder ? t("readingHistoryDialog") : t("noFolderChosen"));

export function AppStatus({ folder, lastRead, overrides, onSettings }: AppStatusProps) {
  const endpoint = valueOf(overrides, "model.endpoint") as string;
  const model = modelStatus(useModelState(endpoint));
  const usesHarness = valueOf(overrides, "harness.enabled") as boolean;
  const access = useMcpAccess(folder?.path);
  const sharing = access.data && accessText(access.data);
  const harness = useHarnessStatus(folder?.path, usesHarness);
  const rules = harness.data && harnessText(harness.data);
  const scanned = lastRead?.workspace;
  const skipped = Object.entries(scanned?.skipped ?? {});
  const skippedTotal = skipped.reduce((sum, [, amount]) => sum + amount, 0);
  const link = (module: ModuleId, text: string) => (
    <Button icon={<SettingsIcon />} onClick={() => onSettings(module)}>
      {text}
    </Button>
  );

  const segments: StatusSegment[] = [
    {
      id: "model",
      icon: <ModelMark state={model.mark} />,
      label: "Model",
      value: model.text,
      details: (
        <>
          <h3 className="model-title"><ModelMark state={model.mark} />{model.text}</h3>
          {model.reason && <p>{t("hintCodeSearchStillWorks", { hint: model.mark === "unreachable" ? t("startLlamaServerAtThisAddress") : t("checkLlamaServerAndThisAddress") })}</p>}
          <StatusFacts rows={model.reason ? [[t("address"), endpoint], [t("reason"), model.reason]] : [[t("address"), endpoint]]} />
          {link("model", t("modelSettings"))}
        </>
      ),
    },
    {
      id: "reading",
      icon: <FileIcon />,
      label: t("skipped"),
      value: scanned ? t("countItems", { count: count(skippedTotal) }) : t("notRead"),
      details: (
        <>
          <h3>{scanned ? t("whatFlowHasRead") : t("flowHasNotReadAnyRepo")}</h3>
          <p>{t("skippedAndRedactedPartsAreAlways")}</p>
          {folder && lastRead && scanned && (
            <StatusFacts
              rows={[
                ["Repo", folder.path],
                [t("filesRead"), count(scanned.files)],
                ...skipped.map(([reason, amount]): [string, string] => [SKIP_LABELS[reason] ?? reason, count(amount)]),
                [t("redactedLines"), scanned.redacted_lines_exact ? count(scanned.redacted_lines) : `≥ ${count(scanned.redacted_lines)}`],
                [t("readAt"), new Date(lastRead.generated_at).toLocaleString(currentLocale())],
              ]}
            />
          )}
          {link("safety", t("viewSafeguards"))}
        </>
      ),
    },
    {
      id: "sharing",
      icon: !sharing || sharing.level === "none" ? <LockIcon /> : <ShareIcon />,
      label: "MCP",
      value: sharing?.value ?? waitingText(folder, access.failure),
      details: (
        <>
          <h3>{sharing?.title ?? (access.failure ? t("cannotReadMcpPermissions") : waitingText(folder))}</h3>
          <p>{sharing?.detail ?? (access.failure && failureReason(access.failure))}</p>
          {sharing && <StatusFacts rows={sharing.rows} />}
          {link("mcp", t("mcpSettings"))}
        </>
      ),
    },
  ];
  if (valueOf(overrides, "layout.status_harness")) {
    segments.push({
      id: "harness",
      icon: <RulesIcon />,
      label: "Harness",
      value: usesHarness ? rules?.value ?? waitingText(folder, harness.failure) : t("off"),
      align: "end",
      details: (
        <>
          <h3>{usesHarness ? rules?.title ?? (harness.failure ? t("harnessFailed") : waitingText(folder)) : t("off")}</h3>
          {usesHarness && <p>{rules?.detail ?? (harness.failure && failureReason(harness.failure))}</p>}
          <p>{usesHarness && harness.data?.state === "ready" ? t("rulesAndMemoryAreAddedTo") : t("flowStillWorksOnlyWithoutProject")}</p>
          {link("harness", t("harnessSettings"))}
        </>
      ),
    });
  }
  return (
    <StatusBar label={t("status")} segments={segments}>
      {(valueOf(overrides, "layout.status_machine") as boolean) && <ResourceStrip />}
    </StatusBar>
  );
}
