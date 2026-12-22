# 写方法路由落库审计：POST/PUT/PATCH/DELETE 的只读假成功清单（t437）

- 日期：2026-12-19
- 性质：静态审计（按 HTTP 方法判定，不按命名猜）。**本轮未改代码**：分类清单规模过大，按任务允许的「先交清单与优先级」交付。
- 工具：临时脚本（不入库），规则见 §1。

## 1. 方法与判据（可复现）

1. 解析全部 `.route(...)`（括号配对、顶层逗号切参），得到 **(method, path, handler, crate, file:line)**：共 **3296** 条路由，其中写方法（POST/PUT/PATCH/DELETE）**1592** 条。
2. 对每条写方法路由，在**同 crate**（找不到再全仓）定位 `fn <handler>`，取签名与函数体（大括号配对）。
3. 判定（确定性词法）：
   - **真实写**：函数体含 `INSERT INTO` / `UPDATE … SET` / `DELETE FROM`，或 `.execute(` / `.insert(` / `.update(` / `.delete(` / `.save(`。
   - **明确未实现错误**：含 `NOT_IMPLEMENTED` / `NotImplemented` / `unimplemented!` / `todo!` / `501`。
   - **只读假成功**：无上述写证据、但含 `SELECT` / `query_opt` / `query_one` / `.query(` 并返回 Ok。
   - **无法判定**：既无写也无读证据（多为委托/复杂体）。
   - **无本地 fn**：跨 crate re-export。
   - 鉴权只看**签名**里是否出现 `Session`（不看函数体是否用到）。

## 2. 聚合结果（1592 条写方法路由）

| 判定 | 条数 |
|---|---|
| 真实写 | **662** |
| 只读假成功 | **356** |
| 无法判定 | 449 |
| 无本地 fn（re-export/跨 crate） | 123 |
| 明确未实现错误 | 2 |

356 条只读假成功里：签名带 `Session` 96 条；**不带 `Session` 260 条**；handler 名看起来是动作（update/save/create/delete/reset/…）且不带 `Session` 的 **30 条**（§3）。

## 3. S 级候选（动作语义 + 写方法 + 无鉴权 + 只读成功）共 30 条

| 端点 | handler | file:line |
|---|---|---|
| POST `/processplatform/assemble/surface/sign/save/task/{taskId}` | sign_save_task_taskId | `crates/processplatform_assemble_surface/src/sign.rs:53` |
| POST `/processplatform/assemble/surface/review/create/work` | review_create_work | `.../review.rs:56` |
| POST `/processplatform/assemble/surface/review/create/workcompleted` | review_create_workcompleted | `.../review.rs:84` |
| POST `/processplatform/assemble/surface/correlation/update/job/{job}` | correlation_update_job_job | `.../correlation.rs:119` |
| POST+PUT `/processplatform/assemble/surface/read/reset/manage/{id}`、PUT `/read/{id}/reset/manage` | read_id_reset_manage | `.../read.rs:1154` |
| POST+PUT `/processplatform/assemble/surface/task/reset/manage/{id}`、PUT `/task/{id}/reset/manage` | task_id_reset_manage | `.../task.rs:1408` |
| POST+DELETE `/processplatform/assemble/surface/workcompleted/{id}/delete/manage` | workcompleted_id_delete_manage | `.../workcompleted.rs:615` |
| POST `/processplatform/assemble/surface/read/v2/list/create/{id}/{next,prev}/{count}`（及 next 前缀形态） | read_v2_list_create_id_next_count / _prev_count | `.../read.rs:686/:708` |
| POST `/processplatform/assemble/surface/readcompleted/v2/list/create/{id}/{next,prev}/{count}` | readcompleted_v2_list_create_id_* | `.../readcompleted.rs:653/:675` |
| POST `/processplatform/assemble/surface/review/v2/list/create/{id}/{next,prev}/{count}` | review_v2_list_create_id_* | `.../review.rs:273/:295` |
| POST `/processplatform/assemble/surface/task/v2/list/create/{id}/{next,prev}/{count}` | task_v2_list_create_id_* | `.../task.rs:749/:771` |
| POST `/processplatform/assemble/surface/taskcompleted/v2/list/create/{id}/{next,prev}/{count}` | taskcompleted_v2_list_create_id_* | `.../taskcompleted.rs:729/:751` |

## 4. 系统性模式（有证据）

这些「干净路径」的 handler 全部是同一形状：**只 SELECT 一行 `PP_C_*` 的 `xid/xcreateTime/xupdateTime` 就返回成功**；真正带鉴权且真的写库的实现挂在 `/mockputtopost` 或 `/mockdeletetoget` 别名上：

| 干净路径（只读，无门） | 别名（真实写，有门） |
|---|---|
| `workcompleted_id_delete_manage`（workcompleted.rs:615，DELETE） | `workcompleted_id_delete_manage_mockdeletetoget`（:638，`DELETE FROM PP_C_WORKCOMPLETED` + `u4_require_ppc_actor`） |
| `read_id_reset_manage`（read.rs:1154，PUT/POST） | `read_id_reset_manage_mockputtopost`（:1177，`UPDATE PP_C_READ` + `u4_require_ppc_person`） |
| `task_id_reset_manage`（task.rs:1408，PUT/POST） | `task_id_reset_manage_mockputtopost`（:1431，`UPDATE PP_C_TASK` + `u4_require_ppc_person`） |

与 t413 处理过的 surface retract/rollback/terminate/assignment 完全同类（已知项，不重复计入修复）。

## 5. 前端是否把它当写操作？

在 `oa4rust/frontend`（packages/apis + apps/desktop，排除测试）grep 上述干净路径（`reset/manage`、`delete/manage`、`sign/save/task`、`review/create/work`、`correlation/update/job`）：**0 处命中**（唯一相关命中是无关的 worklog 只读查询）。结论：当前桌面端不调用这些干净写路径，所以**没有用户可见的假成功**；它们属于「遗留 parity 面 + 未来误用风险」。

## 6. 分级与优先级

- **S（按判据）**：§3 的 30 条。但「前端在用」这一半不成立，故**未在本轮修复**（范围过大且风险在将来）。
- **优先级（建议下一张批量单）**：
  1. 数据破坏类（最先）：`workcompleted/{id}/delete/manage`、`read|task/{id}/reset/manage`、`sign/save/task/{taskId}`、`review/create/work*`、`correlation/update/job/{job}` —— 让干净路径**委托真实实现**（t413 的既有模式），或加归属门后返回明确错误；
  2. `v2/list/create/{next,prev}` 系列：确认它们是分页游标（读）还是建任务（写）；若只是读，建议改名或改方法，不要保留写方法；
  3. 其余 326 条只读假成功：按 `mockputtopost` 别名成对整理，统一「干净路径 = 别名路径」的鉴权与写入语义。
- **M**：356 条里 96 条带 Session 的只读写方法（鉴权有、写入无）；建议同批处理。
- **L**：449 条无法判定（需逐个人工读），以及 2 条明确未实现（已返回错误，符合预期）。

## 7. 门禁

- 未改代码：`cargo +1.100.1 check -p processplatform_assemble_surface --all-targets` 与 `cargo +1.100.1 fmt --check` 见任务回报。
- `node scripts/check-docs-integrity.mjs` → EXIT=0。

## 8. 限制

- 词法判定，不是数据流分析：委托给会写库的 service 的 handler 会被记为「无法判定」而不是「真实写」。
- 方法来自 `.route(` 注册；`merge`/`nest` 动态拼接不计。
- 未跑全量测试，也未逐个打开 1592 个 handler。
