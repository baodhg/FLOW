# Nhật ký thay đổi

Theo định dạng [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) và đánh số theo [SemVer](https://semver.org/spec/v2.0.0.html). Trước 1.0.0, bản MINOR có thể chứa thay đổi phá vỡ và sẽ được ghi rõ ở đây.

## [1.7.1](https://github.com/baodhg/FLOW/compare/v1.7.0...v1.7.1) (2026-12-12)


### Bug Fixes

* drop code comments that the contribution rules forbid ([#89](https://github.com/baodhg/FLOW/issues/89)) ([4a0df98](https://github.com/baodhg/FLOW/commit/4a0df9886e677c33dcd0e3961a7b4ba69b780b60))

## [1.7.0](https://github.com/baodhg/FLOW/compare/v1.6.0...v1.7.0) (2026-12-12)


### Features

* **stat:** bound what one sender can add and let users delete their data ([#85](https://github.com/baodhg/FLOW/issues/85)) ([7578f85](https://github.com/baodhg/FLOW/commit/7578f8542efbd912358605b373643f71db623f1b))

## [1.6.0](https://github.com/baodhg/FLOW/compare/v1.5.1...v1.6.0) (2026-12-11)


### Features

* **stat:** count skill use from any agent ([#83](https://github.com/baodhg/FLOW/issues/83)) ([73f6f71](https://github.com/baodhg/FLOW/commit/73f6f71ea293da9acac30f71c8996c8ec5ff688f))

## [1.5.1](https://github.com/baodhg/FLOW/compare/v1.5.0...v1.5.1) (2026-12-11)


### Bug Fixes

* **stat:** ask after a successful command and keep sending reliable ([#81](https://github.com/baodhg/FLOW/issues/81)) ([748ecfe](https://github.com/baodhg/FLOW/commit/748ecfee825b14da5a230e659302a44753eb2007))

## [1.5.0](https://github.com/baodhg/FLOW/compare/v1.4.0...v1.5.0) (2026-12-11)


### Features

* **stat:** send anonymous counts to the live stat server ([#79](https://github.com/baodhg/FLOW/issues/79)) ([5f7c6d3](https://github.com/baodhg/FLOW/commit/5f7c6d328ec5afcef7584aa2be04fcd26d5560fa))

## [1.4.0](https://github.com/baodhg/FLOW/compare/v1.3.0...v1.4.0) (2026-12-11)


### Features

* **stat:** count skill use and add opt-in anonymous sharing ([#77](https://github.com/baodhg/FLOW/issues/77)) ([84d8ee0](https://github.com/baodhg/FLOW/commit/84d8ee0d0ed80defa9d602e605bf82f3df1c63cc))

## [1.3.0](https://github.com/baodhg/FLOW/compare/v1.2.0...v1.3.0) (2026-12-11)


### Features

* **review:** add flow review pack to hand a reviewer only what it needs ([#71](https://github.com/baodhg/FLOW/issues/71)) ([4b380c1](https://github.com/baodhg/FLOW/commit/4b380c1b6f3042902fc144847583ac3d6a4fc2d2))
* **schema:** keep definitions shared by code and skill text in one module ([#69](https://github.com/baodhg/FLOW/issues/69)) ([aeef03b](https://github.com/baodhg/FLOW/commit/aeef03ba5a0ab3d5eea182ae55f15ea49b2af764))
* **selftest:** check that every skill output block names a reader who takes it ([#70](https://github.com/baodhg/FLOW/issues/70)) ([582b9ce](https://github.com/baodhg/FLOW/commit/582b9cee04040396d6edd22ef8e356dcd993d645))

## [1.2.0](https://github.com/baodhg/FLOW/compare/v1.1.0...v1.2.0) (2026-12-10)


### Features

* **ledger:** add flow ledger repeats to turn recurring friction into a fix ([#68](https://github.com/baodhg/FLOW/issues/68)) ([3e6aac2](https://github.com/baodhg/FLOW/commit/3e6aac2a4f15cd53dcf411b9d4986aa248cca98c))
* **memory:** refuse near-duplicate memories and flag stale ones in doctor ([#67](https://github.com/baodhg/FLOW/issues/67)) ([a338d62](https://github.com/baodhg/FLOW/commit/a338d62c03a1fb42e480810a28d30152c4b79d6b))
* **post:** add flow post --check to run the mechanical close-out in one call ([#66](https://github.com/baodhg/FLOW/issues/66)) ([2c1593d](https://github.com/baodhg/FLOW/commit/2c1593d05d9bc549eda7ae96e61dc65166d7d636))


### Bug Fixes

* **post:** treat missing module context as advice and spell out how an L plan is approved ([#74](https://github.com/baodhg/FLOW/issues/74)) ([c1b7712](https://github.com/baodhg/FLOW/commit/c1b771267a74c6e1726f4c1241940c3a22f24a4d))

## [1.1.0](https://github.com/baodhg/FLOW/compare/v1.0.4...v1.1.0) (2026-12-10)


### Features

* **brief:** gather what to read before changing some files in one capped answer ([#57](https://github.com/baodhg/FLOW/issues/57)) ([42306d1](https://github.com/baodhg/FLOW/commit/42306d119bdf00253093db297bafa7a3f843388a))
* **hook:** tell a resumed session only what changed and rank plans by progress ([#63](https://github.com/baodhg/FLOW/issues/63)) ([e73f0cd](https://github.com/baodhg/FLOW/commit/e73f0cd1f95a0d5552719309b7a0ef94d065da27))
* **memory:** rank memory search and cap it at the best eight matches ([#55](https://github.com/baodhg/FLOW/issues/55)) ([bdbfef7](https://github.com/baodhg/FLOW/commit/bdbfef7519ef371bf0be717ca8f112f4547e11b6))
* **selftest:** flag skills that name flow commands the CLI does not have ([#61](https://github.com/baodhg/FLOW/issues/61)) ([a895551](https://github.com/baodhg/FLOW/commit/a895551f3b5e10063f4898df24870e256575056f))
* **size:** add flow size to weigh a change as S, M or L with reasons ([#64](https://github.com/baodhg/FLOW/issues/64)) ([854480d](https://github.com/baodhg/FLOW/commit/854480d5ff83da9e6c85ec6c308c1294eb4088ad))
* **skills:** load context through flow brief and keep skill text lean ([#62](https://github.com/baodhg/FLOW/issues/62)) ([1f968e5](https://github.com/baodhg/FLOW/commit/1f968e5fca2c32000a456cca33c2b3d05ca9f0ce))


### Bug Fixes

* **check:** treat what a command-line program prints as its interface, not a log ([#59](https://github.com/baodhg/FLOW/issues/59)) ([37e6f28](https://github.com/baodhg/FLOW/commit/37e6f286908d50d5ae79e838ef40854e9312be7d))
* **secrets:** stop reading token counts and decimal fractions as secrets or card numbers ([#60](https://github.com/baodhg/FLOW/issues/60)) ([98385a6](https://github.com/baodhg/FLOW/commit/98385a601d342b425ec8daa75ada03f6b9bf22fe))

## [1.0.4](https://github.com/baodhg/FLOW/compare/v1.0.3...v1.0.4) (2026-12-10)


### Bug Fixes

* **hook:** state branch limits as enforced and leave parked plans out of the session note ([#52](https://github.com/baodhg/FLOW/issues/52)) ([6eb334c](https://github.com/baodhg/FLOW/commit/6eb334c54ba8ad993b83fe25eb8ba21a244dd9be))

## [1.0.3](https://github.com/baodhg/FLOW/compare/v1.0.2...v1.0.3) (2026-12-10)


### Bug Fixes

* keep the duplicate check from crashing on constructor and other built-in names ([#32](https://github.com/baodhg/FLOW/issues/32)) ([89903e7](https://github.com/baodhg/FLOW/commit/89903e790ecf176226bfa2e2e6f4d75b460747bf))
* **onboard:** keep the PROJECT.md instruction-files line in step with refresh ([#50](https://github.com/baodhg/FLOW/issues/50)) ([ec63eea](https://github.com/baodhg/FLOW/commit/ec63eeaccf7223292efa8524379300f1df057240))

## [1.0.2](https://github.com/baodhg/FLOW/compare/v1.0.1...v1.0.2) (2026-12-10)


### Bug Fixes

* **doctor:** ask for a refresh only when the minor or major version changes ([#48](https://github.com/baodhg/FLOW/issues/48)) ([7e3c88b](https://github.com/baodhg/FLOW/commit/7e3c88b65a793c2c32ccd4f6555ba49836df227d))

## [1.0.1](https://github.com/baodhg/FLOW/compare/v1.0.0...v1.0.1) (2026-12-10)


### Bug Fixes

* **install:** drop the "hooks not installed" hint when user-level hooks exist ([#46](https://github.com/baodhg/FLOW/issues/46)) ([9e5a7e6](https://github.com/baodhg/FLOW/commit/9e5a7e603d74398affbbeac139e8f51d49c0a686))

## [1.0.0](https://github.com/baodhg/FLOW/compare/v0.9.1...v1.0.0) (2026-12-10)


### ⚠ BREAKING CHANGES

* branches.protected now blocks only direct pushes and deletion. Opening a pull request against a branch is blocked only for branches.ownerOnly. Profiles are now version 2; a version 1 profile keeps its behaviour until flow onboard refresh copies its protected branches into ownerOnly.

### Features

* adopt old copied skills with flow install --adopt so installed skills always match the package ([#37](https://github.com/baodhg/FLOW/issues/37)) ([af4c5bf](https://github.com/baodhg/FLOW/commit/af4c5bfaa5908f83f6e62c6d0feb76cbcc8854ea))
* keep FLOW skills, hooks and instructions in one place and find the hook entry from any install ([#39](https://github.com/baodhg/FLOW/issues/39)) ([816f437](https://github.com/baodhg/FLOW/commit/816f4377843210a6d3a3a39a2b76f2abb2bb3ad0))
* let protected branches take pull requests and keep owner-only branches for the owner ([#45](https://github.com/baodhg/FLOW/issues/45)) ([6a3a1a5](https://github.com/baodhg/FLOW/commit/6a3a1a57e3879f915387ab301366e89373719cbb))
* record which FLOW version wrote each repo and let doctor report duplicate, stale or empty setup ([#40](https://github.com/baodhg/FLOW/issues/40)) ([2034cce](https://github.com/baodhg/FLOW/commit/2034cceb5d99afee5449d6238cecc3d1d7b60eda))


### Bug Fixes

* close worktrees after merge, fix the mechanism before producing more, and never fake acceptance events ([#33](https://github.com/baodhg/FLOW/issues/33)) ([345fc0c](https://github.com/baodhg/FLOW/commit/345fc0c351799908d0bbb4bfd742c84649990d18))
* make the instruction block, skills and init notes agree on precedence, approval and where a rule lives ([#41](https://github.com/baodhg/FLOW/issues/41)) ([b71eab6](https://github.com/baodhg/FLOW/commit/b71eab61d86cef8467704f7b3d96fe3aacf82703))
* stop treating skills FLOW installed as the project's own instructions ([#35](https://github.com/baodhg/FLOW/issues/35)) ([174109b](https://github.com/baodhg/FLOW/commit/174109b835c161768ee2a12caf420df77d43d1a7))


### Miscellaneous Chores

* release 1.0.0 and bump the major version for breaking changes from now on ([#44](https://github.com/baodhg/FLOW/issues/44)) ([da28029](https://github.com/baodhg/FLOW/commit/da28029de5fdbfc6ef445b5fc9ee06887a269dcc))

## [0.9.1](https://github.com/baodhg/FLOW/compare/v0.9.0...v0.9.1) (2026-12-09)


### Bug Fixes

* anchor the test budget example to the command that runs the suite ([#30](https://github.com/baodhg/FLOW/issues/30)) ([e071c3a](https://github.com/baodhg/FLOW/commit/e071c3a55c9a20ed01f4e39bb9f6b47ee87360bb))

## [0.9.0](https://github.com/baodhg/FLOW/compare/v0.8.0...v0.9.0) (2026-12-08)


### Features

* hold local test runs to a per-project budget enforced by the pretool hook ([#28](https://github.com/baodhg/FLOW/issues/28)) ([6f9e4e7](https://github.com/baodhg/FLOW/commit/6f9e4e7b60351d905f577eb3d87d30e5b947e1c8))

## [0.8.0](https://github.com/baodhg/FLOW/compare/v0.7.0...v0.8.0) (2026-12-04)


### Features

* add a channel cushion helper and turn closed shells outward ([#26](https://github.com/baodhg/FLOW/issues/26)) ([dfede2e](https://github.com/baodhg/FLOW/commit/dfede2e68aef4634219f8a80361f7c3744480d0f))

## [0.7.0](https://github.com/baodhg/FLOW/compare/v0.6.0...v0.7.0) (2026-12-04)


### Features

* add a Blender craft skill that builds, audits, views and reviews 3D models ([#24](https://github.com/baodhg/FLOW/issues/24)) ([3b3c53c](https://github.com/baodhg/FLOW/commit/3b3c53cad79c9cd3896404397330b213f410e8f4))

## [0.6.0](https://github.com/baodhg/FLOW/compare/v0.5.0...v0.6.0) (2026-12-03)


### Features

* browse sessions by platform and resume with full access ([#22](https://github.com/baodhg/FLOW/issues/22)) ([6bdeef2](https://github.com/baodhg/FLOW/commit/6bdeef2ea3e22866a4a77b5af08bb82e7f523f5a))

## [0.5.0](https://github.com/baodhg/FLOW/compare/v0.4.2...v0.5.0) (2026-12-03)


### Features

* find and hand off coding sessions across agents ([#20](https://github.com/baodhg/FLOW/issues/20)) ([79ea9f6](https://github.com/baodhg/FLOW/commit/79ea9f6b70b3c29f82e9deea6baa8e8eb432aed0))

## [0.4.2](https://github.com/baodhg/FLOW/compare/v0.4.1...v0.4.2) (2026-11-28)


### Bug Fixes

* apply protected branches of the repository a command targets ([abfef3e](https://github.com/baodhg/FLOW/commit/abfef3e895decc5649b884f9cf82ffea1b0c6e1a))

## [0.4.1](https://github.com/baodhg/FLOW/compare/v0.4.0...v0.4.1) (2026-11-28)


### Bug Fixes

* stop flagging accent-free Vietnamese syllables in PR descriptions ([e908459](https://github.com/baodhg/FLOW/commit/e9084592a3428a4329b7aa4a2b5eed16a851376e))

## [0.4.0](https://github.com/baodhg/FLOW/compare/v0.3.3...v0.4.0) (2026-11-09)


### Features

* add work reports built from what was actually done ([327898b](https://github.com/baodhg/FLOW/commit/327898be0ec1fcb15baf95ffa9871f1495a1ea4e))

## [0.3.3](https://github.com/baodhg/FLOW/compare/v0.3.2...v0.3.3) (2026-11-06)


### Bug Fixes

* show the English readme on the npm page ([b629821](https://github.com/baodhg/FLOW/commit/b629821c56e3a83630a8dc27b3f04a6197415651))

## [0.3.2](https://github.com/baodhg/FLOW/compare/v0.3.1...v0.3.2) (2026-11-06)


### Bug Fixes

* stop the secret scanner from skipping random tokens ([609ff48](https://github.com/baodhg/FLOW/commit/609ff4816051c1caac947f532d2165dac1cbc748))

## [0.3.1](https://github.com/baodhg/FLOW/compare/v0.3.0...v0.3.1) (2026-11-06)


### Bug Fixes

* treat names and options as plain text when building patterns ([6934cfb](https://github.com/baodhg/FLOW/commit/6934cfba39f6254990cdd1b7d6fafc7950d62082))

## [0.3.0](https://github.com/baodhg/FLOW/compare/v0.2.0...v0.3.0) (2026-11-06)


### Features

* add a guided setup with a branded welcome ([8101ffa](https://github.com/baodhg/FLOW/commit/8101ffafaf65ddf7000d6ec66d3b48c4cd3ab7db))

## [0.2.0] - 2026-11-06

### Thay đổi

- Đổi tên gói npm từ `flowharness` thành `flow-harness`.
- `README.md` chuyển sang tiếng Anh, bản tiếng Việt ở `README.vi.md`.

## [0.1.1] - 2026-11-06

### Sửa

- README trên npm hướng dẫn cài bằng `npm install -g flowharness`, thêm phần bắt đầu dùng, nâng cấp và gỡ.

## [0.1.0] - 2026-11-06

Bản phát hành đầu tiên.

### Thêm

- 14 skill cho quy trình explore, plan, execute, post, kèm khuôn mẫu plan và runbook, gate tuỳ chọn.
- Công cụ `flow`: quản lý ngữ cảnh cục bộ `.flow/`, plan và task, luật, kiểm tra trước commit, phát hiện mã trùng, worktree.
- Rà soát bí mật và thông tin cá nhân, không in giá trị ra màn hình.
- Tự đo quy ước của repo khi vào dự án và ghi nguồn gốc của từng cấu hình.
- `flow install` và `flow uninstall` cho Claude Code, Codex, Gemini CLI.
- `flow provenance`: đo đoạn trùng nguyên văn giữa bộ skill và một thư mục dự án.

### Đã biết

- Lệnh `flow` trùng tên với trình kiểm kiểu Flow (`flow-bin`). Xem mục "Trùng tên lệnh" trong README.
