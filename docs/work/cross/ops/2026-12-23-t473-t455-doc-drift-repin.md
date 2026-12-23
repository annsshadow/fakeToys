# t473 修复 t455：4 条 oa4rust 文档行号/状态漂移重钉

## 元数据

| 字段 | 值 |
|---|---|
| 任务 | t473（timeline tree-3cdad65818f4113b，承接 t455 只读巡检报告的 4 条高价值文档事实漂移） |
| attempt | 25b9d562-2bb3-44dd-b442-b1a77178e297 |
| 执行主体 | sec-doc-audit-magpie（DeepSeek Harness AgentTeams 成员） |
| 日期 | 2026-12-23（Asia/Shanghai） |
| 基线 HEAD | `711ab1744fa4023ee8a01250e9c5f087e1abfe83`（落笔时；团队并行推进，分支持续前移） |
| 判定 | 完成：4 条文档事实漂移全部按现行代码重钉/补记；只改 docs，未改源码、未跑 Docker、未起服务 |

## 依据与范围

- 来源：t455 只读巡检（HEAD `711ab1744`）报出的 4 条 oa4rust 文档漂移；t455 本人未改文件，仅提出最少修法。
- 写域（仅 4 份既有文档 + 本台账）：
  - `oa4rust/docs/ops/2026-12-23-t441-pp-read-gates.md`
  - `oa4rust/docs/ops/2026-12-23-oa4rust-t418-fileinfo-download-gate.md`
  - `oa4rust/docs/ops/2026-12-23-oa4rust-idor-register.md`
  - `docs/work/oa4rust/notes/2026-12-19-034-desktop-visual-consistency-precheck.md`
  - `docs/work/cross/ops/2026-12-23-t473-t455-doc-drift-repin.md`（本台账）
- 未触碰其他成员在途代码文件与工作树未提交改动；不提交任何真域名/IP/端口映射/个人路径/凭据。

## 逐条改动与证据

| # | 文件:行 | 前 | 后 | 代码/提交依据 |
|---|---|---|---|---|
| 1 | `oa4rust/docs/ops/2026-12-23-t441-pp-read-gates.md:49` | `相邻 data_work_id_path（lib.rs:2809）仍是按 id 读口无门` | `相邻 data_work_id_path（lib.rs:2849）仍是按 id 读口无门` | `oa4rust/backend/crates/processplatform_service_processing/src/lib.rs:2803` 是已修的 `pub async fn data_work_id(`，`:2849` 才是 `pub async fn data_work_id_path(`；`:2849` 起无 `u4_session`/读门调用，结论仍成立 |
| 2 | `oa4rust/docs/ops/2026-12-23-oa4rust-t418-fileinfo-download-gate.md:67` | `` `fileinfo_id`（:4720）：t254 原行号已漂移 `` | `` `fileinfo_id`（:4762）：t254 原行号已漂移 `` | `oa4rust/backend/crates/cms_assemble_control/src/lib.rs:4762` 为 `pub async fn fileinfo_id(`；HEAD `:4720` 已落入 `fileinfo_upload_with_url` 区间，原注释所指行号已漂移 |
| 3 | `oa4rust/docs/ops/2026-12-23-oa4rust-idor-register.md:60`（IDOR-P2-11） | 位置 `4167`（batch `:4102`、stream `:4195`、transfer `:4224`、`:4812`）；描述列 `无 Session；返回文件名/size/upload_person` | 位置 `4209`（batch `:4137`、stream `:4244`、transfer `:4280`、binary `:4802`）；描述列改为 `已修 t418（f943d22eb）：五个下载族 handler 接 require_session + cms_gate_document_read/cms_gate_fileinfo_read（NotFound→404 / Forbidden→403）` | `cms_assemble_control/src/lib.rs` 实测：`4137` `fileinfo_batch_download_doc_docId_site_site`（`:4142` `require_session`、`:4143` `cms_gate_document_read`）、`4209` `fileinfo_download_document_id`（`:4214`/`:4215`）、`4244` `fileinfo_download_document_id_stream`（`:4249`/`:4250`）、`4280` `fileinfo_download_transfer_flag_flag`（`:4285` `require_session`、`:4286` `cms_gate_fileinfo_read`）、`4802` `fileinfo_id_binary_base64_size`（`:4807`/`:4808`）；门返回 `U2Gate::NotFound→AppError::NotFound`、`Forbidden→AppError::Forbidden`。t418 代码提交 `f943d22eb`、台账提交 `744258f5d`。状态列「已修 t418」保持不变，描述列不再与之矛盾 |
| 4 | `docs/work/oa4rust/notes/2026-12-19-034-desktop-visual-consistency-precheck.md:3` | 文首仅有 `# …（t451）` 与 `- 日期：2026-12-19` | 在标题下新增一行「历史前提核实（2026-12-23 补记）：§2 所指两页手写 `mc-error-banner`/`mc-state` 已由 t454 统一迁至共享 `AsyncState`，三文件行数也已变化；本文仅保留当时前提核实记录，现行状态以 HEAD 为准。」 | t454 提交 `240c9bb17`：`oa4rust/frontend/apps/desktop/src/views/WorkbenchToday.vue:14-15` 注释「t454：统一用共享 AsyncState（错误 + 重试），不再本页手写 banner。」+ `<AsyncState …>`；`MessageCenterView.vue:9-11,24-34` 同迁共享 `AsyncState`；三文件现行数 144 / 104 / 328（本文 §1 记为 147 / 100 / 318）。§1–§4 原文作为历史记录完整保留 |

## 验证

- `git diff --check -- <本任务 4 个改动文件>` ⇒ EXIT 0（见任务记录 commandsRun）。
- 4 处新钉行号在基线 HEAD `711ab1744` 逐一 `sed`/`grep` 复核命中，与「逐条改动与证据」表一致。
- 秘密自检：本台账与 4 份文档改动均不含真实域名/IP/端口映射/个人路径/凭据；仅含仓库相对路径、函数名与提交短哈希。
- 未跑 Docker；未启动浏览器、dev server 或测试套件（纯文档行号/状态修正）。

## 遗留风险

- 并行成员仍在推进 oa4rust 源码，后续提交可能再次使行号漂移；涉及行号的台账引用需在对应提交后重钉。t455 另报的 t441 表面链接因 mingw ld `export ordinal too large: 78491` 未链接属环境性验证缺口，已在 t441 台账据实披露，不在本任务范围。
