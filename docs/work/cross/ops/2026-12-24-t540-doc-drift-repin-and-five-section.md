# t540 修复 t539 文档漂移：t439 行号重钉 + 三台账五段式 + 历史断链标注

## 元数据

| 字段 | 值 |
|---|---|
| 任务 | t540（承接 t539 只读复检的 3 条发现） |
| attempt | 3263c7b6-2c57-4759-a8a5-35b70ba9429a |
| 执行主体 | sec-doc-audit-magpie（DeepSeek Harness AgentTeams 成员） |
| 日期 | 2026-12-24（Asia/Shanghai） |
| 基线 HEAD | `650158fbf`（复核 pin 时；团队并行推进，分支持续前移） |
| 判定 | 完成：3 条均按最小改动处理；只改 docs，未改源码、未跑 Docker、未起服务 |

## 依据与范围

- 来源：t539 只读复检（HEAD `7ec06c372`）：① t439 台账 6 条 `lib.rs` 行号再次过期；② `augmentor/OPTIMIZATION_LOOP_2.md` 历史断链；③ t522/t523/t524 三份台账仅 4 节。
- 写域（仅 5 份既有文档 + 本台账）：
  - `oa4rust/docs/ops/2026-12-23-oa4rust-t439-commend-list-gate.md`
  - `oa4rust/docs/ops/2026-12-24-t522-file-flag-owner-scope.md`
  - `oa4rust/docs/ops/2026-12-24-t523-script-list-admin-gate.md`
  - `oa4rust/docs/ops/2026-12-24-t524-correlation-list-doc-scope.md`
  - `augmentor/OPTIMIZATION_LOOP_2.md`
  - `docs/work/cross/ops/2026-12-24-t540-doc-drift-repin-and-five-section.md`（本台账）
- 未触碰其他成员在途代码文件（augmentor t316/t350/t362、oa4rust t309/t358/t352、laiyipao t361）；未提交任何真域名/IP/端口映射/个人路径/凭据。

## 逐条改动与证据

| # | 文件:行 | 前 | 后 | 依据 |
|---|---|---|---|---|
| 1 | `oa4rust/docs/ops/2026-12-23-oa4rust-t439-commend-list-gate.md:9` | 行号复钉说明标注 t521 | 标注 t540，说明 t521 之后 t509/t522/t523/t524 继续改动 `lib.rs` | `git show HEAD:.../lib.rs` 当前行号 |
| 2 | 同上 `:15` | `lib.rs:7883`（GET commend_list_paging） | `lib.rs:7954` | HEAD `lib.rs:7954` 为 `pub async fn commend_list_paging(` |
| 3 | 同上 `:21` | `lib.rs:8381`（CMS_COMMENT_LIST_VISIBLE_SQL） | `lib.rs:8452` | HEAD `const CMS_COMMENT_LIST_VISIBLE_SQL` 在 8452 |
| 4 | 同上 `:26` | `lib.rs:8390`（CMS_COMMEND_LIST_VISIBLE_SQL） | `lib.rs:8461` | HEAD `const CMS_COMMEND_LIST_VISIBLE_SQL` 在 8461 |
| 5 | 同上 `:47` | `lib.rs:9518`（comment_u2_create） | `lib.rs:9589` | HEAD `pub async fn comment_u2_create` 在 9589 |
| 6 | 同上 `:48` | `lib.rs:11134` / `lib.rs:11172` | `lib.rs:11205` / `lib.rs:11243` | HEAD `comment_commend_u3` / `comment_uncommend_u3` 分别在 11205 / 11243 |

- 未动 pin：`routes.rs:240`（GET 路由）、`routes.rs:467`（POST 路由）、`lib.rs:2048`（`commend_list_paging_page_size_size`）、t442 台账的 `0a6341c8c`。
- t522/t523/t524：各补一节 `## 结果与验收`（位置在「验证」与「风险与遗留」之间），内容只用台账内已有事实（守卫 GREEN、全量 passed/failed 数、唯一失败的环境性原因），未新增任何数字或 verdict。
- `OPTIMIZATION_LOOP_2.md`：仅在标题后第 2-3 行插入一条历史标注（`docs/augmentor/API.md`、`ARCHITECTURE.md`、`index.json` 为当时布局，现文档在 `docs/projects/augmentor/`），184 处旧链接一字未改；二进制级 diff 仅 +2 行。

## 验证

- t439 pin：6 个新行号各 1 处、6 个旧行号 0 处；`routes.rs:240/467`、`lib.rs:2048` 仍在。
- 三台账：`grep '^## '` 各 5 节（背景与根因 / 修复 / 验证 / 结果与验收 / 风险与遗留）。
- `OPTIMIZATION_LOOP_2.md`：`git diff --stat` = 2 insertions；逐行对比仅新增 2 行（首版文本模式改文件曾把一处孤立 CR 拆行，已 `git checkout` 还原后改用二进制读写，最终 0 其它差异）。
- `git diff --check`：无空白错误。

## 风险与遗留

- 行号 pin 会随 `lib.rs` 继续演进再次漂移；后续若再改 `cms_assemble_control/src/lib.rs`，需同步复钉。
- `OPTIMIZATION_LOOP_2.md` 的旧链接保留为历史记录；如需全文清理应另立任务，不属本次最小改动。
