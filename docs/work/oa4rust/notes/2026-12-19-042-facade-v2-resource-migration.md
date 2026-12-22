# t473 门面资源化：root crate facade → `/api/v2/{resource}`

## 口径

captain 拍板（本轮消息）：canonical 面统一为 `/api` 前缀下的资源式 `/api/v2/{resource}`，
作为前端唯一新入口；旧 facade 路径直接移除、不做别名过渡。版本字段以现状为准
（全仓 Rust 路由无 `{version}` 段，handler 也无 version Path/Query 参数），不存在就不造。
镜像的 processplatform/attendance v2 族（126/59/23 条）一条不动；前端 0 调用点的
v2 分页族不动。本批只做根 crate 的 facade。

## 范围矩阵（facade 全部端点 → 资源式映射）

| 旧路径 | 新路径 | 方法 | 复用 handler | 前端调用点 |
| --- | --- | --- | --- | --- |
| `/workbench/todos/{page}/{size}` | `/api/v2/workbench/todos?page={page}&size={size}` | GET | `processplatform_assemble_surface::task_list_my_paging_page_size_size` | 0 |
| `/org/directory` | `/api/v2/org/directory` | GET | `auth::unit_list` | 0 |
| `/content/reviews` | `/api/v2/content/reviews` | GET | `cms_assemble_control::document_filter_paging_u3` | 0 |
| `/audit/logs` | `/api/v2/audit/logs` | GET | `cms_assemble_control::log_list` | 0 |

- 分页从路径段改为查询参数；门面内把 query 还原成同一个 `Path((page, size))` 再调用
  原 handler，因此 handler 内的权限判据（`u4_require_session`）、状态码与错误码逐条不变。
- 其余三条直接挂原 handler，提取器与 GET 语义不变（`document_filter_paging_u3` 的
  `Option<Json<Value>>` 在 GET 无 body 时为 None）。
- 前端调用点证据：在 `oa4rust/frontend` + `oa4rust/mobile` 搜 api/http 字面量，四条路径
  0 命中；前端大量 `/org/directory` 命中是桌面路由路径（main.ts:114、
  AccountManagementView.vue:103、MyTeamView.vue:70/73、PersonDetailView.vue:58 等），
  与后端 API 门面无关。

## 未迁移项与理由

- `POST` 创建、`PUT/PATCH/DELETE` 单资源：facade 契约是只读、绝不新增写端点，
  且没有对应的既有写 handler（`x_cms_log` 写路径被契约测试明令禁止）。不造不存在的行为。
- `/api/v2/audit/logs/{id}`：`cms_assemble_control::log_id` 目前忽略 `{id}`、返回全量列表，
  映射成“单资源 GET”名不副实；修正它属于语义变更，另单处理。
- 镜像的 126/59/23 条 v2 路由、v2 分页族：按 captain 口径不动。

## 契约测试 / 快照

- `oa4rust/backend/tests/facade_contract.rs`：四条 canonical 路径断言改为新路径，
  并新增“旧路径字面量不得再出现”的反向断言。
- 生成物（`mcp_server/src/generated_routes.rs`、`openapi`、`parity`）只扫描 `crates/`，
  根 crate facade 不在其中，无需重生成；`mount_coverage_guard` 同样只扫 `crates/*`。
- 无前端 fixture/快照包含这四条 API 路径。

## 旧路径移除的影响面（全部受影响项）

- `oa4rust/backend/src/facade.rs`（实现与文档注释）。
- `oa4rust/backend/tests/facade_contract.rs:30-33/56/91`（断言与注释）。
- `oa4rust/backend/crates/cms_assemble_control/src/security_gate_tests.rs:864` 注释里的
  “门面别名 `/audit/logs`”字样会过期；该文件不在本批改动面，保留并在下批同步。
- 文档中的旧路径引用（docs/audits、docs/work 下的历史记录）：历史记录不改写；
  本 note 即新口径的出处。
- `oa4rust/e2e/live-gui-expanded.spec.ts:58` 的 `/org/directory` 是桌面路由，不是 API。

## 注入反证

1. 把 `/api/v2/audit/logs` 的映射改成错误的 `/api/v2/audit/log`：契约测试必须精确变红
   （缺 canonical 路由断言）。
2. 把 workbench 门面的 handler 换成 `auth::unit_list`：需要能精确变红；若源码级契约
   只锁路径字面量，则改为断言门面里每条路由的配对标量（路径→handler），并做同样注入。
3. 记录改动前后字节与 SHA256，反证后逐字节还原并复核 SHA256 一致。

## 门禁

- `cargo test -p oa4rust`（含 facade_contract / main 单测；无 `#[ignore]`、无 DB 依赖）
- `cargo check --all-targets`
- `cargo fmt -- --check`
- 前端 `pnpm typecheck` + `pnpm test`（本批无前端改动，作为回归）
- `python scripts/check_field_inventory.py --check`
- `node scripts/check-docs-integrity.mjs`

## 执行结果

- 改动文件：`oa4rust/backend/src/facade.rs`、`oa4rust/backend/Cargo.toml`（根包补
  `serde.workspace = true`，Query 提取需要）、`oa4rust/backend/tests/facade_contract.rs`、
  本 note。
- 针对测试 GREEN（rust:1.100-bookworm 容器，`target-linux` 复用）：
  `cargo test -p oa4rust --test facade_contract` → 6 passed / 0 failed。
  （第一次 5 passed / 1 failed 是我自己的断言过宽：`PagingQuery` 文档注释里写了
  `{page}`，已把注释改为 `?page=&size=`，断言保持“路径里不得出现 {page}”的强度。）
- 注入反证：把 `/api/v2/audit/logs` 改成 `/api/v2/audit/log` 后重跑同一测试：
  `facade_registers_canonical_read_only_routes ... FAILED`，唯一失败，
  报错 `facade 缺少 canonical 只读资源: /api/v2/audit/logs`；其余 5 条仍绿。
  逐字节还原后 SHA256 前后一致：
  `7692F536877B1EA664636A5ED000276CA447119BA940277EBECF870D6D024A89`
  （注入前 = 还原后；备份 `%TEMP%\facade.rs.t473.bak`）。
- `cargo check --all-targets`（宿主）：EXIT=0，仅既有 manifest 警告
  `unused dependency oa4rust_signature`。
- `cargo fmt -- --check`：EXIT=0。
- 根 crate 全量 `cargo test -p oa4rust --no-fail-fast`（容器 + scratch PostgreSQL）：
  `facade_contract` 6/6 绿；3 个与本改动无关的目标在 HEAD 上失败：
  1. `contract_alias_parity`：POST `/organization/assemble/personal/person/icon/mockputtopost`
     400 vs 旧径 `/person/icon/mockputtopost` 401。把 `facade.rs` 还原成 HEAD 后
     单跑仍然同样失败 → 既有失败，非本改动引入。
  2. `mount_coverage_guard`：`shared_http` 公开 `router()` 但未 merge 进 `create_app`。
  3. `quoted_relation_guard`：`processplatform_assemble_surface/src/task.rs` 的
     `"xupdateTime"` 引号关系无生效迁移。
  三者都在 `crates/*` 或既有路由上，不在本批改动面，未越界修复。
- 前端回归（无前端改动）：`pnpm typecheck` EXIT=0；`pnpm test` 355 files / 2650 tests 全绿。
- `python oa4rust/backend/scripts/field_inventory_snapshot.py --check`：OK（handlers=685…）。
- `node scripts/check-docs-integrity.mjs`：0 失效。
- 未执行 `git add/commit/push`。
