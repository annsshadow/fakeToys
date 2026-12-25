# oa4rust 假写别名治理：GET 形状与 405 化

- 任务：t282（attempt 2 `a4f4feae-611a-47bf-9650-c149d3ca794e`）
- 执行主体：oa-owner-2
- 日期：2026-12-23
- 父提交：`d9be1df18`（P1 之前）；P2 的父提交为 `ef24fcd3f`
- 代码提交：`ef24fcd3f`（P1）、`644c6b082`（P2）；P3/P4 与本台账同批
- 判定：完成（等 captain 复核）

## 依据

- t268/t272 手读结论：`processplatform_assemble_surface` 中大量非 GET 绑定指向只读 handler，只返回
  `IdTimeRow`（`id`/`createTime`/`updateTime`）元数据，没有任何写 SQL、没有 Session、没有归属门，
  前端与移动端也没有调用方——所谓“写接口”只是读的别名。
- t272 的调用方交叉核对：唯一的真实生产非 GET 读调用是 work/draft 的
  `list/my/paging` POST，所以 P1 必须先把 GET 形状修好，不能直接 405。
- 保留族（read/task `reset/manage`、`work/v2/{id}/retract`、`workcompleted delete manage`、
  `data/job mockputtopost`）是有门的时间戳写，不属于假写别名，不得 405。

## 改动

### P1 GET 形状（`ef24fcd3f`）

- `backend/crates/processplatform_assemble_surface/src/routes.rs`：删除
  `/work/list/my/paging/{page}/{size}/{size}` 与 `/draft/list/my/paging/{page}/{size}/{size}`
  两条 GET，规范路径 `/my/paging/{page}/size/{size}` 改为 `get(handler).post(handler)`。
- `work.rs` / `draft.rs`：删除 p3 形状专用 handler。
- 前端 `frontend/packages/apis/src/domainFacades.ts`、R516 契约测试与 WorkbenchToday、
  `frontend/packages/apis/src/domainFacades.contract.ts`：paging 调用改为 GET 规范形状；
  R516 的反证⑦由「post→get」改为「get→post」。
- `mobile/src/services/index.ts` 与 `mobile` 的 shape 测试：verb 由 POST 改为 GET。
- `backend/crates/processplatform_assemble_surface/src/tests_u2.rs`：列表调用改用规范路径，
  新增 `u2_work_draft_my_paging_get_canonical_reachable`（GET 规范→401、GET 旧 p3→404、POST 规范→401）。
- `oa4rust/tests/contracts/pagination_contract.rs`：三处 draft 调用 POST→GET。

### P2 分批 405（`644c6b082`）

逐 handler 复读确认「纯 SELECT + 无调用方」后，删除 25 条非 GET 绑定：

| 族 | 删除的绑定 | handler 行为 |
| --- | --- | --- |
| applicationdict path1..7 | PUT/POST/DELETE | `SELECT xid,"xcreateTime","xupdateTime" FROM PP_E_APPLICATIONDICT WHERE xid=$1`，path/applicationFlag 被忽略 |
| serialnumber/{id} | PUT/DELETE | `SELECT ... FROM PP_C_SERIALNUMBER WHERE xid=$1` |
| data/workcompleted/{id} | PUT | `SELECT ... FROM PP_C_WORKCOMPLETED WHERE xid=$1` |
| work/{id} | DELETE | `SELECT ... FROM PP_C_WORK WHERE xid=$1` |

- 新增表驱动守卫 `u2_fake_write_alias_non_get_returns_405`：覆盖 applicationdict path1..7、
  form flag 7 形状、handover/{id}、documentversion list、workcompleted/{id}/manage、
  work permission、data from_data/from_item 四形状、data/workcompleted/{id}、serialnumber/{id}、
  work/{id}；断言 GET 非 404、PUT/POST/DELETE 均为 405 且 `Allow` 含 GET。
- 保留：applicationdict path0 的别名（`tests_u2.rs` 仍在用）、`mockputtopost`/`mockdeletetoget`
  有门写、`/work/{id}` GET（前端 workDetail 在用）。
- 重新生成 `generated_routes.rs`、`openapi/src/lib.rs`、`parity/generated_tests.rs`、
  `tests_generated.rs` 与 `tests/contracts/backend-route-methods.fixture.ts`。

### P3 sign/save/task 的 405 vs 501

- 决定：保持现状 501（`sign.rs` 的 `sign_save_task_taskId`：会话门后返回 `NotImplemented`），不改成 405。
- 理由：该端点没有真实写库路径，405 会暗示“换个方法就好”，并把 `Allow: GET` 指向另一个读端点
  （`sign_task_taskId` 是独立的只读 handler）——那是误导；501 明确表达“服务器不支持该动作”。
  代码里已保留同样理由的注释，本次不改行为。

### P4 405 的“指向 GET”

- `Allow` 头是 405 的机器可读指引：本批路径只注册 GET，405 响应带 `Allow: GET`，守卫测试已把这一点钉住。
- 刻意不做全局自定义 405 响应体：本 crate 还有 POST-only 等路径，统一写“请改用 GET”会在那些路径上说错话；
  保留 axum 默认空体 + `Allow` 头，客户端按 `Allow` 选择方法。

## 验证

后端（本机 Windows mingw 链接 `printpdf` 失败：`export ordinal too large: 78491`，故用常驻 Linux 容器，
rust 1.100-bookworm，复用 `target/release-linux-t8` 缓存）：

- P1 RED（stash 三个后端文件后）：`u2_work_draft_my_paging_get_canonical_reachable` FAILED，
  `left: 405 right: 401`。
- P1 GREEN：`test result: ok. 1 passed; 0 failed; 808 filtered out`。
- P2 RED（守卫先行、路由未删）：FAILED，`applicationdict/a/application/b/p0/p1/data PUT 必须是 405`，
  `left: 503 right: 405`。
- P2 GREEN：`test result: ok. 1 passed; 0 failed; 809 filtered out`；P4 的 Allow 断言加入后重跑仍
  `1 passed`。

前端 / 移动端：

- `pnpm exec vitest run`（domainFacades、R516、WorkbenchToday 三个文件）：`3 passed` / `14 passed`。
- `mobile` shape 测试：`15 passed`。
- `pnpm --filter @oa4rust/mobile typecheck`、`pnpm --filter @oa4rust/desktop typecheck`：exit 0。

生成物门禁（`oa4rust/backend` 下）：

- `check_generated_artifacts_up_to_date.py`、`check_openapi_up_to_date.py`、
  `check_generated_tests_up_to_date.py`：均 exit 0（66 个生成测试文件 / 1872 个 tokio 测试）。

## 结果

- work/draft my paging 只有一套 GET 规范形状，POST 兼容保留；前端、移动端与契约测试全部对齐。
- 21 个纯 SELECT 非 GET 绑定（7 族 × applicationdict path1..7 各 3 个方法 + 4 个单条）变为 405，
  `Allow: GET` 可被客户端读取；有门写与真实调用方全部保留。
- 生成物与路由源保持一致，三个门禁脚本 0 退出。

## 遗留风险

- applicationdict path0 的 PUT/POST/DELETE 别名仍在（`tests_u2.rs` 历史用例在用），需要连同测试一起治理。
- form flag、handover/{id}、documentversion list、workcompleted/{id}/manage、work permission 等
  只有 GET 的路径仍是「无 Session、无归属门，仅按 id 返回元数据」的读取面（P3 信息泄露维度），
  405 化只消除假写语义，不解决读取侧的归属校验。
- 本机 Windows 无法链接 backend 测试目标（`printpdf` 的 mingw 导出序号上限），所有后端测试结论
  都来自 Linux 容器；容器与 target 缓存是本地环境，不入库。
- `data/workcompleted/{id}/{path0...}` 的 PUT 仍映射到有门写 `mockputtopost`（保留），与已 405 的
  `data/workcompleted/{id}` PUT 语义并存，客户端应按 `Allow` 头区分。

## t309 收尾（2026-12-23）

元数据：任务 t309（attempt 067b65b6-b406-450f-8cc7-79f721d1b21f）｜执行主体 oa-owner-2｜日期 2026-12-23｜
父提交 e0098853e｜代码提交 e467ca980｜判定 完成（待 captain 复核）

### 依据

- 本节接 t282 §遗留风险第 1 条（applicationdict path0 别名仍在），按 t309 任务单四项执行：
  ①path0；②多方法族里保留的 p3 GET；③sign/task DELETE；④mockdeletetoget 的 DELETE 档。
- 复读（只读，未起服务）：applicationdict path0 handler 为纯 SELECT `PP_E_APPLICATIONDICT` id/time，
  且忽略 applicationFlag/path0；`sign_id`、`sign_task_taskId`、`task_id`、`task_id_manage` 均为纯
  SELECT `IdTimeRow`、无 Session；`taskcompleted_id_manage` 是带 `u4_require_ppc_person` 的只读。
- 调用方：t272 已核前端无调用；`tests_u2.rs:417`/`:439` 历史用例在调 path0 的 PUT/POST；
  无 sign/task/taskcompleted manage DELETE 的测试调用方。

### 改动（e467ca980）

- `routes.rs` 删除 8 条非 GET 绑定：applicationdict path0 的 PUT/POST/DELETE；`sign/{id}` DELETE；
  `sign/task/{taskId}` DELETE；`task/{id}` PUT；`task/{id}/manage` DELETE；`taskcompleted/{id}/manage` DELETE。
- `tests_u2.rs`：守卫 `u2_fake_write_alias_non_get_returns_405` 扩到 path0..7 并加入 sign/task 五条路径，
  另断言已删 manage 路径的 PUT/POST/DELETE 为 405/404；`u2r_deep_pathn_extraction_contract` 的 path0 PUT
  改为 GET；`u2r_same_path_multi_method_merging` 改为 GET 503 + PUT/POST/DELETE 405。
- 重新生成 `generated_routes.rs`、`openapi/src/lib.rs`、`parity/generated_tests.rs`、`tests_generated.rs`、
  `backend-registered-routes.fixture.ts`、`backend-route-methods.fixture.ts`。

### 验证

- RED（守卫先扩表、路由未删）：FAILED，`applicationdict/a/application/b/p0/data PUT 必须是 405`，
  left 503 / right 405；`sign/s1 DELETE` 同。
- GREEN：`cargo test --release --locked --target-dir target/release-linux-t8
  -p processplatform_assemble_surface --lib -- u2_fake_write_alias_non_get_returns_405
  u2r_same_path_multi_method_merging u2r_deep_pathn_extraction_contract` → 3 passed / 0 failed
  （Linux 容器 rust 1.100-bookworm）。
- 变异反证：临时恢复 path0 PUT 绑定 → 守卫 FAILED（left 503 / right 405）；还原后 1 passed，
  工作树 `git status` 干净。
- 生成物门禁：`check_generated_artifacts_up_to_date.py`、`check_openapi_up_to_date.py`、
  `check_generated_tests_up_to_date.py` 均 exit 0（1873 个 tokio 测试）。
- 全量 surface lib：801 passed / 1 failed / 12 ignored。唯一失败
  `dto_contract_id_time_row_other_modules_match_select` 是 9bec0a5ee（09:36，`control.rs` 投影改为
  `create_time AS`）引入的既有失败，与本任务无文件交集。

### 结果

- path0 与 sign/task 的纯 SELECT 非 GET 绑定全部下线：非 GET 返回 405+`Allow: GET`（同路径仍有 GET）
  或 404（无其它方法）；GET 读语义与原 handler 不变。
- 保留并说明理由的「写」：mockdeletetoget 注册在 DELETE 上的档（`require_admin_opt` 后真实
  `DELETE FROM PP_E_APPLICATIONDICT`，有门写）；`taskcompleted_id_manage` 本体（有门只读，仅去掉
  DELETE 绑定）；read/task reset/manage、work/v2 retract、workcompleted delete manage、data/job
  mockputtopost（有门或真实写，t272 已核）。
- ② 结论：治理后保留的多方法族里，非 GET 一侧都是有门写或 mock 写别名（mockputtopost /
  mockdeletetoget 各有真实 SQL 与门），没有「GET 读句柄 + 同路径真实写」共存需要额外处理的形状；
  GET 侧保持原样。

### 遗留风险

- 仍有 151 个 handler 多绑定，多为 mock 别名或有门写；彻底收敛需逐族（data/work、read、task 等）单独治理。
- 405 只消除假写语义；这些 GET 路径仍普遍无 Session/归属门（P3 信息泄露维度，归 t301/t352 类队列）。
- `dto_contract_id_time_row_other_modules_match_select` 既有失败仍红（非本任务，需另开任务修复）。

## 附录：t309 程序化复读总表（仍多绑定的 151 个 handler）

按 routes.rs 的 handler→方法绑定去重后，逐个在本 crate（不含 tests）内取函数体并检查标记：
写 SQL（`DELETE FROM`/`UPDATE `/`INSERT INTO`）、门（`require_admin*`/`require_ppc*`/`require_work_owner`/`require_actor`/`u4_require*`/`Session` 参数）、`SELECT`。
这是函数体级证据，不穿透委托：标记为 `OTHER` 的行必须再去 service 层确认。计数：OTHER 3、READ_GATED 9、READ_ONLY 75、WRITE_GATED 64。

| handler | 方法 | 首个路径 | 分类 | 保留/治理理由 |
|---|---|---|---|---|
| `application_flag_onlyRemoveNotCompleted` | delete,get | `/processplatform/assemble/surface/application/{flag}/{onlyRemoveNotCompleted}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `data_job_job` | get,put | `/processplatform/assemble/surface/data/job/{job}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `data_job_job_mockputtopost` | get,post | `/processplatform/assemble/surface/data/job/job/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_job_job_path0` | get,put | `/processplatform/assemble/surface/data/job/{job}/{path0}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `data_job_job_path0_mockputtopost` | get,post | `/processplatform/assemble/surface/data/job/job/path0/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_job_job_path0_path1` | get,put | `/processplatform/assemble/surface/data/job/{job}/{path0}/{path1}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `data_job_job_path0_path1_mockputtopost` | get,post | `/processplatform/assemble/surface/data/job/job/path0/path1/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_job_job_path0_path1_path2` | get,put | `/processplatform/assemble/surface/data/job/{job}/{path0}/{path1}/{path2}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `data_job_job_path0_path1_path2_mockputtopost` | get,post | `/processplatform/assemble/surface/data/job/job/path0/path1/path2/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_job_job_path0_path1_path2_path3` | get,put | `/processplatform/assemble/surface/data/job/{job}/{path0}/{path1}/{path2}/{path3}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `data_job_job_path0_path1_path2_path3_mockputtopost` | get,post | `/processplatform/assemble/surface/data/job/job/path0/path1/path2/path3/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_job_job_path0_path1_path2_path3_path4` | get,put | `/processplatform/assemble/surface/data/job/{job}/{path0}/{path1}/{path2}/{path3}/{path4}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `data_job_job_path0_path1_path2_path3_path4_mockputtopost` | get,post | `/processplatform/assemble/surface/data/job/job/path0/path1/path2/path3/path4/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_job_job_path0_path1_path2_path3_path4_path5` | get,put | `/processplatform/assemble/surface/data/job/{job}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `data_job_job_path0_path1_path2_path3_path4_path5_mockputtopost` | get,post | `/processplatform/assemble/surface/data/job/job/path0/path1/path2/path3/path4/path5/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_job_job_path0_path1_path2_path3_path4_path5_path6` | get,put | `/processplatform/assemble/surface/data/job/{job}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `data_job_job_path0_path1_path2_path3_path4_path5_path6_mockputtopost` | get,post | `/processplatform/assemble/surface/data/job/job/path0/path1/path2/path3/path4/path5/path6/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_job_job_path0_path1_path2_path3_path4_path5_path6_path7` | get,put | `/processplatform/assemble/surface/data/job/{job}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/{path7}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `data_job_job_path0_path1_path2_path3_path4_path5_path6_path7_mockputtopost` | get,post | `/processplatform/assemble/surface/data/job/job/path0/path1/path2/path3/path4/path5/path6/path7/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id` | delete,get,post,put | `/processplatform/assemble/surface/data/work/{id}` | READ_GATED | 函数体仅 SELECT 但有门/会话（有门读别名，如 reset/manage 时间戳写、retract、delete manage）→ 保留，GET 侧语义 |
| `data_work_id_mockdeletetoget` | get,post | `/processplatform/assemble/surface/data/work/{id}/mockdeletetoget` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id_mockputtopost` | get,post | `/processplatform/assemble/surface/data/work/mockputtopost/{id}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id_path0_mockdeletetoget` | delete,get | `/processplatform/assemble/surface/data/work/{id}/{path0}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id_path0_mockputtopost` | post,put | `/processplatform/assemble/surface/data/work/{id}/{path0}/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id_path0_path1_mockdeletetoget` | delete,get | `/processplatform/assemble/surface/data/work/{id}/{path0}/{path1}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id_path0_path1_mockputtopost` | post,put | `/processplatform/assemble/surface/data/work/{id}/{path0}/{path1}/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id_path0_path1_path2_mockdeletetoget` | delete,get | `/processplatform/assemble/surface/data/work/{id}/{path0}/{path1}/{path2}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id_path0_path1_path2_mockputtopost` | post,put | `/processplatform/assemble/surface/data/work/{id}/{path0}/{path1}/{path2}/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id_path0_path1_path2_path3_mockdeletetoget` | delete,get | `/processplatform/assemble/surface/data/work/{id}/{path0}/{path1}/{path2}/{path3}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id_path0_path1_path2_path3_mockputtopost` | post,put | `/processplatform/assemble/surface/data/work/{id}/{path0}/{path1}/{path2}/{path3}/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id_path0_path1_path2_path3_path4_mockdeletetoget` | delete,get | `/processplatform/assemble/surface/data/work/{id}/{path0}/{path1}/{path2}/{path3}/{path4}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id_path0_path1_path2_path3_path4_mockputtopost` | post,put | `/processplatform/assemble/surface/data/work/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id_path0_path1_path2_path3_path4_path5_mockdeletetoget` | delete,get | `/processplatform/assemble/surface/data/work/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id_path0_path1_path2_path3_path4_path5_mockputtopost` | post,put | `/processplatform/assemble/surface/data/work/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id_path0_path1_path2_path3_path4_path5_path6_mockdeletetoget` | delete,get | `/processplatform/assemble/surface/data/work/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id_path0_path1_path2_path3_path4_path5_path6_mockputtopost` | post,put | `/processplatform/assemble/surface/data/work/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id_path0_path1_path2_path3_path4_path5_path6_path7_mockdeletetoget` | delete,get | `/processplatform/assemble/surface/data/work/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/{path7}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_work_id_path0_path1_path2_path3_path4_path5_path6_path7_mockputtopost` | post,put | `/processplatform/assemble/surface/data/work/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/{path7}/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_workcompleted_id_mockputtopost` | get,post | `/processplatform/assemble/surface/data/workcompleted/mockputtopost/{id}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_workcompleted_id_path0_mockputtopost` | post,put | `/processplatform/assemble/surface/data/workcompleted/{id}/{path0}/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_workcompleted_id_path0_path1_mockputtopost` | post,put | `/processplatform/assemble/surface/data/workcompleted/{id}/{path0}/{path1}/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_workcompleted_id_path0_path1_path2_mockputtopost` | post,put | `/processplatform/assemble/surface/data/workcompleted/{id}/{path0}/{path1}/{path2}/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_workcompleted_id_path0_path1_path2_path3_mockputtopost` | post,put | `/processplatform/assemble/surface/data/workcompleted/{id}/{path0}/{path1}/{path2}/{path3}/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_workcompleted_id_path0_path1_path2_path3_path4_mockputtopost` | post,put | `/processplatform/assemble/surface/data/workcompleted/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_workcompleted_id_path0_path1_path2_path3_path4_path5_mockputtopost` | post,put | `/processplatform/assemble/surface/data/workcompleted/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_workcompleted_id_path0_path1_path2_path3_path4_path5_path6_mockputtopost` | post,put | `/processplatform/assemble/surface/data/workcompleted/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `data_workcompleted_id_path0_path1_path2_path3_path4_path5_path6_path7_mockputtopost` | post,put | `/processplatform/assemble/surface/data/workcompleted/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/{path7}/mockputtopost` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `draft_id_mockdeletetoget` | get,post | `/processplatform/assemble/surface/draft/{id}/mockdeletetoget` | OTHER | 函数体内无 SQL 标记（委托到 service 层）→ 本表不判定，需穿透复读 |
| `draft_id_start` | get,post | `/processplatform/assemble/surface/draft/{id}/start` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `draft_process_processFlag` | get,post | `/processplatform/assemble/surface/draft/process/{processFlag}` | READ_GATED | 函数体仅 SELECT 但有门/会话（有门读别名，如 reset/manage 时间戳写、retract、delete manage）→ 保留，GET 侧语义 |
| `handover_id_cancel` | get,post | `/processplatform/assemble/surface/handover/cancel/{id}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `handover_id_process` | get,post | `/processplatform/assemble/surface/handover/process/{id}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `mode_clear_person_person_manager` | get,post | `/processplatform/assemble/surface/mode/clear/person/person/{p0}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `mode_id_delete` | get,post | `/processplatform/assemble/surface/mode/{id}/delete` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `process_flag_onlyRemoveNotCompleted` | delete,get | `/processplatform/assemble/surface/process/{flag}/{onlyRemoveNotCompleted}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `process_list_application_applicationFlag_filter` | get,post | `/processplatform/assemble/surface/process/list/application/filter/{applicationFlag}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `read_id_manage` | delete,get | `/processplatform/assemble/surface/read/{id}/manage` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `read_id_manage_mockdeletetoget` | get,post | `/processplatform/assemble/surface/read/{id}/manage/mockdeletetoget` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `read_id_mockputtopost` | get,post | `/processplatform/assemble/surface/read/mockputtopost/{id}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `read_id_opinion_manage` | post,put | `/processplatform/assemble/surface/read/opinion/manage/{id}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `read_id_processing_manage` | post,put | `/processplatform/assemble/surface/read/processing/manage/{id}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `read_id_reference` | get,post | `/processplatform/assemble/surface/read/{id}/reference` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `read_id_reset_manage` | post,put | `/processplatform/assemble/surface/read/reset/manage/{id}` | READ_GATED | 函数体仅 SELECT 但有门/会话（有门读别名，如 reset/manage 时间戳写、retract、delete manage）→ 保留，GET 侧语义 |
| `read_list_id_next_count_filter` | get,post | `/processplatform/assemble/surface/read/list/next/filter/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `read_list_id_prev_count_filter` | get,post | `/processplatform/assemble/surface/read/list/prev/filter/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `read_v2_list_id_next_count` | get,post | `/processplatform/assemble/surface/read/v2/list/next/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `read_v2_list_id_prev_count` | get,post | `/processplatform/assemble/surface/read/v2/list/prev/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `read_work_workId` | get,post | `/processplatform/assemble/surface/read/work/{workId}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `read_workcompleted_workCompletedId` | get,post | `/processplatform/assemble/surface/read/workcompleted/{workCompletedId}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `readcompleted_id_manage` | delete,get | `/processplatform/assemble/surface/readcompleted/{id}/manage` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `readcompleted_id_manage_mockdeletetoget` | get,post | `/processplatform/assemble/surface/readcompleted/{id}/manage/mockdeletetoget` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `readcompleted_id_reference` | get,post | `/processplatform/assemble/surface/readcompleted/{id}/reference` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `readcompleted_list_id_next_count_filter` | get,post | `/processplatform/assemble/surface/readcompleted/list/next/filter/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `readcompleted_list_id_prev_count_filter` | get,post | `/processplatform/assemble/surface/readcompleted/list/prev/filter/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `readcompleted_v2_list_id_next_count` | get,post | `/processplatform/assemble/surface/readcompleted/v2/list/next/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `readcompleted_v2_list_id_prev_count` | get,post | `/processplatform/assemble/surface/readcompleted/v2/list/prev/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `record_id_manage` | delete,get,put | `/processplatform/assemble/surface/record/{id}/manage` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `record_id_manage_mockdeletetoget` | get,post | `/processplatform/assemble/surface/record/{id}/manage/mockdeletetoget` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `record_id_manage_mockputtopost` | get,post | `/processplatform/assemble/surface/record/manage/mockputtopost/{id}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `review_id_application_applicationFlag_manage` | delete,get | `/processplatform/assemble/surface/review/{id}/application/{applicationFlag}/manage` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `review_id_application_applicationFlag_manage_mockdeletetoget` | get,post | `/processplatform/assemble/surface/review/{id}/application/{applicationFlag}/manage/mockdeletetoget` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `review_v2_list_id_next_count` | get,post | `/processplatform/assemble/surface/review/v2/list/next/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `review_v2_list_id_prev_count` | get,post | `/processplatform/assemble/surface/review/v2/list/prev/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `script_flag_application_applicationFlag` | get,post | `/processplatform/assemble/surface/script/application/{flag}/{applicationFlag}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `serialnumber_id_mockdeletetoget` | get,post | `/processplatform/assemble/surface/serialnumber/{id}/mockdeletetoget` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `serialnumber_id_mockputtopost` | get,post | `/processplatform/assemble/surface/serialnumber/mockputtopost/{id}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `service_work_id_touch` | post,put | `/processplatform/assemble/surface/service/work/touch/{id}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `sign_id_mockdeletetoget` | get,post | `/processplatform/assemble/surface/sign/{id}/mockdeletetoget` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `sign_task_taskId_mockdeletetoget` | get,post | `/processplatform/assemble/surface/sign/task/{taskId}/mockdeletetoget` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `task_id_manage_mockdeletetoget` | get,post | `/processplatform/assemble/surface/task/{id}/manage/mockdeletetoget` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `task_id_mockputtopost` | get,post | `/processplatform/assemble/surface/task/mockputtopost/{id}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `task_id_opinion_manage` | post,put | `/processplatform/assemble/surface/task/opinion/manage/{id}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `task_id_press_manage` | get,post | `/processplatform/assemble/surface/task/{id}/press/manage` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `task_id_processing_manage` | post,put | `/processplatform/assemble/surface/task/processing/manage/{id}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `task_id_reference` | get,post | `/processplatform/assemble/surface/task/{id}/reference` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `task_id_reset_manage` | post,put | `/processplatform/assemble/surface/task/reset/manage/{id}` | READ_GATED | 函数体仅 SELECT 但有门/会话（有门读别名，如 reset/manage 时间戳写、retract、delete manage）→ 保留，GET 侧语义 |
| `task_id_will` | get,post | `/processplatform/assemble/surface/task/{id}/will` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `task_list_id_next_count_filter` | get,post | `/processplatform/assemble/surface/task/list/next/filter/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `task_list_id_next_count_filter_manage` | get,post | `/processplatform/assemble/surface/task/list/next/filter/manage/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `task_list_id_prev_count_filter` | get,post | `/processplatform/assemble/surface/task/list/prev/filter/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `task_list_id_prev_count_filter_manage` | get,post | `/processplatform/assemble/surface/task/list/prev/filter/manage/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `task_v2_id_reset` | post,put | `/processplatform/assemble/surface/task/v2/reset/{id}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `task_v2_id_resume` | get,post | `/processplatform/assemble/surface/task/v2/{id}/resume` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `task_v2_id_trigger_processing` | get,post | `/processplatform/assemble/surface/task/v2/{id}/trigger/processing` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `task_v2_list_id_next_count` | get,post | `/processplatform/assemble/surface/task/v2/list/next/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `task_v2_list_id_prev_count` | get,post | `/processplatform/assemble/surface/task/v2/list/prev/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `taskcompleted_id_manage_mockdeletetoget` | get,post | `/processplatform/assemble/surface/taskcompleted/{id}/manage/mockdeletetoget` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `taskcompleted_id_opinion_manage` | post,put | `/processplatform/assemble/surface/taskcompleted/opinion/manage/{id}` | READ_GATED | 函数体仅 SELECT 但有门/会话（有门读别名，如 reset/manage 时间戳写、retract、delete manage）→ 保留，GET 侧语义 |
| `taskcompleted_id_reference` | get,post | `/processplatform/assemble/surface/taskcompleted/{id}/reference` | READ_GATED | 函数体仅 SELECT 但有门/会话（有门读别名，如 reset/manage 时间戳写、retract、delete manage）→ 保留，GET 侧语义 |
| `taskcompleted_id_reference_control` | get,post | `/processplatform/assemble/surface/taskcompleted/{id}/reference/control` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `taskcompleted_list_id_next_count_filter` | get,post | `/processplatform/assemble/surface/taskcompleted/list/next/filter/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `taskcompleted_list_id_prev_count_filter` | get,post | `/processplatform/assemble/surface/taskcompleted/list/prev/filter/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `taskcompleted_v2_list_id_next_count` | get,post | `/processplatform/assemble/surface/taskcompleted/v2/list/next/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `taskcompleted_v2_list_id_prev_count` | get,post | `/processplatform/assemble/surface/taskcompleted/v2/list/prev/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_application_applicationFlag_process_processFlag` | get,post | `/processplatform/assemble/surface/work/application/process/{applicationFlag}/{processFlag}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_id_close_check` | get,post | `/processplatform/assemble/surface/work/{id}/close/check` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_id_mockdeletetoget` | get,post | `/processplatform/assemble/surface/work/{id}/mockdeletetoget` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `work_id_processing` | post,put | `/processplatform/assemble/surface/work/processing/{id}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_id_relative_manage` | delete,get | `/processplatform/assemble/surface/work/{id}/relative/manage` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_id_relative_manage_mockdeletetoget` | get,post | `/processplatform/assemble/surface/work/{id}/relative/manage/mockdeletetoget` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `work_id_single_manage` | delete,get | `/processplatform/assemble/surface/work/{id}/single/manage` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_id_single_manage_mockdeletetoget` | get,post | `/processplatform/assemble/surface/work/{id}/single/manage/mockdeletetoget` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `work_list_id_next_count_application_applicationFlag_filter` | get,post | `/processplatform/assemble/surface/work/list/next/application/filter/{id}/{count}/{applicationFlag}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_list_id_next_count_application_applicationFlag_filter_manage` | get,post | `/processplatform/assemble/surface/work/list/next/application/filter/manage/{id}/{count}/{applicationFlag}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_list_id_next_count_creator_current_filter` | get,post | `/processplatform/assemble/surface/work/list/next/creator/current/filter/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_list_id_prev_count_application_applicationFlag_filter` | get,post | `/processplatform/assemble/surface/work/list/prev/application/filter/{id}/{count}/{applicationFlag}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_list_id_prev_count_application_applicationFlag_filter_manage` | get,post | `/processplatform/assemble/surface/work/list/prev/application/filter/manage/{id}/{count}/{applicationFlag}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_list_id_prev_count_creator_current_filter` | get,post | `/processplatform/assemble/surface/work/list/prev/creator/current/filter/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_process_processFlag` | get,post | `/processplatform/assemble/surface/work/process/{processFlag}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_process_processFlag_force` | get,post | `/processplatform/assemble/surface/work/process/force/{processFlag}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_v2_id_add_split` | post,put | `/processplatform/assemble/surface/work/v2/add/split/{id}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_v2_id_reroute` | get,put | `/processplatform/assemble/surface/work/v2/reroute/{id}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_v2_id_reroute_mockputtopost` | get,post | `/processplatform/assemble/surface/work/v2/reroute/mockputtopost/{id}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `work_v2_id_retract` | get,put | `/processplatform/assemble/surface/work/v2/retract/{id}` | READ_GATED | 函数体仅 SELECT 但有门/会话（有门读别名，如 reset/manage 时间戳写、retract、delete manage）→ 保留，GET 侧语义 |
| `work_v2_id_retract_mockputtopost` | get,post | `/processplatform/assemble/surface/work/v2/retract/mockputtopost/{id}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `work_v2_id_rollback` | get,put | `/processplatform/assemble/surface/work/v2/rollback/{id}` | OTHER | 函数体内无 SQL 标记（委托到 service 层）→ 本表不判定，需穿透复读 |
| `work_v2_id_rollback_mockputtopost` | get,post | `/processplatform/assemble/surface/work/v2/rollback/mockputtopost/{id}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `work_v2_id_terminate` | get,post | `/processplatform/assemble/surface/work/v2/terminate/{id}` | OTHER | 函数体内无 SQL 标记（委托到 service 层）→ 本表不判定，需穿透复读 |
| `work_v2_id_trigger_processing` | get,post | `/processplatform/assemble/surface/work/v2/{id}/trigger/processing` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_v2_list_id_next_count` | get,post | `/processplatform/assemble/surface/work/v2/list/next/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `work_v2_list_id_prev_count` | get,post | `/processplatform/assemble/surface/work/v2/list/prev/{id}/{count}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `workcompleted_filter_list_id_prev_count_application_applicationFlag` | get,post | `/processplatform/assemble/surface/workcompleted/filter/list/prev/application/{id}/{count}/{applicationFlag}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `workcompleted_flag_rollback` | get,put | `/processplatform/assemble/surface/workcompleted/rollback/{flag}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `workcompleted_flag_rollback_mockputtopost` | get,post | `/processplatform/assemble/surface/workcompleted/rollback/mockputtopost/{flag}` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `workcompleted_id_delete_manage` | delete,post | `/processplatform/assemble/surface/workcompleted/{id}/delete/manage` | READ_GATED | 函数体仅 SELECT 但有门/会话（有门读别名，如 reset/manage 时间戳写、retract、delete manage）→ 保留，GET 侧语义 |
| `workcompleted_id_delete_manage_mockdeletetoget` | get,post | `/processplatform/assemble/surface/workcompleted/{id}/delete/manage/mockdeletetoget` | WRITE_GATED | 函数体内有写 SQL（DELETE/UPDATE/INSERT）且有门/会话 → 保留 |
| `workcompleted_list_id_next_count_application_applicationFlag_filter` | get,post | `/processplatform/assemble/surface/workcompleted/list/next/application/filter/{id}/{count}/{applicationFlag}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `workcompleted_list_id_next_count_application_applicationFlag_filter_manage` | get,post | `/processplatform/assemble/surface/workcompleted/list/next/application/filter/manage/{id}/{count}/{applicationFlag}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `workcompleted_list_id_prev_count_application_applicationFlag_filter` | get,post | `/processplatform/assemble/surface/workcompleted/list/prev/application/filter/{id}/{count}/{applicationFlag}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `workcompleted_process_processFlag` | get,post | `/processplatform/assemble/surface/workcompleted/process/{processFlag}` | READ_ONLY | 函数体仅 SELECT、无门无会话（未穿透委托）→ 假写候选，下一批逐个复读+调用方核对后治理 |
| `worklog_list_add_split_work_workId` | get,post | `/processplatform/assemble/surface/worklog/list/add/split/work/{workId}` | READ_GATED | 函数体仅 SELECT 但有门/会话（有门读别名，如 reset/manage 时间戳写、retract、delete manage）→ 保留，GET 侧语义 |
