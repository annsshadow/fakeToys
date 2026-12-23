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
