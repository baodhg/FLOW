import { Button, FileIcon, LockIcon, RulesIcon, SettingsIcon, ShareIcon, StatusBar, StatusFacts } from "../kit";
import type { StatusSegment } from "../kit";
import type { Meta, OpenedFolder } from "../core";
import { count } from "../format";
import { modelStatus } from "../modelState";
import { LEVELS, SHARED_DATA, isLevel, sharingKey, valueOf } from "./settingsCatalog";
import type { ModuleId, Overrides } from "./settingsCatalog";
import { ModelMark } from "./ModelMark";
import { ResourceStrip } from "./ResourceStrip";
import { SKIP_LABELS } from "./skipLabels";
import { useModelState } from "./useResources";
import { currentLocale, t } from "../language";

const SAMPLE_HARNESS = "1.7.1";

function Sample() {
  return <p>{t("sampleDataNotConnectedToThe")}</p>;
}

interface AppStatusProps {
  folder: OpenedFolder | undefined;
  lastRead: Meta | undefined;
  overrides: Overrides;
  onSettings: (module: ModuleId) => void;
}

export function AppStatus({ folder, lastRead, overrides, onSettings }: AppStatusProps) {
  const endpoint = valueOf(overrides, "model.endpoint") as string;
  const model = modelStatus(useModelState(endpoint));
  const stored = folder && overrides[sharingKey(folder.path)];
  const rank = isLevel(stored) ? LEVELS.findIndex((level) => level.value === stored) : 0;
  const level = LEVELS[rank]!;
  const usesHarness = valueOf(overrides, "harness.enabled") as boolean;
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
      icon: rank === 0 ? <LockIcon /> : <ShareIcon />,
      label: t("sharing"),
      value: t("levelSample", { level: level.label }),
      details: (
        <>
          <h3>{rank === 0 ? t("thisRepoIsNotSharedWith") : t("otherAgentsCanReadThisRepo", { level: level.label })}</h3>
          <p>{rank === 0 ? t("onlyFlowOnThisMachineReads") : t("sharedItems", { items: SHARED_DATA.filter((item) => item.from <= rank).map((item) => item.label.toLowerCase()).join(", ") })}</p>
          <Sample />
          {link("sharing", t("changeSharingLevel"))}
        </>
      ),
    },
  ];
  if (valueOf(overrides, "layout.status_harness")) {
    segments.push({
      id: "harness",
      icon: <RulesIcon />,
      label: "Harness",
      value: usesHarness ? t("versionSample", { version: SAMPLE_HARNESS }) : t("off"),
      align: "end",
      details: (
        <>
          <h3>{usesHarness ? t("usingProjectRules") : t("off")}</h3>
          <Sample />
          <p>{usesHarness ? t("rulesAndMemoryAreAddedTo") : t("flowStillWorksOnlyWithoutProject")}</p>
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
