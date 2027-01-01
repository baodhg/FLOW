import assert from "node:assert/strict";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { buildSync } from "esbuild";

type Props = Record<string, unknown>;
interface Screens {
  setLanguage: (language: "en" | "vi") => void;
  createElement: (component: unknown, props: Props) => unknown;
  renderToStaticMarkup: (element: unknown) => string;
  ResourceCard: unknown;
  ResourceChips: unknown;
  ResourceDetails: unknown;
  ConnectionDetails: unknown;
  LinkDetails: unknown;
  panelTitle: (metric: string) => string;
  totalSize: (bytes: number) => string;
}

const { outputFiles } = buildSync({
  stdin: {
    contents: `
  export { setLanguage } from "../language";
  export { createElement } from "react";
  export { renderToStaticMarkup } from "react-dom/server.edge";
  export { ResourceCard, ResourceChips } from "./ResourceStrip";
  export { ConnectionDetails, LinkDetails, panelTitle, ResourceDetails } from "./ResourceDetails";
  export { totalSize } from "../format";
`,
    resolveDir: fileURLToPath(new URL(".", import.meta.url)),
  },
  bundle: true,
  write: false,
  format: "esm",
  jsx: "automatic",
  define: { "process.env.NODE_ENV": '"production"' },
});
const screens = (await import(`data:text/javascript;base64,${Buffer.from(outputFiles[0]!.contents).toString("base64")}`)) as Screens;
screens.setLanguage("vi");
const draw = (component: unknown, props: Props) => screens.renderToStaticMarkup(screens.createElement(component, props));
const nothing = () => undefined;

const GIB = 1024 ** 3;
const sample = (age: number, load: number | null, gpu: number | null) => ({
  age_seconds: age,
  cpu: load === null ? null : { user: load, system: 0, cores: [load] },
  memory: { total: 32 * GIB, used: 16 * GIB, app: 8 * GIB, wired: 4 * GIB, compressed: 4 * GIB, swap: { total: 2 * GIB, used: GIB } },
  network: null,
  gpu: gpu === null ? null : { load: gpu, memory: GIB },
  disk: null,
});
const measured = (samples: unknown[], pressure = "normal", step = 2) => ({
  interval_seconds: 2, refresh_seconds: 2, current: null, pressure_percent: null, span_seconds: 120, step_seconds: step, newest_at: 1_000_000,
  facts: { load: null, booted_at: null, volume: null }, samples, pressure, core_groups: [],
});
const chips = (answer: unknown) => draw(screens.ResourceChips, { answer, opened: null, onPick: nothing });
const chip = (markup: string, id: string) => new RegExp(`<button[^>]*data-metric="${id}".*?</button>`, "s").exec(markup)![0];

test("dải đo có đủ sáu chỉ số, mỗi chỉ số một nút", () => {
  const markup = chips({ data: measured([sample(4, 10, null), sample(2, 20, 30), sample(0, 40, null)]) });
  assert.match(chip(markup, "cpu"), /<b>40%<\/b>/);
  assert.match(chip(markup, "memory"), /<b>50%<\/b>/);
  assert.match(chip(markup, "swap"), /<b>1,0 GB<\/b>/);
  assert.match(chip(markup, "gpu"), /<b>30%<\/b>/);
  assert.match(chip(markup, "cpu"), /<path/);
  assert.equal(markup.match(/data-metric=/g)?.length, 6);
});

test("bấm RAM thì thẻ chỉ có RAM, không kèm nút sang chỉ số khác", () => {
  const recent = { data: measured([sample(2, 10, 10), sample(0, 10, 10)]) };
  const card = draw(screens.ResourceCard, { metric: "memory", recent });
  assert.match(card, /role="dialog" aria-label="RAM"/);
  assert.doesNotMatch(card, /role="tab"|CPU|GPU|Swap|Mạng|Ổ đĩa/);
});

test("thiếu mẫu thì đường biểu đồ đứt, không nối qua khoảng trống", () => {
  const ages = [20, 18, 16, 4, 2, 0];
  const edges = (list: number[]) => chip(chips({ data: measured(list.map((age) => sample(age, 10, null))) }), "cpu").match(/data-edge/g)?.length;
  assert.equal(edges(ages), 2);
  assert.equal(edges([4, 2, 0]), 1);
});

test("vừa mở lại cửa sổ thì hiện số GPU đọc gần nhất, quá mười giây thì để trống", () => {
  const shown = (readAt: number) => chip(chips({ data: measured([12, 10, 8, 6, 4, 2, 0].map((age) => sample(age, 10, age === readAt ? 30 : null))) }), "gpu");
  assert.match(shown(2), /<b>30%<\/b>/);
  assert.match(shown(8), /<b>30%<\/b>/);
  assert.match(shown(10), /<b>30%<\/b>/);
  assert.match(shown(12), /<b>—<\/b>/);
});

test("GPU đọc mỗi mười giây khi không ai xem vẫn là một đường liền, nghỉ lâu hơn thì đứt", () => {
  const edges = (ages: number[]) => chip(chips({ data: measured(ages.map((age) => sample(age, 10, 20))) }), "gpu").match(/data-edge/g)?.length;
  assert.equal(edges([40, 30, 20, 10, 0]), 1);
  assert.equal(edges([50, 40, 10, 0]), 2);
});

test("không đọc được số đo thì hiện dấu gạch chứ không hiện 0%", () => {
  const markup = chips({ failure: { error: { code: "monitor", message: "x", hint: null, causes: [] }, meta: { request_id: "" } } });
  assert.equal(markup.match(/<b>—<\/b>/g)?.length, 6);
  assert.doesNotMatch(markup, /0%/);
});

test("áp lực bộ nhớ chỉ đổi màu RAM và swap", () => {
  const markup = chips({ data: measured([sample(0, 10, 10)], "critical") });
  assert.match(chip(markup, "memory"), /data-pressure="critical"/);
  assert.match(chip(markup, "swap"), /data-pressure="critical"/);
  assert.doesNotMatch(chip(markup, "cpu"), /data-pressure/);
});

test("khoảng dài ghi rõ mỗi điểm là trung bình bao lâu", () => {
  const details = (step: number) => draw(screens.ResourceDetails, { metric: "gpu", data: measured([sample(step, 10, 10), sample(0, 10, 10)], "normal", step), isLive: true });
  assert.match(details(300), /Trung bình 5 phút/);
  assert.doesNotMatch(details(2), /Trung bình/);
});

test("bảng mở thì số lớn theo mẫu vừa đo, không đợi điểm kế tiếp của lịch sử", () => {
  const data = { ...measured([sample(2, 10, 10), sample(0, 20, 10)]), current: sample(0, 73, null) };
  assert.match(draw(screens.ResourceDetails, { metric: "cpu", data }), /73/);
});

test("bảng CPU ghi tải 1, 5, 15 phút thành ba ô riêng, mỗi ô có nhãn và mức", () => {
  const cpu = { user: 10, system: 5, cores: Array(4).fill(15) };
  const data = { ...measured([{ ...sample(0, 10, 10), cpu }]), facts: { load: [2.5, 4.5, 8.6], booted_at: null, volume: null } };
  const markup = draw(screens.ResourceDetails, { metric: "cpu", data });
  assert.match(markup, /<dt>1 phút<\/dt><dd data-level="good">2,5<\/dd>/);
  assert.match(markup, /<dt>5 phút<\/dt><dd data-level="high">.*?4,5<\/dd>/);
  assert.match(markup, /<dt>15 phút<\/dt><dd data-level="danger">.*?8,6<\/dd>/);
  assert.match(markup, /4 nhân/);
  assert.doesNotMatch(markup, / · /);
});

test("số ở mức cao hoặc nguy hiểm có dấu và chữ đọc được, không chỉ đổi màu", () => {
  const markup = draw(screens.ResourceDetails, { metric: "cpu", data: measured([sample(0, 97, 10)]) });
  assert.match(markup, /class="resource-big" data-level="danger"><i class="resource-warning"><\/i><span class="fl-hidden">Nguy hiểm <\/span>97/);
  const calm = draw(screens.ResourceDetails, { metric: "cpu", data: measured([sample(0, 12, 10)]) });
  assert.match(calm, /class="resource-big" data-level="good">12</);
});

test("RAM đầy mà macOS báo áp lực bình thường thì không tô đỏ", () => {
  const point = sample(0, 10, 10);
  const full = { ...point, memory: { ...point.memory, used: 31 * GIB } };
  const shown = (pressure: string) => draw(screens.ResourceDetails, { metric: "memory", data: measured([full], pressure) });
  assert.match(shown("normal"), /class="resource-big" data-level="good"/);
  assert.match(shown("critical"), /class="resource-big" data-level="danger"/);
});

test("bảng GPU hiện số của mẫu vừa đo, mẫu chưa có GPU thì lấy số đọc gần nhất", () => {
  const big = (gpu: number | null) => draw(screens.ResourceDetails, { metric: "gpu", data: { ...measured([sample(2, 10, 30), sample(0, 10, null)]), current: sample(0, 10, gpu) } }).match(/<header>.*?<\/header>/s)![0];
  assert.match(big(73), /73/);
  assert.match(big(null), /30/);
  assert.match(big(73), /1,0 GB/);
});

test("RAM ghi phần trăm đang dùng và phần trăm áp lực", () => {
  const data = { ...measured([sample(0, 10, 10)]), pressure_percent: 26 };
  const markup = draw(screens.ResourceDetails, { metric: "memory", data });
  assert.match(markup, /Đang dùng<\/span><b data-level="good">50%/);
  assert.match(markup, /Áp lực<\/dt><dd data-level="good">Bình thường<\/dd>/);
  assert.match(markup, /Mức áp lực<\/dt><dd data-level="good">26%<\/dd>/);
});

test("bảng RAM để áp lực và Swap ở hàng riêng dưới biểu đồ, đầu bảng chỉ còn phần trăm đang dùng", () => {
  const markup = draw(screens.ResourceDetails, { metric: "memory", data: { ...measured([sample(0, 10, 10)]), pressure_percent: 26 } });
  const header = /<header>.*?<\/header>/s.exec(markup)![0];
  assert.equal(header.match(/class="resource-fact"/g)?.length, 1);
  assert.doesNotMatch(header, /Swap|Áp lực/);
  assert.match(markup, /Áp lực<\/dt><dd data-level="good">Bình thường</);
  assert.match(markup, /Swap<\/dt><dd data-level="good">1,0 GB/);
});

test("tổng RAM tròn số thì không kèm phần thập phân ở cả hai ngôn ngữ", () => {
  const markup = () => draw(screens.ResourceDetails, { metric: "memory", data: measured([sample(0, 10, 10)]) });
  assert.match(markup(), /\/ 32 GB/);
  screens.setLanguage("en");
  try {
    assert.match(markup(), /\/ 32 GB/);
  } finally {
    screens.setLanguage("vi");
  }
});

test("chưa đọc được thiết bị thì từng hàng hiện dấu gạch chứ không hiện số 0", () => {
  const disk = draw(screens.ResourceDetails, { metric: "disk", data: measured([sample(0, 10, 10)]) });
  for (const label of ["Tổng đã đọc", "Tổng đã ghi", "Nhiệt độ", "Tình trạng"]) assert.match(disk, new RegExp(`${label}</dt><dd>—`));
  const network = draw(screens.ResourceDetails, { metric: "network", data: measured([sample(0, 10, 10)]) });
  for (const label of ["Giao diện", "Trạng thái", "Địa chỉ MAC", "IP nội bộ"]) assert.match(network, new RegExp(`${label}</dt><dd>—`));
});

test("địa chỉ MAC không đọc được thì hiện dấu gạch kèm lý do", () => {
  const network = draw(screens.LinkDetails, { link: { interface: "en0", port: "Wi-Fi", is_active: true, hardware_address: null, is_hardware_address_hidden: true, addresses: [], received: 1, sent: 1 } });
  assert.match(network, /title="macOS không cho FLOW đọc địa chỉ này"><dt>Địa chỉ MAC<\/dt><dd>—/);
  const tunnel = draw(screens.LinkDetails, { link: { interface: "utun4", port: null, is_active: null, hardware_address: null, is_hardware_address_hidden: false, addresses: [], received: 1, sent: 1 } });
  assert.doesNotMatch(tunnel, /macOS không cho/);
  assert.match(tunnel, /Địa chỉ MAC<\/dt><dd>—/);
});

test("bảng thanh menu nối các lần đo ổ đĩa thưa thành một đường và vẫn đứt khi nghỉ lâu", () => {
  const disk = (ages: number[], read: number[]) => ages.map((age) => ({ ...sample(age, 10, null), disk: read.includes(age) ? { read: 5e6, written: 1e6 } : null }));
  const ages = Array.from({ length: 11 }, (_, index) => 20 - 2 * index);
  const paths = (read: number[]) => draw(screens.ResourceDetails, { metric: "disk", data: measured(disk(ages, read)) }).match(/<path[^>]*data-tone="strong"/g)?.length ?? 0;
  assert.equal(paths([20, 10, 0]), 1);
  assert.equal(paths([20, 0]), 1);
  assert.equal(paths([]), 0);
});

test("tổng dữ liệu giữ một số lẻ", () => {
  assert.equal(screens.totalSize(3.02e9), "3,0 GB");
  assert.equal(screens.totalSize(11.66e9), "11,7 GB");
  assert.equal(screens.totalSize(6.31e12), "6,31 TB");
  assert.equal(screens.totalSize(45e6), "45 MB");
});

test("chưa bật đo kết nối thì nói là chưa đo, không báo mất mạng", () => {
  const off = draw(screens.ConnectionDetails, { connection: { enabled: false, target: "1.1.1.1", checks: [], latency_ms: null, jitter_ms: null, problem: null } });
  assert.match(off, /Chưa đo/);
  assert.doesNotMatch(off, /Không phản hồi|Trực tuyến/);
});

test("đo kết nối phân biệt có phản hồi, mất phản hồi và lỗi lệnh", () => {
  const check = (latency_ms: number | null) => ({ age_seconds: 0, latency_ms });
  const drawn = (latency: number | null, problem: string | null = null) =>
    draw(screens.ConnectionDetails, { connection: { enabled: true, target: "1.1.1.1", checks: [check(40), check(latency)], latency_ms: latency, jitter_ms: null, problem } });
  assert.match(drawn(39.86), /Trực tuyến[\s\S]*39,9 ms/);
  assert.match(drawn(null), /Không phản hồi/);
  assert.equal(drawn(null).match(/data-lost/g)?.length, 1);
  assert.match(drawn(null, "ping failed"), /Internet<\/dt><dd>—[\s\S]*ping failed/);
});

test("số lớn đổi ngay, không có hiệu ứng lật che mất số", () => {
  const data = { ...measured([sample(2, 10, 10), sample(0, 20, 10)]), current: sample(0, 73, null) };
  const markup = draw(screens.ResourceDetails, { metric: "cpu", data });
  assert.match(markup, /class="resource-big" data-level="high">.*?73</);
  assert.doesNotMatch(markup, /fl-roll/);
});

test("macOS che địa chỉ đang dùng thì hiện địa chỉ gốc với nhãn riêng, không gọi là địa chỉ đang dùng", () => {
  const link = { interface: "en0", port: "Wi-Fi", is_active: true, hardware_address: null, is_hardware_address_hidden: true, factory_address: "02:00:00:00:00:07", addresses: [], received: 1, sent: 1 };
  const hidden = draw(screens.LinkDetails, { link });
  assert.match(hidden, /title="macOS không cho FLOW đọc địa chỉ Wi-Fi đang dùng"><dt>MAC gốc của máy<\/dt><dd>02:00:00:00:00:07/);
  assert.doesNotMatch(hidden, /Địa chỉ MAC/);
  const known = draw(screens.LinkDetails, { link: { ...link, hardware_address: "02:00:00:00:00:01", is_hardware_address_hidden: false } });
  assert.match(known, /Địa chỉ MAC<\/dt><dd>02:00:00:00:00:01/);
  assert.doesNotMatch(known, /MAC gốc/);
});

test("địa chỉ IPv6 ghi đúng là IPv6, không ghi là IP nội bộ", () => {
  const link = { interface: "en0", port: "Wi-Fi", is_active: true, hardware_address: null, addresses: ["192.0.2.7", "2001:db8::1"], received: 1, sent: 1 };
  const markup = draw(screens.LinkDetails, { link });
  assert.match(markup, /IP nội bộ<\/dt><dd>192\.0\.2\.7/);
  assert.match(markup, /IPv6<\/dt><dd>2001:db8::1/);
});

test("tải lên và tải xuống mỗi bên một thang, thang của bên nào ghi ở bên đó", () => {
  const samples = [4, 2, 0].map((age) => ({ ...sample(age, 10, null), network: { sent: age === 2 ? 284_000 : 142_000, received: age === 2 ? 3_200_000 : 0 } }));
  for (const isLive of [false, true]) {
    const markup = draw(screens.ResourceDetails, { metric: "network", data: measured(samples), isLive });
    assert.match(markup, />284 KB\/s<\/span><span data-limit="low">3,2 MB\/s</);
    assert.doesNotMatch(markup, /±/);
  }
  const top = (sent: number, received: number) => {
    const rates = samples.map((point) => ({ ...point, network: { sent: point.network.sent, received: point.network.received * received / 1000 + sent } }));
    return /<path d="([^"]+)" data-tone="strong"/.exec(draw(screens.ResourceDetails, { metric: "network", data: measured(rates) }))![1];
  };
  assert.equal(top(0, 1), top(0, 1000));
});

test("bảng trên thanh menu gọi ổ đĩa là SSD như mục đã bấm", () => {
  assert.equal(screens.panelTitle("disk"), "SSD");
  assert.equal(screens.panelTitle("network"), "Mạng");
});
