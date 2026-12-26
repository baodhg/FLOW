import { Button, FileIcon, LockIcon, MachineIcon, RulesIcon, SettingsIcon, ShareIcon, StatusBar, StatusFacts } from "../kit";
import type { StatusSegment } from "../kit";
import type { Meta, OpenedFolder } from "../core";
import { count } from "../format";
import { modelStatus } from "../modelState";
import { LEVELS, SHARED_DATA, isLevel, sharingKey, valueOf } from "./settingsCatalog";
import type { ModuleId, Overrides } from "./settingsCatalog";
import { ModelMark } from "./ModelMark";
import { SKIP_LABELS } from "./skipLabels";
import { useModelState } from "./useResources";

const SAMPLE = {
  chip: "Apple M6",
  memory: "32 GB",
  swap: "656 MB",
  harness: "1.7.1",
};

function Sample() {
  return <p>Dữ liệu mẫu, chưa nối với lõi.</p>;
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
          {model.reason && <p>{model.mark === "unreachable" ? "Mở llama-server ở địa chỉ này." : "Kiểm tra llama-server và địa chỉ này."} Tìm mã vẫn dùng được.</p>}
          <StatusFacts rows={model.reason ? [["Địa chỉ", endpoint], ["Lý do", model.reason]] : [["Địa chỉ", endpoint]]} />
          {link("model", "Cài đặt model")}
        </>
      ),
    },
    {
      id: "reading",
      icon: <FileIcon />,
      label: "Bỏ qua",
      value: scanned ? `${count(skippedTotal)} mục` : "Chưa đọc",
      details: (
        <>
          <h3>{scanned ? "Phần FLOW đã đọc" : "FLOW chưa đọc repo nào"}</h3>
          <p>Phần bị bỏ qua và bị che luôn được đếm.</p>
          {folder && lastRead && scanned && (
            <StatusFacts
              rows={[
                ["Repo", folder.path],
                ["Tệp đọc được", count(scanned.files)],
                ...skipped.map(([reason, amount]): [string, string] => [SKIP_LABELS[reason] ?? reason, count(amount)]),
                ["Dòng bị che", scanned.redacted_lines_exact ? count(scanned.redacted_lines) : `≥ ${count(scanned.redacted_lines)}`],
                ["Đọc lúc", new Date(lastRead.generated_at).toLocaleString("vi-VN")],
              ]}
            />
          )}
          {link("safety", "Xem lớp bảo vệ")}
        </>
      ),
    },
    {
      id: "sharing",
      icon: rank === 0 ? <LockIcon /> : <ShareIcon />,
      label: "Chia sẻ",
      value: level.label,
      details: (
        <>
          <h3>{rank === 0 ? "Repo này không chia sẻ cho agent khác" : `Agent khác đọc được repo này ở mức ${level.label}`}</h3>
          <p>{rank === 0 ? "Chỉ FLOW trên máy này đọc." : `Được chia sẻ: ${SHARED_DATA.filter((item) => item.from <= rank).map((item) => item.label.toLowerCase()).join(", ")}.`}</p>
          <Sample />
          {link("sharing", "Đổi mức chia sẻ")}
        </>
      ),
    },
  ];
  if (valueOf(overrides, "layout.status_harness")) {
    segments.push({
      id: "harness",
      icon: <RulesIcon />,
      label: "Harness",
      value: usesHarness ? SAMPLE.harness : "Đang tắt",
      align: "end",
      details: (
        <>
          <h3>{usesHarness ? "Đang dùng luật của dự án" : "Đang tắt"}</h3>
          <Sample />
          <p>{usesHarness ? "Luật và ghi nhớ được đưa vào ngữ cảnh." : "FLOW vẫn chạy, chỉ thiếu luật dự án trong ngữ cảnh."}</p>
          {link("harness", "Cài đặt Harness")}
        </>
      ),
    });
  }
  if (valueOf(overrides, "layout.status_machine")) {
    segments.push({
      id: "machine",
      icon: <MachineIcon />,
      label: "Swap",
      value: SAMPLE.swap,
      align: "end",
      details: (
        <>
          <h3>Máy này</h3>
          <Sample />
          <p>Swap tăng nhanh nghĩa là model đang thiếu bộ nhớ.</p>
          <StatusFacts rows={[["Chip", SAMPLE.chip], ["Bộ nhớ", SAMPLE.memory], ["Swap đang dùng", SAMPLE.swap]]} />
          {link("context", "Giảm ngân sách ngữ cảnh")}
        </>
      ),
    });
  }
  return (
    <StatusBar label="Trạng thái" segments={segments}>
      <span className="fl-status-note">Trừ Model và Bỏ qua, các mục là dữ liệu mẫu</span>
    </StatusBar>
  );
}
