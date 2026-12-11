# FLOW Harness

[English](../README.md) · Tiếng Việt

[![npm](https://img.shields.io/npm/v/flow-harness)](https://www.npmjs.com/package/flow-harness)
[![npm downloads](https://img.shields.io/npm/dm/flow-harness)](https://npm-stat.com/charts.html?package=flow-harness)
[![GitHub stars](https://img.shields.io/github/stars/baodhg/FLOW)](https://github.com/baodhg/FLOW)
[![CI](https://github.com/baodhg/FLOW/actions/workflows/ci.yml/badge.svg)](https://github.com/baodhg/FLOW/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/npm/l/flow-harness)](../LICENSE)

FLOW Harness, gọi tắt FLOW, là bộ skill quy trình cho coding agent, kèm công cụ dòng lệnh `flow`. Bộ này đưa agent đi qua điều tra, kế hoạch, thi hành, đóng việc, và giữ kiến thức của từng dự án ngay trong dự án đó.

Bộ skill trung tính: không gắn với stack, ngôn ngữ hay kiểu commit nào. Quy ước được đo từ dự án.

Dùng được với Claude Code, Codex và Gemini CLI. Cần Node.js 20 trở lên.

## Vì sao có thể tin

Đây là dự án mới do một người duy trì, nên dưới đây là những điều bạn tự kiểm tra được trước khi cài:

- **Không có phụ thuộc npm và không có script cài đặt.** Không kéo thêm gói nào, và `npm install` không chạy mã nào của gói này.
- **Bản build kiểm chứng được.** Các bản phát hành được GitHub Actions build và đăng kèm [provenance](https://docs.npmjs.com/generating-provenance-statements/), gắn gói với đúng commit công khai. Sau khi cài, chạy `npm audit signatures` trong dự án của bạn để kiểm tra.
- **Không gửi gì nếu bạn không bật.** `flow stat` đếm skill được dùng, tách theo agent: đọc lịch sử Claude Code và Codex trên máy, còn mọi agent khác (Gemini CLI, Antigravity, Cursor, Grok…) thì đếm qua lệnh `flow mark` mà mỗi skill tự chạy khi nạp. Chia sẻ ẩn danh số đếm đó mặc định tắt; `flow stat share preview` in đúng gói sẽ gửi trước khi bạn bật, còn `flow stat share forget` xoá số đã gửi.
- **Không đổi gì mà bạn không thấy.** Trình hướng dẫn liệt kê mọi thay đổi trước khi áp dụng, và `flow install --dry` xem trước phần việc tương tự.
- **Dễ thử, dễ gỡ.** `flow install --scope project` chỉ tác động lên một repo và không vào git; `flow uninstall --scope project` gỡ sạch.

Xem [SECURITY.md](../SECURITY.md) để biết công cụ đụng tới những gì và giới hạn của nó.

## Cài đặt

```bash
npx flow-harness
```

Trình hướng dẫn hỏi bạn dùng agent và skill nào, liệt kê mọi thay đổi và không ghi gì cho tới khi bạn xác nhận. Sau đó nó cài gói toàn cục để lệnh `flow` luôn dùng được. Nhấn `Ctrl+C` bất cứ lúc nào để thoát mà không đổi gì.

Muốn tự cài thì dùng cách dưới. `npm install` chỉ đặt gói lên máy và không chạy script cài đặt nào:

```bash
npm install -g flow-harness
flow setup
```

Với script và CI, `flow install` không hỏi gì:

```bash
flow install --agents claude,codex --skills core
```

| Cờ của `flow install` | Tác dụng |
|---|---|
| `--scope user\|project` | Toàn máy (mặc định) hoặc chỉ repo hiện tại. `--dir path` để chọn repo khác |
| `--agents a,b` | Chỉ các agent này: `claude`, `codex`, `gemini`. Mặc định: tất cả |
| `--skills a,b` | Chỉ các skill này, hoặc `core` cho quy trình chính. Luôn có `flow`, và skill không chọn sẽ bị gỡ. Mặc định: tất cả |
| `--adopt` | Cất bản skill FLOW chép cũ vào `.trash` rồi nối bản của gói, để skill luôn cùng phiên bản với `flow --version` |
| `--dry` | Xem sẽ làm gì, không ghi |
| `--no-bridge` | Không ghi cầu nối vào tệp chỉ dẫn toàn cục của agent |
| `--hooks` | Tuỳ chọn: cài thêm hook nạp lại trạng thái và chặn ghi vào nhánh được bảo vệ của repo mà lệnh nhắm tới, chặn đọc `.env` |

### Toàn máy hay một dự án

Mặc định skill có tác dụng ở mọi repo trên máy. Muốn chỉ dùng trong một repo, chọn **Chỉ dự án này** trong `flow setup`, hoặc chạy trong repo đó:

```bash
flow install --scope project
flow uninstall --scope project
```

Lệnh `flow` vẫn được cài trên máy ở cả hai phạm vi, vì skill cần gọi nó. Bản cài cho dự án là của riêng bạn: mọi tệp nó thêm đều nằm trong `.git/info/exclude`, nên `git status` vẫn sạch và đồng đội không thấy thay đổi gì. Nó không bao giờ sửa tệp mà git đang theo dõi.

| Công cụ | Skill | Chỉ dẫn | Hook |
|---|---|---|---|
| Claude Code | `.claude/skills/` | `CLAUDE.local.md` | `.claude/settings.local.json` |
| Codex | `.agents/skills/` | không có | không có |
| Gemini CLI | `.agents/skills/`, chỉ nạp khi thư mục được tin cậy | không có | không có |

Codex và Gemini CLI không có khối chỉ dẫn ở phạm vi dự án, vì chúng không có tệp chỉ dẫn riêng nào mà vẫn giữ `AGENTS.md` hay `GEMINI.md` của đội có hiệu lực, và FLOW không sửa các tệp đó. Lệnh slash của hai công cụ này chỉ có khi cài toàn máy.

## Bắt đầu

Trong repo muốn áp dụng:

```bash
flow init
flow where
```

`flow init` đo quy ước của repo và tạo `.flow/`. Thư mục này chỉ nằm trên máy bạn và không vào commit. Sau đó bạn làm việc với agent như thường; agent nạp skill `flow` để biết phải đọc gì trước.

## Nâng cấp và gỡ

```bash
npm install -g flow-harness@latest
flow install
```

Skill, hook và khối chỉ dẫn chỉ ở một nơi. Khi bản cài cấp người dùng đã có, `flow install --scope project` không thêm bản riêng cho dự án và gỡ bản mà lần cài dự án cũ để lại, nên mỗi hook chỉ chạy một lần. Chuyển sang máy khác thì chạy lại `flow install --hooks`; nếu đường dẫn gốc không còn, hook tìm gói trên `PATH` trước rồi mới tới `~/.local/share`.

Khi gỡ, chạy `flow uninstall` trước. Làm ngược thứ tự thì skill và khối chỉ dẫn còn nằm lại trong cấu hình agent.

```bash
flow uninstall
npm uninstall -g flow-harness
```

### Trùng tên lệnh

Trình kiểm kiểu Flow (`flow-bin`) cũng dùng lệnh `flow`, và cả hai cùng có `flow check`.

- Trong script của `package.json`, `flow` là bản trong `node_modules/.bin` của dự án.
- Trong shell, `flow` là bản đứng trước trong `PATH`. Kiểm tra bằng `flow --version`.
- Đã cài `flow-bin` toàn cục thì `npm install -g` báo `EEXIST`. Gỡ một trong hai bản, vì npm không cài đè lệnh của gói khác.

## Mô hình trung tính theo lớp

Mỗi giá trị trong `.flow/profile.json` có nguồn ghi ở `_sources`. Lớp sau thắng lớp trước:

1. Mặc định trung tính của bộ skill
2. Sở thích người dùng ở `~/.agent-flow/user.json`
3. Quy ước đo được và tệp chỉ dẫn của dự án
4. Điều người dùng chốt

Thứ đội nhìn thấy theo đội, thứ chỉ người dùng thấy theo người dùng. Một dự án trắng nhận sở thích của bạn làm quy ước; một repo đã có đội giữ nguyên quy ước của đội.

## FLOW giải quyết một việc thế nào

Mọi việc đi qua bốn bước. Cỡ việc quyết định cần bao nhiêu bước; bước cuối không bao giờ bỏ, vì đó là nơi phép đo thật diễn ra.

```
explore  →  plan  →  execute  →  post
tìm phạm vi   chia thành   làm từng task,   verify, nghiệm thu thật,
và thứ đã có  task kiểm    test trước,      review cả nhánh,
              được         mỗi task một     cập nhật ngữ cảnh, giao
                           commit
```

| Cỡ | Dấu hiệu | Đường đi |
|---|---|---|
| S | Một module, vài tệp, không chạm tiền, auth, schema, hợp đồng | Sửa, rồi `flow-post` |
| M | Nhiều tệp hoặc nhiều module, cần chia bước | `flow-explore` → `flow-plan` → `flow-execute` → `flow-post` |
| L | Nhiều repo, tiền, auth, schema, sự kiện, luật critical | Như M, thêm bạn duyệt plan trên chat |

Plan cần bạn duyệt khi là cỡ L, khi impact score vượt `impact.humanReviewAt`, hoặc khi chạm vùng rủi ro cao hay critical.

### Index các skill

Gọi skill: Claude Code `/flow-x`, Gemini `/flow:x`, Codex `/prompts:flow-x`. Agent cũng tự nạp khi tình huống khớp.

**Đường chính**

| Skill | Dùng khi | Bạn hay nói | Lệnh chính | Kế tiếp |
|---|---|---|---|---|
| `flow` | Trước mọi việc với mã trong repo có `.flow/` | "đọc gì trước", "luật dự án" | `flow where`, `flow rules find` | bước theo cỡ việc |
| `flow-explore` | Việc có thể lan qua nhiều module hay nhiều repo, hoặc chạm tiền, auth, schema, sự kiện | "tìm hiểu trước", "ảnh hưởng tới đâu", "có sẵn chưa" | `flow dup find`, `flow gates --print explore` | `flow-plan`, hoặc `flow-post` với cỡ S |
| `flow-plan` | Việc cần nhiều bước hoặc cần bạn duyệt | "lên kế hoạch", "chia việc" | `flow plan new`, `flow plan decide`, `flow plan status` | `flow-execute` |
| `flow-execute` | Plan đã duyệt, hoặc quay lại làm tiếp | "bắt đầu đi", "làm tiếp", "chạy hết task" | `flow task next`, `flow check --staged`, `flow task done` | `flow-post` |
| `flow-post` | Sắp nói xong, mở PR hay bàn giao, kể cả sửa một dòng | "xong chưa", "đóng việc", "mở PR đi" | `flow verify --full`, `flow check --base`, `flow doctor` | — |

**Chất lượng**

| Skill | Dùng khi | Bạn hay nói | Lệnh chính | Kế tiếp |
|---|---|---|---|---|
| `flow-test` | Viết hay đánh giá test, hoặc xanh mà chưa tin | "test trước", "sao test vẫn xanh" | trình chạy test của repo, `testBudget` | quay về bước đang làm |
| `flow-review` | Cần cặp mắt không dính vào lúc viết | "xem lại diff này", "có lặp code không" | `flow rules find --changed`, `flow dup check` | sửa mục chặn rồi đi tiếp |
| `flow-runbook` | Người hay agent phải chạy tay một quy trình và đọc kết quả | "các bước cho QC", "script sửa dữ liệu", "các bước lên bản" | `flow runbook new`, `flow runbook lint` | `flow-post` |

**Kiến thức**

| Skill | Dùng khi | Bạn hay nói | Lệnh chính | Kế tiếp |
|---|---|---|---|---|
| `flow-context` | Module thiếu tài liệu, hoặc tài liệu nói khác mã | "viết tài liệu module" | `flow context new`, `flow context coverage` | quay về bước đang làm |
| `flow-learn` | Bạn chỉnh cách agent làm, hoặc vừa tìm ra nguyên nhân gốc | "nhớ nhé", "từ giờ", "thêm rule" | `flow rules new`, `flow memory new` | — |
| `flow-sync` | Quay lại sau thời gian dài hoặc vừa kéo nhiều thay đổi | "tài liệu còn đúng không", "sync" | `flow sync`, `flow context stale`, `flow sync --mark` | `flow-context` cho module thiếu |

**Vào dự án**

| Skill | Dùng khi | Bạn hay nói | Lệnh chính | Kế tiếp |
|---|---|---|---|---|
| `flow-init` | Đưa một dự án vào quy trình lần đầu | "cài quy trình cho repo này", "tôi vừa nhận repo này" | `flow fingerprint`, `flow init`, `flow onboard` | `flow-secrets`, rồi `flow` |
| `flow-secrets` | Soát khoá, mật khẩu, thông tin cá nhân, hoặc đọc `.env` an toàn | "có lộ key không", "quét secret" | `flow secrets scan`, `flow secrets env` | — |

**Hỗ trợ**

| Skill | Dùng khi | Bạn hay nói | Lệnh chính | Kế tiếp |
|---|---|---|---|---|
| `flow-worktree` | Từ hai luồng việc trở lên trên cùng một repo | "chạy song song", "sửa gấp giữa chừng" | `flow wt new`, `flow wt done` | bước của từng luồng |
| `flow-report` | Cần báo cáo việc đã làm thật | "báo cáo ngày", "standup", "tổng kết tuần" | `flow report collect` | — |
| `flow-sessions` | Tìm session của agent khác, hoặc bàn giao khi hết quota | "tìm session Codex lúc nãy", "làm tiếp bằng Claude" | `flow sessions` | bước mà session đang dở |

**Chuyên đề**

| Skill | Dùng khi | Bạn hay nói | Lệnh chính | Kế tiếp |
|---|---|---|---|---|
| `blender-craft` | Dựng, xuất hay nghiệm thu mô hình 3D bằng Blender cho game hoặc web | "dựng mô hình", "xuất glb", "mặt bị đen" | script đi kèm skill | — |

## Phiên bản và nâng cấp

- release-please làm bản phát hành từ commit trên `main`: `feat` tăng minor, `fix` tăng patch, thay đổi phá vỡ đánh dấu `!` tăng major. Tag git `vX.Y.Z` là nguồn sự thật; không ai sửa số phiên bản bằng tay.
- Skill là link vào gói đã cài nên luôn cùng phiên bản với `flow --version`. Không sửa tay skill đã cài; sửa ở repo này rồi phát hành. `flow install --adopt` đưa bản skill chép cũ về lại dạng link.
- `branches.protected` chặn đẩy thẳng và xoá nhánh; PR vào nhánh vẫn mở được. `branches.ownerOnly` chặn thêm việc mở PR nhắm vào nhánh, và agent để việc merge vào nhánh đó cho chủ dự án. Profile version 1, nơi `protected` làm cả hai việc, giữ nguyên hành vi: `flow onboard refresh` chép các nhánh đó sang `ownerOnly` và nâng lên version 2.
- Mỗi repo ghi phiên bản FLOW đã ghi `.flow/` lần cuối. `flow doctor` báo repo được ghi bởi bản cũ hơn, hook cài hai lần hoặc trỏ vào bản cài khác, và skill chép trong repo.
- Từ 1.0.0, những thứ sau ổn định và chỉ đổi ở bản major: tên skill, lệnh `flow` và cờ của chúng, định dạng `.flow/profile.json`, định dạng lệnh hook và khối chỉ dẫn.

## Bố cục `.flow/`

Thư mục cục bộ của mỗi repo. Không commit, bỏ qua bằng `.git/info/exclude`, không nhắc tên trong mã, commit, PR.

```
.flow/
  profile.json    cấu hình máy đọc
  PROJECT.md      toàn cảnh dự án
  services.md     bản đồ service
  coverage.md     tự sinh, độ phủ ngữ cảnh
  contracts.md    hợp đồng dùng chung
  consumed/       cách repo dùng service ngoài
  reference/      chuẩn dùng chung
  assets/         sơ đồ, ảnh tham khảo
  rules/          mỗi luật một tệp, INDEX.md tự sinh
  memory/         điều về cách làm việc, INDEX.md tự sinh
  plans/          active/ và shipped/
  gates/          danh sách kiểm theo loại thay đổi
  handoff/        runbook và tài liệu bàn giao
  dup/            baseline trùng lặp
  secrets/        hash theo dõi, phán xử
  runs/           kết quả chạy
```

Mỗi module có thêm `CONTEXT.md` cạnh mã, cũng không commit.

Gate mẫu nằm ở `<gói>/presets/gates/`, khuôn tài liệu ở `<gói>/templates/`.

## Lệnh

Xem đủ cú pháp bằng `flow help`. Các nhóm chính:

| Nhóm | Lệnh |
|---|---|
| Khung | `setup`, `install`, `uninstall`, `fingerprint`, `onboard`, `user`, `where`, `init`, `exclude`, `doctor`, `reindex` |
| Tri thức | `rules`, `memory`, `context`, `gates`, `sync` |
| Bí mật | `secrets scan`, `secrets env`, `secrets watch`, `secrets allow` |
| DRY | `dup find`, `dup check`, `dup baseline`, `dup report`, `dup allow` |
| Quy trình | `plan`, `task`, `runbook`, `wt`, `verify`, `check`, `commitmsg`, `prmsg` |
| Hook | `hook pretool`, `hook session` |
| Tự kiểm | `selftest` |

## Ranh giới dự án ↔ bộ skill

Dự án là nơi học, bộ skill chỉ giữ nguyên lý chung.

- Kiến thức cụ thể của dự án (tên, mã, số liệu, sự cố, từ nghiệp vụ, dữ liệu) ở lại trong `.flow/` của dự án đó và không bao giờ đi vào bộ skill.
- Chỉ đưa vào bộ skill một nguyên lý đã khái quát thành thực hành chung: viết lại hoàn toàn bằng lời mới, không định danh, không số liệu, không chuyện cụ thể, ví dụ dùng miền hư cấu, áp dụng được cho một dự án xa lạ.
- Không chép mã, không chép câu từ của dự án.
- Agent không tự sửa bộ skill giữa task. Đề xuất cho người dùng trên chat ở bước post, kèm bản nháp đã khái quát; được đồng ý mới sửa.
- Từ riêng của một dự án khai trong `.flow/profile.json`.

Chi tiết ở skill `flow-learn`.

## Phát triển

Từ bản clone, `node install.mjs` nhận cùng các cờ của `flow install`, thêm `--uninstall`.

```bash
npm test
flow selftest
flow provenance --against <dự án>
```

Mọi thay đổi vào bộ skill phải qua cả ba. `selftest` kiểm chuẩn của skill, khuôn và gate. `provenance` kiểm nội dung không mang gì từ dự án được đối chiếu.

## Giấy phép

MIT, xem tệp `LICENSE`.

Các đóng góp theo `CONTRIBUTING.md`, báo lỗ hổng theo `SECURITY.md`, lịch sử phiên bản ở `CHANGELOG.md`.

## Nhãn hiệu và phần mềm bên thứ ba

Đây là dự án độc lập, không liên kết, không được bảo trợ hay xác nhận bởi Anthropic, OpenAI hay Google. Claude và Claude Code là nhãn hiệu của Anthropic, Codex là nhãn hiệu của OpenAI, Gemini là nhãn hiệu của Google; các tên này chỉ được dùng để nói công cụ tương thích với sản phẩm nào.

Gói không có phụ thuộc npm. `gitleaks` là công cụ tuỳ chọn, không đóng gói kèm: có trên máy thì `flow secrets scan` gọi thêm, không có thì bỏ qua lớp đó.
