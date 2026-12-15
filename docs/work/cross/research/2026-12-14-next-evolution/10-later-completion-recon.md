# 10 · Later 清单全量落地侦察与切片计划（C3/C7/C8/C10/C18）

> 类型：只读侦察与切片设计（不改任何源码；唯一写入为本文件）。
> 任务：AgentTeams `later-completion` / t1（recon-analyst）。
> 基线：`main` HEAD **`9af3afa612fc889eba42d728b72fc37a5ad126fe`**（2026-12-15），工作树 clean（`.agent-teams/`、`.workbuddy/` 等 gitignored 目录除外）。
> 输入：`09-roadmap-final.md` §4 Later（`:138-148`）与 §2 机会总账（C3 `:69`、C7 `:77`、C8 `:74`、C10 `:75`、C18 `:73`）；同日早前审计 `docs/work/cross/ops/2026-12-15-001-later-feasibility.md`（基线 HEAD `824750be9`，本报告已按新 HEAD 复测，数字与之不一致处以本报告为准）。
> 口径：所有数字均由本文件 §附录 A 的命令实测；人日为推断值。证据路径一律仓库根相对，格式 `文件:行号`。本文件不写任何真实主机、域名、凭据或私钥路径。

---

## 0. TL;DR

| 项 | 触发条件 | 当前实测（HEAD 9af3afa61） | 可安全落地的切片数 | 建议第一步 | 需拍板 |
|---|---|---|---|---|---|
| **C3** 字段吞噬全量 | **已达**（C1 Top200 已落地 + IN-FLIGHT②③ 已收尾） | 巨型文件 **29,722 行 / 772 个顶层 fn**；`Json<Value>` **551 处 / 53 文件**；`ActionResult<Value>` **2,462** 处 vs 强类型 `ActionResult<T>` 约 **57+** 处；**无**响应字段快照工具 | 拆分 6 批 + 工具 1 + DTO 4 批 = **11** | 先抽 guards 模块（`lib.rs:21-215`）建立模式 | 分批粒度、单文件边界、DTO 选取口径 |
| **C7** shared 拆分 | 路线图要求 C3 完成后；**testkit 门禁与 C3 无关，可先做** | **71** workspace 成员，**65** 依赖 shared；shared **16,871 行**；`lib.rs:26/:34` 测试替身无条件公开；`shared::testing` 被 **217** 个文件使用；`mcp_server/src/main.rs:30` 生产路径也调 `mock_pool` | 门禁 1 + 拆 3 + 下游迁移 1 = **5** | 先 `[features] testing` 门禁（与 C3 并行不冲突） | 拆几个子 crate、`mock_pool` 归属 |
| **C8** 数据模型治理 | C3 完成后；squash/回滚需独立拍板 | **227** 个 SQL = **121** 正向 + **106** 回滚（另有 5 个 archive）；`CREATE TABLE` **391** 次 / 唯一表 **382**；FK 类声明 **10 行**（2 行 `FOREIGN KEY` + 8 行内联 `REFERENCES`；关键字 12 处）；"107 组重复编号"里 **106 组是回滚文件配对**，真正的正向重号只有 **4 组**；`migrate.rs` 只跑正向，**校验和漂移被静默改库** | lint 1 + fail-loud 1 + 需拍板 3 = **5** | 编号 lint + 校验和 fail-loud（安全、无需拍板） | 回滚策略、squash 基线、FK 范围 |
| **C10** mobile/SDK 拆分 | 版本结论已定（不升 Vue） | SDK **5,346 行**；mobile `vue 3.4.21` / `pinia 2.3.1` vs SDK+desktop `vue 3.5.42` / `pinia 4.1.0`；mobile 实际只从 SDK 取 **类型 + `extractErrorMessage`** | core/vue 边界 1 + mobile 切换 1 + desktop 可选 1 = **3** | 只做 SDK core 边界（`./core` / `./vue` exports） | 是否本轮只做 core 边界 |
| **C18** 单实例/SLO/CD | **未到**（DAU 未上千、无滚动发布） | 准备件已落地且默认关闭：单实例锁（`main.go:65`，默认不放锁）、SLO 基线 + `check-slo.mjs`、CD dry-run；缺口：`evaluateBaselineAlerts` **未接任何出口**、`METRICS_ENABLED` 默认 false、无告警投递、无 CD | 告警出口 1 + 激活清单 1 = **2**（其余不建议） | 只做激活清单与"可评估但默认关闭"的告警出口 | 触发未到时做到哪一层 |

**核心结论**：五个 Later 项中，**C3 的触发条件已经到达且是 C7/C8 的前置**；C7 的 testkit 门禁与 C8 的两项安全治理**不依赖 C3**，可以先行；C10 只应做 SDK core 边界，绝不升 mobile Vue；C18 触发未到，只做"不激活"的准备件收尾，**不建议**在触发前实现多副本限流、真实 CD 或告警投递。

---

## 1. 基线与证据口径

- 仓库：本工作区根（跨子项目 monorepo：`oa4rust/`、`laiyipao/`、`augmentor/`、`auto-checkin/`、`llm-lab/`）。本报告所有路径均相对仓库根。
- Rust 工作区：`oa4rust/backend/`（71 个 workspace 成员，`Cargo.toml:100-172`）。工具链钉死 `rust-toolchain.toml:9 channel = "1.100.1"`（本机已安装；PATH 默认 `cargo 1.99.0`，**所有 Rust 验证命令必须带 `+1.100.1`**）。
- 前端工作区：`oa4rust/`（pnpm，`pnpm-workspace.yaml:1-5` 纳入 `frontend/apps/*`、`frontend/packages/*`、`mobile`）。
- 游戏服：`laiyipao/server/`（Go；本机 `go 1.26.3`，`go.mod` 未在本报告改动）。
- 文档门禁：`node scripts/check-docs-integrity.mjs`（本报告已跑，见 §11）。
- 数字与路线图写稿时的差异（均属快照差，不是新事实）：巨型文件 `27,901 → 29,722` 行；shared `15,118 → 16,871` 行；`Json<Value> 562 → 551` 处；crate 数 `71` 为成员数（`crates/` 目录下有 89 个目录，含非成员与临时目录）。路线图数字不推翻其结论，只说明精度。

---

## 2. C3 字段吞噬全量

### 2.1 ①现状（带证据）

**A. 巨型文件**

| 事实 | 实测 | 证据 |
|---|---|---|
| `processplatform_assemble_surface/src/lib.rs` | **29,722 行** | `wc -l crates/processplatform_assemble_surface/src/lib.rs` |
| 顶层 fn 定义 | **772** 个 | `grep -cE '^(pub )?(async )?fn ' …/lib.rs` |
| 已拆出的子模块 | `pub mod designer_u2/routes/u2_render` | `…/lib.rs:11-13`；`routes.rs` 1,356 行、`u2_render.rs` 533 行 |
| 测试模块 | `designer_u2_tests/tests/tests_generated/tests_u2/security_gate_tests` + `read_my_xread_tests` | `…/lib.rs:29427-29437`、`:29535` |
| 同 crate 其他文件 | `tests_generated.rs` 16,626 行、`tests_u2.rs` 4,887 行、`security_gate_tests.rs` 2,496 行 | `wc -l` |

按函数名前缀统计的行数占用（含被归入该族的 helper，粗略但可用于切片定大小）：

| 族 | 约行数 | 族 | 约行数 |
|---|---|---|---|
| `data` | 3,821 | `applicationdict` | 1,732 |
| `work` | 3,078 | `readcompleted` | 1,602 |
| `task` | 2,888 | `attachment` | 1,306 |
| `read` | 2,121 | `workcompleted` | 1,287 |
| `taskcompleted` | 1,847 | `review` | 1,159 |
| `u2`（行映射 helper） | 1,746 | 其余 20 余族合计 | 约 8,000 |

**B. 跨族耦合（决定拆分顺序）**：guards/helper 被大量族引用，必须先抽：

| helper | 定义行 | 全文引用次数 |
|---|---|---|
| `u4_require_session` | `lib.rs:34` | 67 |
| `u4_require_ppc_person` | `lib.rs:101` | 42 |
| `u4_require_work_actor` | `lib.rs:88` | 36 |
| `u4_require_ppc_actor` | `lib.rs:66` | 26 |
| `require_admin_opt` | `lib.rs:21` | 24 |
| `filter_attr_options` | `lib.rs:9887` | 21 |
| `u4_work_read_access` | `lib.rs:138` | 11 |
| `require_actor_opt` | `lib.rs:43` | 7 |

行映射 helper 也跨族：`u2_read_list_row`（`:10300`，5 次）、`u2_read_id_row`（`:11414`，2 次）、`u2_task_list_row`（`:16294`，3 次）、`u2_taskcompleted_list_row`（`:19237`，3 次）。

**C. `Value` 边界（字段吞噬的度量）**

| 指标 | 实测 | 命令 |
|---|---|---|
| `Json<Value>` | **551 处 / 53 文件**（`crates/` 内 550 / 52；第 53 个文件是 `src/facade.rs`） | `grep -rn "Json<Value>" --include="*.rs" --exclude-dir=target .` |
| Top 文件 | `cms_assemble_control/src/lib.rs` 110、`attendance_assemble_control/src/lib.rs` 62、`organization_assemble_control/src/u2_org.rs` 39、`processplatform_service_processing/src/u2.rs` 33、`processplatform_assemble_surface/src/lib.rs` 25 | `grep -rc` |
| `ActionResult<Value>`（序列化载荷无类型） | **2,462** 处 | `grep -rn "ActionResult<Value>"` |
| 强类型 `ActionResult<T>`（T≠Value） | 约 **57+** 处（`String` 19、`T` 8、`EmpowerInfo` 8、`CalendarItem` 6、`PersonInfo` 5、`i32` 4、`CalendarEvent` 3，其余单例） | `grep -rhoE "ActionResult<[A-Za-z0-9_]+>" \| sort \| uniq -c` |
| `Value::Object` 手工拼字段 | **1,843** 处 | `grep -rn "Value::Object"` |
| 已修样板 | `u2_task_list_row`（`:16294`）按真实 SELECT 的 23 列手写映射，注释写明 R47 T-02 | `lib.rs:16294-16320` |

**D. OpenAPI / 字段清单工具现状**

- `crates/openapi/src/lib.rs` 是生成物：头部 `AUTO-GENERATED by scripts/gen_openapi_paths.py`、`Total: 3285 path items, 29 tags`（`:1-4`）。**所有响应体都是 `body = serde_json::Value`**（如 `:26`），未描述任何响应字段。
- `crates/openapi/src/request_types.rs` 只 re-export **15** 个请求 DTO（`grep -c '^pub use'`）。
- 生成/漂移守卫：`scripts/gen_openapi_paths.py`（只扫路由）、`scripts/check_openapi_up_to_date.py`（逐字比对生成物）。
- 相邻但**不是**字段清单的工具：`scripts/extract_endpoints.py`（端点清单）、`scripts/scan_row_get_column_mismatch.py`（Row 取值类型/可空性 vs 迁移列）、`scripts/scan_entity_column_mismatch.py`（sea-orm 实体 vs 迁移列）、`scripts/schema_diff.py`（live vs fresh 库形状）。
- **结论：不存在"handler 实际序列化字段 vs SELECT 列"的快照工具**；需要新建。

**E. 安全网（C3 的前置）**：`crates/parity/src/behavior_specs.rs` 有 **200** 条行为契约，前 **45** 条与手写用例一一对应（`:6-8`），行为仅 4 类（`route_exists / list_returns_array / object_returns_nonempty / login_returns_token`，`:7-10`）。`behavior_tests.rs` 559 行。**行为断言深度仍以 route_exists 为主**，对"改字段名/字段类型"这类改动的拦截力有限。

### 2.2 ②切片列表

> 全部拆分切片都改同一个 `lib.rs` → **彼此串行**（同一文件冲突）；字段工具切片只改 `scripts/`，可与拆分并行；DTO 切片在拆分完成后可按族并行（不同族文件）。

#### 拆分切片（建议 6 批）

| ID | 目标 | 写范围 | 精确验证命令 | 风险 / 回滚 | 依赖 / 冲突 |
|---|---|---|---|---|---|
| **C3-S1** | 抽 guards/helper 到 `guards.rs`（`lib.rs:21-215`），helper 改 `pub(crate)`，`lib.rs` 保留 `pub use guards::*;`；`router()`（`:735`）保持原位 | `oa4rust/backend/crates/processplatform_assemble_surface/src/lib.rs`、新增 `…/src/guards.rs` | `cd oa4rust/backend && cargo +1.100.1 check -p processplatform_assemble_surface --all-targets && cargo +1.100.1 test -p processplatform_assemble_surface --lib && cargo +1.100.1 clippy -p processplatform_assemble_surface --all-targets -- -D warnings && cargo +1.100.1 fmt --all -- --check` | 纯移动 + 可见性放宽，无行为变化；单提交可 revert | 所有拆分切片的前置 |
| **C3-S2** | `u2_*_row` 行映射 helper 归入 `u2_rows.rs`（或并入既有 `u2_render.rs`）+ `applicationdict` 族 1,732 行 | `lib.rs`、`u2_rows.rs`（新） | 同 S1 | 同上 | 依赖 S1 |
| **C3-S3** | `data` 族 3,821 行（可再按 `data_job` / `data_workcompleted` 二分） | `lib.rs`、`data.rs`（新） | 同 S1 | 最大单族，建议二分；revert 单批 | 依赖 S2（串行） |
| **C3-S4** | `work` + `task` 族 5,966 行 | `lib.rs`、`work.rs`、`task.rs` | 同 S1 | 机械移动；注意 task 族使用 `u2_task_list_row`（已 `pub(crate)`） | 依赖 S3 |
| **C3-S5** | `read` + `taskcompleted` + `readcompleted` 族 5,570 行 | `lib.rs`、`read.rs`、`taskcompleted.rs`、`readcompleted.rs` | 同 S1 | 同上 | 依赖 S4 |
| **C3-S6** | `attachment` + `workcompleted` + `review` 3,752 行 | `lib.rs`、`attachment.rs`、`workcompleted.rs`、`review.rs` | 同 S1 | 同上 | 依赖 S5 |
| **C3-S7** | 其余族（process/draft/form/application/snap/record/serialnumber/sign/documentversion/handover/correlation/worklog/mode/…）+ 收尾；`lib.rs` 只剩 `mod`/`pub use`/`router`/测试模块 | `lib.rs` + 若干新文件 | 同 S1；并断言 `wc -l lib.rs` ≤ 800 | 收尾切片，检查无遗留私有 helper | 依赖 S6 |

#### 工具切片（可并行）

| ID | 目标 | 写范围 | 精确验证命令 | 风险 / 回滚 | 依赖 / 冲突 |
|---|---|---|---|---|---|
| **C3-T1** | 字段清单快照工具：扫 handler 的 `SELECT ... FROM` 列别名与序列化键（`Value::Object(Map::from_iter([...]))`），产出 `scripts/field_inventory.snapshot.json`；`--check` 漂移即非零退出 | `oa4rust/backend/scripts/field_inventory_snapshot.py`（新）、`oa4rust/backend/scripts/field_inventory.snapshot.json`（新） | `cd oa4rust/backend && python scripts/field_inventory_snapshot.py --check`（先 0 后注入一条改动应 1） | 解析器脆弱：先只覆盖 `processplatform_assemble_surface`（单文件、模式统一），用 `--check` 告警模式起步，稳定后再进门禁 | 与拆分并行；不依赖 S1 |

#### DTO 切片（拆分后）

| ID | 目标 | 写范围 | 精确验证命令 | 风险 / 回滚 | 依赖 / 冲突 |
|---|---|---|---|---|---|
| **C3-D1..D4** | Top20 端点分批（每批 5 个）引入 `#[derive(Serialize)]` 响应结构体：字段名保持 legacy 驼峰、类型按 SELECT 可空性（`Option<T>`），每批附「结构体字段 == SELECT 别名」契约测试 | `processplatform_assemble_surface/src/dto/*.rs`（新）+ 对应族 handler | `cargo +1.100.1 test -p processplatform_assemble_surface --lib dto_contract && cargo +1.100.1 check -p processplatform_assemble_surface --all-targets` | 字段名/可空性错 → 前端静默 undefined；契约测试必须逐字段断言；单批 revert | 依赖对应族拆分完成；不同族的 DTO 批可并行 |

Top20 建议口径（供拍板）：按「SELECT 列数 − 序列化字段数」降序 × 前端消费面（`frontend/packages/apis/src/domainFacades.ts` 引用）取交集，首批取 `taskcompleted_list_my_paging_page_size_size_core`（`lib.rs:19317`）、`taskcompleted_list_my_filter_page_size_size_core`（`:19263`）、`task_list_my_filter_page_size_size_core`（`:16578`）、`task_list_my_paging_page_size_size_core`（`:16627`）、`read_list_my_paging_page_size_size_core`（`:10323`）。

### 2.3 ③建议 DAG 与并行分组

```
C3-T1（字段工具，scripts/） ──────────────────────────┐  可全程并行
                                                       │
C3-S1 ─→ C3-S2 ─→ C3-S3 ─→ C3-S4 ─→ C3-S5 ─→ C3-S6 ─→ C3-S7
                                                       │
                              C3-D1..D4（各族拆分完成后按族并行）
```

- **并行组 1**：`C3-T1` ∥ 拆分链。
- **并行组 2**（拆分完成后）：`C3-D1`（taskcompleted 族）、`C3-D2`（task 族）、`C3-D3`（read 族）、`C3-D4`（work 族）互不冲突。
- 拆分链本身**无法并行**：所有切片都改 `lib.rs`。

### 2.4 ④需 captain 拍板的决策点

**D-C3-a 分批粒度**
- (a) 一族一 PR（12+ 个）——review 最轻，但 12 次串行等待，且每次都要跑全 crate 测试。
- (b) **6 批、每批 3–6k 行机械移动（推荐）**：guards 单独一批建立模式，其余按上表；每批一个 revert 点。
- (c) 一次性拆完（单 PR 约 2.9 万行 diff）——bisect 价值归零，review 不可能逐行看，仅测试兜底。
- 证据：族行数表 §2.1-A；helper 跨族引用 §2.1-B（决定 guards 必须最先）。**推荐 (b)**。

**D-C3-b 单文件拆分边界**
- (a) **`lib.rs` 只留 `mod`/`pub use`/`router`/测试模块（≤800 行，推荐）**。
- (b) `lib.rs` 保留 guards（≤1,100 行）——少一个模块，但 guards 与 handlers 混放的问题仍在。
- (c) 按「读写」二分（read 类 vs 写类）而非按族——与路由 URL 族不对应，grep 成本高。
- **推荐 (a)**：`routes.rs` 已证明按 `pub use` 转发可行（`routes.rs` 从 `crate::` 导入全部 handler）。

**D-C3-c DTO 选取口径**
- (a) 按「SELECT 列数 − 序列化字段数」降序（字段吞噬最严重者优先）。
- (b) 按前端实际消费（`domainFacades.ts`）优先。
- (c) **两者交集（推荐）**：既不浪费在无消费者的端点，也不漏掉最严重的吞噬。
- **推荐 (c)**，首批 5 个见 §2.2。

**D-C3-d 安全网是否充足**
- 现状：200 条 behavior specs 中仅 45 条手写，行为类型 4 类（§2.1-E）。
- (a) 直接依赖现有 crate 测试 + 生成测试（推荐，配合 DTO 契约测试）。
- (b) 每族拆分前补一批行为断言（更稳，但显著增加人日）。
- **推荐 (a) + DTO 契约测试**；若 captain 要求更强安全网，则先做 (b) 的 taskcompleted/task/read 三族。

### 2.5 ⑤完成判据（C3 全量）

1. `crates/processplatform_assemble_surface/src/lib.rs` ≤ 800 行，且不含任何 handler 实现。
2. 每个族有独立模块文件；`cargo +1.100.1 test -p processplatform_assemble_surface` 全绿、clippy `-D warnings` 全绿。
3. `python scripts/field_inventory_snapshot.py --check` 在 CI 中 exit 0，且有自测证明「改一个字段 → 非零退出」。
4. Top20 端点全部返回强类型 DTO；`grep -c "ActionResult<Value>" crates/processplatform_assemble_surface/src` 比基线（696）减少 ≥20。
5. 每个 DTO 有「字段 == SELECT 别名」契约测试。

---

## 3. C7 shared 上帝 crate 可逆拆分

### 3.1 ①现状（带证据）

| 事实 | 实测 | 证据 |
|---|---|---|
| workspace 成员 | **71** | `Cargo.toml:100-172` |
| 依赖 shared 的成员 | **65**（不含 shared 自身；不依赖的 5 个：`openapi`、`realtime`、`signature`、`captcha_store`、`sms`） | 逐成员检查 `crates/*/Cargo.toml` |
| shared 源码规模 | **16,871 行** | `find crates/shared/src -name "*.rs" \| xargs wc -l` |
| Top 文件 | `session.rs` 1,415、`db/rewriter.rs` 1,307、`db/mod.rs` 1,268、`middleware/security.rs` 1,211、`tests.rs` 1,178、`middleware/rbac.rs` 1,048、`crud.rs` 693、`migrate.rs` 650 | `wc -l` |
| 测试替身无条件公开 | `pub mod mock_client;`（`:26`）、`pub mod testing;`（`:34`） | `crates/shared/src/lib.rs:26,34` |
| `shared::testing` 使用面 | **217** 个文件（**62** 个 crate 的测试） | `grep -rln "shared::testing"` |
| `shared::mock_client` 使用面 | 仅 1 个测试文件 + shared 自身测试 | `file_assemble_control/src/security_gate_tests_b77.rs:39`、`shared/src/lib.rs:265` |
| 生产路径也依赖 testing | `shared::testing::mock_pool()` 在 `mcp_server` 的 main 中，受 `OA4RUST_ALLOW_MOCK_DB=1` 控制 | `crates/mcp_server/src/main.rs:30` |
| 现有 feature | **无**（`crates/shared/Cargo.toml` 无 `[features]`） | 文件全文 |
| 孤儿文件 | `process_definition.rs` 365 行，**未被任何 `mod` 引用**（未编译） | `grep -rn "process_definition" crates/shared/src` 无 mod 命中 |
| 模块内环 | `error.rs` 生产代码依赖 `db`（`:155,:164` 的 `From` 实现调用 `classify_query_error/classify_orm_error`）；`db` 只在测试里依赖 `error`（`db/mod.rs:969,1131`） | 见左 |

### 3.2 ②切片列表

| ID | 目标 | 写范围 | 精确验证命令 | 风险 / 回滚 | 依赖 / 冲突 |
|---|---|---|---|---|---|
| **C7-S1** | 测试替身门禁：`shared/Cargo.toml` 加 `[features] testing = []`；`lib.rs:26/:34` 改 `#[cfg(feature = "testing")]`；所有使用 `shared::testing` 的 crate 在 `[dev-dependencies]` 加 `shared = { path = "../shared", features = ["testing"] }`；`mcp_server` 的 `mock_pool` 生产路径单独处理（见 D-C7-c） | `oa4rust/backend/crates/shared/{Cargo.toml,src/lib.rs}`、62 个 `crates/*/Cargo.toml`、`crates/mcp_server/{Cargo.toml,src/main.rs}` | `cd oa4rust/backend && cargo +1.100.1 check --workspace --all-targets && cargo +1.100.1 test --workspace --no-run && cargo +1.100.1 tree -p oa4rust -e features \| grep -c 'shared feature "testing"'`（默认构建应为 0） | 漏一个 dev-dep → CI 红；feature 默认关闭，revert 一个提交；不改运行时代码 | 与 C3 无文件冲突，可并行 |
| **C7-S2** | 抽 `shared_testkit` crate（`testing.rs` + `mock_client.rs`），`shared` 在 `testing` feature 下 re-export，下游导入路径不变 | `crates/shared_testkit/{Cargo.toml,src/lib.rs}`、`shared/{Cargo.toml,lib.rs}`、`Cargo.toml:100-172`（members） | 同 S1 + `cargo +1.100.1 test -p shared --features testing` | 循环依赖风险：testing 依赖 middleware/session/rate_limit → testkit 必须在它们之上；revert 单提交 | 依赖 S1 |
| **C7-S3** | 抽 `shared_db`（`db/`、`migrate.rs`、`storage.rs`），`shared` 转发 re-export | `crates/shared_db/*`、`shared/{Cargo.toml,lib.rs}`、workspace members | `cargo +1.100.1 check --workspace --all-targets && cargo +1.100.1 test -p shared -p shared_db` | `error→db` 边（§3.1）使 `error` 不能与 `db` 同层：要么把 `classify_*` 移到 `shared_db`、`From` 实现留在 facade `shared`，要么把 `error` 放在 `shared_db` 之上。需在切片内先画依赖图 | 与 S1/S2 串行（同改 `shared/Cargo.toml`+`lib.rs`） |
| **C7-S4** | 抽 `shared_http`（`middleware/`、`router.rs`、`session.rs`、`rate_limit.rs`、`netguard.rs`、`input_validation.rs`、`crud.rs`、`response.rs`、`metrics.rs`、`config.rs`、`error.rs`、`graceful.rs`、`panic_guard.rs`），`shared` 只剩 facade | `crates/shared_http/*`、`shared/*`、workspace members | 同 S3 + `cargo +1.100.1 test --workspace --no-run` | 最大切片；facade 必须保持所有既有 `shared::x` 路径可用 | 依赖 S3 |
| **C7-S5** |（可选）下游 crate 从 `shared::db` 改为 `shared_db::...`，逐 crate 迁移 | 下游 `Cargo.toml` + `use` | `cargo +1.100.1 check -p <crate> --all-targets` | 纯迁移，逐 crate revert | 依赖 S4；永远可选 |

### 3.3 ③建议 DAG 与并行分组

```
C7-S1 ─→ C7-S2 ─→ C7-S3 ─→ C7-S4 ─→ C7-S5（可选）
   ▲
   └─ 与 C3 拆分链并行（文件不冲突）；S2..S5 因同改 shared/{Cargo.toml,lib.rs} 而串行
```

- **并行组**：`C7-S1` ∥ `C3-S*`（不同文件）；`C7-S5` 与 `C7-S4` 之后的其他项目可并行。
- 路线图要求 C7 在 C3 之后；但 **S1/S2 只是测试替身门禁，不依赖 C3 的 DTO**，建议提前做（这也直接消掉 `lib.rs:26/:34` 这条证据）。

### 3.4 ④需 captain 拍板的决策点

**D-C7-a 现在做门禁还是等 C3**
- (a) **先做 S1+S2（推荐）**：不依赖 C3，直接关闭测试替身无条件公开的问题，且不改变任何生产代码。
- (b) 严格按路线图等 C3 全量完成再动。
- 证据：`lib.rs:26/:34` 与 217 个测试文件的使用面（§3.1）。

**D-C7-b 拆几个子 crate**
- (a) **4 个：testkit / db / http + shared facade（推荐）**。
- (b) 2 个（data / http）——边界更粗，`error→db` 环仍需解决。
- (c) 不拆，只做 feature 门禁（最小）。
- **推荐 (a)**；若人日紧张，先 (c)。

**D-C7-c `mcp_server` 的 `mock_pool` 归属**
- (a) `mcp_server` 的普通依赖启用 `testing` feature（简单，但测试替身仍进生产二进制）。
- (b) **把 `mock_pool` 移到 `shared::db`（推荐）**：它是"本地显式 mock 池"，不是测试替身，符合 `OA4RUST_ALLOW_MOCK_DB=1` 的语义。
- (c) 删除该回退，强制 `DATABASE_URL`（行为变化，需用户同意）。
- 证据：`crates/mcp_server/src/main.rs:24-32`。

### 3.5 ⑤完成判据（C7）

1. `shared` 默认构建不包含 `testing`/`mock_client`：`cargo tree -p oa4rust -e features | grep -c 'shared feature "testing"'` = 0。
2. shared 拆为 ≥3 个子 crate，且 **65 个下游 crate 零修改**（facade re-export 生效）。
3. `cargo +1.100.1 check --workspace --all-targets`、`cargo +1.100.1 test --workspace --no-run` 全绿。
4. `shared/src/lib.rs` 不再有 `pub mod testing;` 的无条件声明；孤儿文件处理（编译或删除）。

---

## 4. C8 oa4rust 数据模型治理

### 4.1 ①现状（带证据）

| 事实 | 实测 | 证据 |
|---|---|---|
| 迁移 SQL | **227** 个根级文件 = **121** 正向 + **106** `*_rollback.sql`；另有 **5** 个 `migrations/archive/` | `find migrations -maxdepth 1 -name "*.sql"` 等 |
| 正向编号范围 | 001–119 | 文件名 |
| `CREATE TABLE` | **391** 次，唯一表名 **382**（重复 8 张：`x_org_definition`、`x_msg_message`、`x_cms_commend`、`x_ai_model`、`x_ai_file`、`bbs_subject_info`、`bbs_section_info`、`bbs_forum_info`） | `grep -rhoiE "CREATE TABLE…"` |
| FK 类声明 | **10 行**：2 行显式 `FOREIGN KEY … REFERENCES` + 8 行内联 `REFERENCES`（关键字共 12 处：2 + 10） | `grep -rhiE "FOREIGN KEY\|REFERENCES " migrations/*.sql \| wc -l`（10）与分别计数（2 / 10） |
| `CREATE INDEX` | 238 | `grep -rhiE 'CREATE (UNIQUE )?INDEX'` |
| `ALTER TABLE`（正向） | 937 | 逐文件排除 `_rollback.sql` |
| `DROP TABLE`（正向） | **0**（全部 365 次都在回滚文件） | 同上 |
| 其他破坏性（正向） | `DROP COLUMN` 3、`DELETE FROM` 4、`DROP INDEX` 0、`DROP CONSTRAINT` 0 | 同上 |
| 重复编号 | 按全部文件算 **107** 组；**其中 106 组是「正向 + 其回滚」**；真正的正向重号 **4 组**：006（2）、007（3）、038（2）、089（2） | `sed -E 's/^([0-9]+).*/\1/' \| sort \| uniq -c` |
| 迁移执行器 | 只跑正向：跳过 `archive/`（`migrate.rs:170-172`）与 `*_rollback.sql`（`:177-179`），按文件名字典序（`:184`）；`schema_migrations` 记录 version/checksum（`:154`） | `oa4rust/backend/crates/shared/src/migrate.rs` |
| 校验和漂移 | **文档说 loudly fail（`:19-21`），代码却在 warn 后改写已存 checksum 并继续（`:201-222`）** | 同文件 |

### 4.2 ②切片列表

| ID | 目标 | 写范围 | 精确验证命令 | 风险 / 回滚 | 依赖 / 冲突 |
|---|---|---|---|---|---|
| **C8-S1** | 编号 lint：正向迁移编号不得重复（现有 4 组进带理由的 allowlist）；回滚文件必须有同号正向配对，反之亦然 | `oa4rust/backend/scripts/check_migration_order.py`（新）、allowlist（同目录 JSON/MD） | `cd oa4rust/backend && python scripts/check_migration_order.py`（exit 0）；自测：临时复制一个同号文件 → exit 1 后删除 | 纯脚本；revert 安全 | 独立；可与 C3/C7 并行 |
| **C8-S2** | 校验和漂移 fail-loud：`migrate.rs:201-222` 改为返回错误（给出修复步骤），或提供显式 `MIGRATIONS_ALLOW_CHECKSUM_DRIFT=1` 逃生口并大声告警 | `oa4rust/backend/crates/shared/src/migrate.rs` | `cargo +1.100.1 test -p shared migrate`（无 `DATABASE_URL` 时 DB 用例自动 SKIP，需新增一个不依赖 DB 的单元测试覆盖漂移分支） | 若历史上有人改过已应用迁移，启动会失败；逃生口 + 文档缓解；revert 单提交 | 与 C7-S3 同文件（migrate.rs 会迁入 shared_db），需排序 |
| **C8-S3** | 回滚运行器：`migrate --rollback-to <version>` 逆序执行 `*_rollback.sql` 并更新 `schema_migrations`；先做配对校验 | `shared/src/migrate.rs`、`oa4rust/backend/src/main.rs`（若有 `--migrate-only` 入口） | 需 live PG：`DATABASE_URL=... cargo +1.100.1 test -p shared migrate_rollback`；并在一次性库上演练 | **高**：误用会删数据；必须 dry-run + 备份；需 captain 拍板 | 依赖 C8-S2；与 C8-S4 互斥（先回滚还是先 squash） |
| **C8-S4** | squash 基线：从 live 库导出 `migrations/000_baseline.sql`，001–119 移入 archive；`schema_migrations` 基线策略 | `oa4rust/backend/migrations/*`、`archive/` | fresh 库跑 `--migrate-only`，再用 `scripts/schema_diff.py` 与参考库对账；必须在备份库演练 | **最高**：需 live 库、备份、维护窗口；不可离线完成 | 依赖拍板；与 C8-S3 二选一优先 |
| **C8-S5** | 关键 FK：挑 2–3 条核心关系（如战报→用户）先清孤儿再加约束 | 新迁移 + 清理脚本（`scripts/`） | live 库：孤儿查询为 0 后加约束；`schema_diff.py` | **高**：历史孤儿行会让加约束失败；需先清理并备份 | 依赖拍板与 live 库 |

### 4.3 ③建议 DAG 与并行分组

```
C8-S1（lint，独立）───────────────┐ 可并行
C8-S2（checksum）─→ C8-S3（回滚）──┤
                     └→ C8-S4（squash，需 live DB + 拍板）
                     └→ C8-S5（FK，需 live DB + 拍板）
```

- **可并行组（离线、安全）**：`C8-S1`、`C8-S2`。
- `C8-S3/S4/S5` 都需要 live 数据库与 captain 拍板，且彼此在迁移目录上冲突，必须串行。

### 4.4 ④需 captain 拍板的决策点

**D-C8-a 回滚策略**
- (a) **保持正向-only + 把回滚脚本作为"人工操作手册"（推荐，短期）**：现状 106 个 rollback 文件已存在，`migrate.rs` 明确不自动执行（`:177-179`）。
- (b) 实现 `--rollback-to` 运行器（C8-S3）：季度级，需要演练环境。
- (c) squash 基线（C8-S4）后再谈回滚：一次收敛历史，但风险最高。
- 证据：`migrate.rs:163-184`、`migrations/` 计数。**推荐 (a)**，除非有明确的回滚演练需求。

**D-C8-b 是否 squash 基线**
- (a) 不做（推荐）：fresh 库重放 121 条正向迁移已有 391 次建表、937 次 ALTER，但没有 `DROP TABLE`，重放是可接受的。
- (b) 做：能收敛历史，但需要 live 库 dump + 备份 + 维护窗口，且必须与 C8-S3 二选一。
- 证据：正向 `DROP TABLE` = 0（§4.1），说明重放破坏性比 03 报告写的低。

**D-C8-c FK 范围**
- (a) 不做（应用层保证，现状）。
- (b) **只做 2–3 条核心关系（推荐，如果要做）**。
- (c) 全面加 FK：需要清理大量孤儿行，季度级，不建议。

**D-C8-d "107 组重复编号"的口径**
- 这不是 107 个冲突，而是 **106 组回滚配对 + 4 组真正重号**（§4.1）。建议在路线图与台账里改用「4 组正向重号」的口径，避免误导后续投入。

### 4.5 ⑤完成判据（C8）

1. `python scripts/check_migration_order.py` 进 CI，且自测证明会红。
2. 校验和漂移必须显式失败或显式逃生；有单测覆盖。
3. 若拍板做 S3/S4/S5：在一次性库上演练通过、`schema_diff.py` 无红项、回滚/恢复步骤写入 deploy 文档。
4. 若拍板不做：在路线图/台账中记录决定与理由，并把「107 组重复编号」更正为「4 组正向重号」。

---

## 5. C10 mobile/SDK 双运行时拆分

### 5.1 ①现状（带证据）

| 事实 | 实测 | 证据 |
|---|---|---|
| SDK 源码 | **5,346 行** | `find frontend/packages/sdk/src -type f \| xargs wc -l` |
| SDK 依赖 | `vue ^3.5.13`、`pinia ^4.1.0`、`vue-router ^5.5.3`、`vue-i18n ^11.4.24` | `frontend/packages/sdk/package.json` |
| mobile 依赖 | `vue 3.4.21`、`pinia ^2.3.1`、`@dcloudio/uni-* 3.0.0-alpha-…` | `oa4rust/mobile/package.json` |
| desktop 依赖 | `vue ^3.5.13`、`pinia ^4.1.0` | `frontend/apps/desktop/package.json` |
| 实际安装 | mobile `vue 3.4.21`；sdk/desktop `vue 3.5.42`；pinia `2.3.1` vs `4.1.0` | `node -e require(...)`；`pnpm-lock.yaml:3665,3674,4405,4413` |
| mobile 对 SDK 的真实使用 | 仅 `type OAUser`（`mobile/src/store/session.ts:10`、`mobile/src/pages/team/team.vue:14`）、`extractErrorMessage`/`type ApiResponse`（`mobile/src/services/http.ts:13`）、`type ApiResponse, OAUser`（`mobile/src/services/index.ts:14`） | grep |
| 解析方式 | alias 到 SDK 源码目录 | `mobile/vite.config.ts:33`、`mobile/vitest.config.ts:16`、`mobile/tsconfig.json:10` |
| SDK 内框架无关模块 | `api.ts`、`safeRedirect.ts`、`types.ts`、`websocket.ts`（无 vue/pinia import） | grep `from 'vue'\|from 'pinia'` |
| SDK 内框架绑定模块 | `app.ts:4-6`（pinia/vue/vue-router）、`i18n.ts:4-6`（vue/vue-i18n）、`router.ts:13`、`session.ts:4-5`（pinia/vue）、`theme.ts:4`、`widget.ts:4` | 同左 |
| 白屏教训 | Vue 3.5 导致 uni-app H5 tabBar 白屏，钉 3.4.21 家族 | `oa4rust/pnpm-workspace.yaml:53-72` |

### 5.2 ②切片列表

| ID | 目标 | 写范围 | 精确验证命令 | 风险 / 回滚 | 依赖 / 冲突 |
|---|---|---|---|---|---|
| **C10-S1** | SDK 入口分层：新增 `src/core.ts`（api/safeRedirect/types/websocket）与 `src/vue.ts`（app/i18n/router/session/theme/widget）；`package.json` exports 加 `./core`、`./vue`；根 `index.ts` 继续 re-export 两者（向后兼容） | `oa4rust/frontend/packages/sdk/{package.json,src/index.ts,src/core.ts,src/vue.ts}` | `cd oa4rust && pnpm --filter @oa4rust/sdk build && pnpm --filter @oa4rust/sdk typecheck` | exports map 写错会让所有消费方解析失败；保留根入口即可 revert | 独立 |
| **C10-S2** | mobile 只从 `@oa4rust/sdk/core` 导入（类型 + `extractErrorMessage`）；确认 vite/tsconfig alias 支持子路径 | `oa4rust/mobile/{src/services/http.ts,src/store/session.ts,src/services/index.ts,src/pages/team/team.vue,vite.config.ts,vitest.config.ts,tsconfig.json}` | `cd oa4rust && pnpm --filter @oa4rust/mobile typecheck && pnpm --filter @oa4rust/mobile test && pnpm --filter @oa4rust/mobile build:h5` | 子路径 alias 解析失败 → 构建红；不改 Vue 版本；revert 单提交 | 依赖 C10-S1 |
| **C10-S3**（可选） | desktop 改用 `./vue` / `./core` 子路径 | `oa4rust/frontend/apps/desktop/src/**` | `pnpm --filter @oa4rust/desktop typecheck && pnpm --filter @oa4rust/desktop test` | 纯导入路径；可延后 | 依赖 C10-S1 |

### 5.3 ③建议 DAG 与并行分组

```
C10-S1 ─→ C10-S2
      └─→ C10-S3（可选，可与 S2 并行）
```

- **并行组**：`C10-S1` ∥ 其他项目；`C10-S2` ∥ `C10-S3`。
- **禁止**：升级 mobile 的 Vue/Pinia（路线图 §5 不做清单 `:158` + `pnpm-workspace.yaml:53-72` 的白屏实测）。

### 5.4 ④需 captain 拍板的决策点

**D-C10-a 是否先只做 SDK core 边界**
- (a) **只做 S1（+S2）（推荐）**：证据是 mobile 只用到类型与一个纯函数（§5.1），拆出 core 后 mobile 的运行时依赖面显著缩小，且不动任何 Vue 版本。
- (b) 同时做 desktop 迁移（S3）：收益小（desktop 本来就用 3.5/Pinia 4）。
- (c) 做双运行时彻底拆分（mobile 全套 Pinia 2 兼容层）：季度级，不建议。
- 证据：mobile 的 4 处 import（§5.1）与 2 个 Vue 版本（`pnpm-lock.yaml:4405,4413`）。**推荐 (a)**。

**D-C10-b SDK core 的边界定义**
- (a) **按"是否 import vue/pinia/vue-router/vue-i18n"机械划分（推荐）**：可验证、无争议。
- (b) 按业务模块划分（session 也算 core）——session.ts 依赖 pinia，会把 Pinia 4 带进 mobile。
- **推荐 (a)**。

### 5.5 ⑤完成判据（C10）

1. `@oa4rust/sdk` 暴露 `./core` 与 `./vue` 两个入口，根入口保持兼容。
2. mobile 源码中 `from '@oa4rust/sdk'` 为 0（全部改为 `/core`）。
3. `pnpm --filter @oa4rust/mobile build:h5` 通过；mobile 的 Vue/Pinia 版本不变（`vue 3.4.21`、`pinia 2.x`）。
4. `pnpm --filter @oa4rust/sdk typecheck`、desktop typecheck/test 不回归。

---

## 6. C18 单实例假设解除 + 结算 SLO/压测 + 告警/CD

### 6.1 ①现状（带证据）

| 维度 | 现状 | 证据 |
|---|---|---|
| 单实例锁 | 已实现，**默认关闭**；`SINGLE_INSTANCE_LOCK` 未设置即不放锁；Unix `flock`，Windows 明确报错 | `laiyipao/server/cmd/api/single_instance.go`；`main.go:65`；`_unix.go`；`_windows.go`；4 个单测 `single_instance_test.go` |
| 进程内限流 | per-IP / 全局 / 身份三档都注释了「多副本时额度 = N × 副本数」 | `internal/httpapi/middleware.go:146,876-880,989-1031,1046` |
| 进程内缓存 | TTL 缓存（看板/经济），每实例各一份 | `internal/service/service.go:136`；`internal/service/ttlcache.go` |
| 结算并发 | token 认领是条件 UPDATE + 检查 `RowsAffected`，幂等由 DB 保证；另有重复结算对账 | `internal/service/game.go:239,481-489`；`internal/service/reconcile.go:96,263` |
| SLO 基线 | 8 条玩家主链路（含 `/battle/settle` 预算 300ms、p95 80.129ms），由 `check-slo.mjs` 守卫 | `laiyipao/server/scripts/slo_baseline.json`；`check-slo.mjs` |
| 结算压测 | `cmd/playertest` 的 settle 场景用真 token + 真回放哈希，输出 JSON 供 check-slo | `laiyipao/server/cmd/playertest/main.go:26,71,477-520` |
| 通用压测器 | `cmd/loadtest` 只支持单 URL | `laiyipao/server/cmd/loadtest/main.go`（头注释） |
| 告警判据 | 阈值与状态机已实现（p95 500ms、失败率 5%、5xx 5%、池占用 90%、慢 SQL 500ms、结算慢率 5%），但 `evaluateBaselineAlerts` **只被测试调用**，没有 HTTP/CLI 出口 | `internal/httpapi/metrics_baseline.go:31-41,75`；`grep` 无生产调用 |
| 指标端点 | `METRICS_ENABLED` **默认 false**，开启才注册 | `internal/config/config.go:622`；`internal/httpapi/routes.go:74`；`metrics.go:78` |
| CD | 只有 dry-run 检查脚本；部署是手工 scp + systemd（单机） | `laiyipao/scripts/cd-dry-run.mjs`；`laiyipao/deploy/README.md:20,56` |
| 部署拓扑 | 单机 systemd `laiyipao.service`（`0.0.0.0:9020`） | `deploy/README.md:20` |

### 6.2 ②切片列表

| ID | 目标 | 写范围 | 精确验证命令 | 风险 / 回滚 | 依赖 / 冲突 |
|---|---|---|---|---|---|
| **C18-S1** | 告警判据出口：新增 `cmd/alertcheck`（读一份 JSON 输入：run record 统计/池占用/结算统计），复用 `evaluateBaselineAlerts` 打印 `ok/breach/insufficient_data`；不编造样本，缺样本即 `insufficient_data` | `laiyipao/server/cmd/alertcheck/main.go`（新）、`internal/httpapi/metrics_baseline.go`（导出评估函数或复用） | `cd laiyipao/server && go test ./internal/httpapi/ -run Baseline && go run ./cmd/alertcheck -in testdata/alertcheck_sample.json` | 纯只读工具；不接业务路径；revert 单提交 | 独立；不激活任何开关 |
| **C18-S2** | 激活清单：在部署文档写明「何时启用」：`SINGLE_INSTANCE_LOCK`（多实例/滚动发布前）、`METRICS_ENABLED`（需要指标时）、SLO 命令、CD dry-run；全部用占位符 | `laiyipao/deploy/README.md` | `node scripts/check-docs-integrity.mjs`（仓库根） | 纯文档 | 独立 |

**明确不建议的切片**：
- 把限流迁到 Redis/共享计数器：引入新中间件依赖，且触发条件未到（`middleware.go:876-880` 注释即以此为前提）。
- 真实 CD（自动发布 workflow）：需要部署密钥与回滚窗口，触发条件未到（`cd-dry-run.mjs` 头注释明确「这是准备，不是自动 CD」）。
- 激活单实例锁/指标端点：路线图 §4 明确「提前做是过度工程」（`09-roadmap-final.md:146`）。

### 6.3 ③建议 DAG 与并行分组

```
C18-S2（文档） ── 并行
C18-S1（告警出口） ── 并行
其余（Redis 限流 / 真 CD / 激活开关）── 等触发条件，不排期
```

### 6.4 ④需 captain 拍板的决策点

**D-C18-a 触发未到时做到哪一层**
- (a) **什么都不做，保持现状（最省力）**：准备件已齐（锁/SLO/dry-run），触发未到。
- (b) **只做 S2（激活清单文档）+ S1（可评估但默认不投递的告警出口）（推荐）**：2 个小切片，不激活任何开关、不新增运行时依赖，把"触发时该按哪个按钮"写清楚。
- (c) 激活单实例锁与指标端点：**不建议**，违反路线图「提前做是过度工程」的判断。
- (d) 实现共享限流 + 真 CD：**强烈不建议**，季度级且无触发证据。
- 证据：§6.1 全部行；`single_instance.go` 头注释自述默认关闭的理由。**推荐 (b)**，若追求最小则 (a)。

**D-C18-b 告警出口形态**
- (a) **离线 CLI（`cmd/alertcheck`，推荐）**：不依赖新基础设施，缺样本如实 `insufficient_data`。
- (b) HTTP 端点（需要鉴权 + 指标开关）。
- (c) 接 Prometheus/Alertmanager：需要外部系统，过度工程。
- **推荐 (a)**。

### 6.5 ⑤完成判据（C18）

- 触发未到期间的完成判据：**准备件保持默认关闭**，且有文档说明激活条件与步骤；`go test ./cmd/api ./internal/httpapi` 全绿；SLO 守卫与 CD dry-run 可跑。
- 若触发到达（DAU 上千或需要滚动发布），另立任务：共享限流、告警投递、CD 流水线与多实例演练，验收以「双实例下限额正确、发布可回滚、告警可达」为准。

---

## 7. 总 DAG 与并行分组（跨项）

```
现在可并行（互不冲突）：
  ├─ C3-S1 → C3-S2 → … → C3-S7（串行链，oa4rust/backend/…/lib.rs）
  ├─ C3-T1（scripts/）
  ├─ C7-S1 → C7-S2（shared + 63 个 Cargo.toml）
  ├─ C8-S1（scripts/）、C8-S2（shared/migrate.rs）
  ├─ C10-S1 → C10-S2（frontend sdk/mobile）
  └─ C18-S1 ∥ C18-S2（laiyipao）

需拍板后（依赖 live DB / 备份）：
  └─ C8-S3 / C8-S4 / C8-S5（串行，一次性库演练）

C3 全量完成后：
  └─ C7-S3 → C7-S4 →（可选）C7-S5
```

并发建议（按 2 人并行）：**甲线** C3 拆分链；**乙线** C7-S1/S2 → C8-S1/S2 → C10-S1/S2 → C18-S1/S2。C3-T1 可插在任一线。

---

## 8. 决策点汇总（给 captain 一页）

| ID | 问题 | 推荐 | 备选 | 代价 |
|---|---|---|---|---|
| D-C3-a | 拆分批次粒度 | 6 批（3–6k 行/批） | 一族一 PR / 一次性 | 更细=更多等待；更粗=review 失效 |
| D-C3-b | `lib.rs` 最终边界 | ≤800 行（仅 mod/router/测试） | 保留 guards | 保留 guards 则职责仍混 |
| D-C3-c | Top20 选取 | 列差 × 前端消费交集 | 单一维度 | 交集需先有快照工具 |
| D-C3-d | 安全网 | 现有测试 + DTO 契约测试 | 每族先补行为断言 | 后者更稳但更慢 |
| D-C7-a | 门禁时机 | 现在做 S1/S2 | 等 C3 | 等待不会降低风险，只延后收益 |
| D-C7-b | 拆几个 | 4（testkit/db/http+facade） | 2 / 仅门禁 | 边界越细收益越高、人日越多 |
| D-C7-c | `mock_pool` | 移入 `shared::db` | feature 进生产依赖 / 删除回退 | 后者有行为变化 |
| D-C8-a | 回滚策略 | 保持正向-only + 文档 | 实现回滚运行器 | 后者需演练环境 |
| D-C8-b | squash 基线 | 不做 | 做 | 需 live 库 + 备份 |
| D-C8-c | FK 范围 | 不做或只 2–3 条 | 全面 | 全面=季度级 |
| D-C10-a | SDK 边界 | 只做 core（S1+S2） | 加 desktop / 彻底拆分 | 彻底拆分季度级且无收益证据 |
| D-C10-b | core 划分 | 按框架 import 机械划分 | 按业务模块 | 后者会把 Pinia 4 带进 mobile |
| D-C18-a | C18 做到哪层 | 只做 S1+S2 | 什么都不做 / 激活开关 | 激活=过度工程 |
| D-C18-b | 告警出口 | 离线 CLI | HTTP / Prometheus | 后者要基础设施 |

---

## 9. 完成判据汇总

| 项 | 判定「完成」的最小证据 |
|---|---|
| C3 | `lib.rs` ≤800 行；各族模块化；字段快照工具进 CI 且自测会红；Top20 DTO + 契约测试；`cargo test -p processplatform_assemble_surface` 绿 |
| C7 | 默认构建无 `testing` feature；shared 拆 ≥3 子 crate 且 65 个下游零修改；workspace check/test-no-run 绿 |
| C8 | 编号 lint 进 CI；checksum 漂移显式失败；若拍板 S3/S4/S5 则一次性库演练 + `schema_diff.py` 无红；否则记录决定并更正「107 组」口径 |
| C10 | SDK 暴露 `./core`/`./vue`；mobile 零根入口导入；mobile H5 build 绿且 Vue 版本不变 |
| C18 | 准备件保持默认关闭 + 激活文档；`go test ./cmd/api ./internal/httpapi` 绿；SLO/dry-run 可跑；触发到达后另立任务 |

---

## 10. 诚实边界

- 本报告未运行任何 Rust/Go/前端测试与构建，只做静态读取与计数；因此「测试通过」不在本报告声明范围内，验证命令均为设计，不是已执行结果。
- 未连接任何数据库：C8 的 FK/表数是从迁移 SQL 文本统计的上界近似（最终库形状需 live 库 `information_schema` 才能确证）；C3 的行数为 `wc -l` 快照。
- 族行数（§2.1-A）是按函数名前缀的粗略归属，helper 会落到其所在族的行数里，仅用于定切片大小，不是精确边界。
- 人日、季度级等时间判断均为推断；未查看 Hindsight 记忆页（工作区禁用）。
- 决策点只给证据与推荐，最终处置权在 captain。

---

## 附录 A — 证据命令（可复跑，均在仓库根）

```bash
# 基线
git rev-parse HEAD                                   # 9af3afa61...
git status --porcelain                               # 空（gitignored 目录除外）

# C3
wc -l oa4rust/backend/crates/processplatform_assemble_surface/src/lib.rs          # 29722
grep -cE '^(pub )?(async )?fn ' oa4rust/backend/crates/processplatform_assemble_surface/src/lib.rs  # 772
grep -rn 'Json<Value>' --include='*.rs' --exclude-dir=target oa4rust/backend | wc -l     # 551
grep -rl 'Json<Value>' --include='*.rs' --exclude-dir=target oa4rust/backend | wc -l     # 53
grep -rn 'ActionResult<Value>' --include='*.rs' --exclude-dir=target oa4rust/backend | wc -l  # 2462
head -5 oa4rust/backend/crates/openapi/src/lib.rs     # AUTO-GENERATED / 3285 path items
sed -n '16294,16320p' oa4rust/backend/crates/processplatform_assemble_surface/src/lib.rs

# C7
awk 'NR>=100 && NR<=172' oa4rust/backend/Cargo.toml | grep -c '"crates/'            # 71
find oa4rust/backend/crates/shared/src -name '*.rs' | xargs wc -l | tail -1          # 16871
nl -ba oa4rust/backend/crates/shared/src/lib.rs | sed -n '26p;34p'
grep -rln 'shared::testing' --include='*.rs' oa4rust/backend/crates | wc -l          # 217
sed -n '24,34p' oa4rust/backend/crates/mcp_server/src/main.rs

# C8
find oa4rust/backend/migrations -maxdepth 1 -name '*.sql' | wc -l                    # 227
find oa4rust/backend/migrations -maxdepth 1 -name '*.sql' ! -name '*_rollback.sql' | wc -l  # 121
grep -rhoiE 'CREATE TABLE (IF NOT EXISTS )?[a-zA-Z0-9_"]+' oa4rust/backend/migrations/*.sql | wc -l  # 391
grep -rhiE 'FOREIGN KEY|REFERENCES ' oa4rust/backend/migrations/*.sql | wc -l        # 10 行
grep -rhiE 'FOREIGN KEY' oa4rust/backend/migrations/*.sql | wc -l                    # 2
grep -rhiE 'REFERENCES ' oa4rust/backend/migrations/*.sql | wc -l                    # 10（合计关键字 12）
sed -n '163,222p' oa4rust/backend/crates/shared/src/migrate.rs

# C10
cat oa4rust/frontend/packages/sdk/package.json oa4rust/mobile/package.json
grep -nE '^  (vue|pinia)@' oa4rust/pnpm-lock.yaml                                    # 3.4.21 / 3.5.42 / 2.3.1 / 4.1.0
grep -rn "@oa4rust/sdk" oa4rust/mobile/src oa4rust/mobile/vite.config.ts
sed -n '53,72p' oa4rust/pnpm-workspace.yaml

# C18
sed -n '60,70p' laiyipao/server/cmd/api/main.go
grep -n 'func perIPLimiter\|func globalLimiter\|进程内计数' laiyipao/server/internal/httpapi/middleware.go
sed -n '470,495p' laiyipao/server/internal/service/game.go
node laiyipao/server/scripts/check-slo.mjs --help 2>/dev/null || sed -n '1,30p' laiyipao/server/scripts/check-slo.mjs
grep -rn 'evaluateBaselineAlerts' laiyipao/server --include='*.go'
grep -n 'MetricsEnabled' laiyipao/server/internal/config/config.go
node laiyipao/scripts/cd-dry-run.mjs --json | head -40

# 文档门禁
node scripts/check-docs-integrity.mjs
```
