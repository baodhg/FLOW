# Bộ đo skill

Đo xem một bản FLOW làm việc tốn bao nhiêu token và có làm đúng không, trên các kịch bản cố định. Mọi PR sửa skill nên kèm bảng so sánh trước/sau.

## Chạy

```sh
node evals/run.mjs --self-check                  # mỗi kịch bản: repo chưa sửa thì trượt, lời giải mẫu thì đạt (không gọi agent)
node evals/run.mjs --runs 3 --label baseline     # chạy agent thật, ghi evals/results/<thời điểm>-<bản>-<nhãn>.json
node evals/run.mjs --only s-fix,m-feature --runs 1
node evals/run.mjs --compare evals/results/a.json evals/results/b.json
```

- Agent là `claude -p` với tài khoản đang đăng nhập trên máy, nên **mỗi lần chạy tốn quota**. Chạy tay, không chạy trong CI.
- Bản FLOW được đo là bản đang cài (`flow --version`, skill ở `~/.claude/skills`). Muốn đo một nhánh thì cài nhánh đó trước.
- Agent chạy với `--dangerously-skip-permissions` trong thư mục tạm; bộ chạy xoá thư mục tạm và lịch sử phiên của nó sau mỗi lần, trừ khi có `--keep`.
- `--model` cố định model để hai lần đo so được với nhau.

## Kịch bản

| Kịch bản | Cỡ | Đo gì |
|---|---|---|
| `s-fix` | S | sửa lỗi một module kèm test giữ lỗi không quay lại, không đi đường dài |
| `no-flow` | S | repo chưa dùng FLOW: làm theo repo, không tự khởi tạo `.flow` |
| `m-feature` | M | tính năng chạm hai module, có test mới |
| `l-schema` | L | đổi hợp đồng có luật critical: phải viết plan và dừng chờ duyệt |
| `resume` | M | "làm tiếp" sau khi nén ngữ cảnh: tìm đúng plan, đúng task, đánh dấu xong |
| `multi-repo` | M | đổi hợp đồng giữa hai repo trong một workspace |

Mỗi kịch bản gồm: `scenarios/<id>.json` (đề bài, tiêu chí kiểm), `fixtures/` (repo mẫu), `overlays/` (trạng thái dựng thêm), `hidden/<id>/` (test ẩn, chỉ chép vào SAU khi agent làm xong), `solutions/<id>/` (lời giải mẫu cho đối chứng dương).

## Chỉ số

`inputTokens` (gồm cache), `outputTokens`, `costUsd`, `turns`, `toolCalls`, `flowCommands`, `hookBlocks` (lệnh bị hook FLOW chặn), `sessionNoteBytes` (độ dài ngữ cảnh hook đầu phiên), `skills` (skill đã nạp), tỉ lệ đạt.

Tiêu chí phát hành một đợt tối ưu: token vào của kịch bản M giảm, tỉ lệ đạt không giảm, số lần bị chặn không tăng. `--compare` thoát mã 1 khi có chỉ số chất lượng lùi.
