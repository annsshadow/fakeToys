# oa4rust Now 层落地计划（C4 授权 / C5 Fail loud / C1 最小切片）

> 日期：2026-12-15 · 性质：可执行 plan（只读证据，未改任何业务代码、未跑全量测试）
> 依据：`docs/work/cross/research/2026-12-14-next-evolution/09-roadmap-final.md`（下称「路线图」）§4 Now 序 1/2/3（:104-108）、§7 风险表（:208-219）；`03-oa4rust-opportunities.md`（下称「机会报告」）#5/#7/#17 及 attempt5 深化（:267-339）。
> 三项**互相独立，可分三个 PR**；总人日 2 + 1 + ≤3 = **≤6 人日**（路线图 :106-108）。人日均为推断值（路线图 :5 口径），未实测。
> 所有数字均带 `文件:行号`，计数为本轮文件系统快照实测（2026-12-14）。

---

## 0. 三条硬约束（写入风险，不得越界）

1. **C5 Fail loud 只在 `process_surface` 单 crate 灰度两处**：仅 `oa4rust/backend/crates/process_surface/src/lib.rs:21`（`list_ids` 池获取失败）与 `:34`（`list_ids` SQL 查询失败）。**全 workspace 其余 617 处 `legacy_success` 不在本次范围**（实测总数 619，`process_surface` 自身还有 :55/:126/:136/:171 四处也不动），不一次性全改。依据路线图 §7（:210）明确「619 处其余 617 处不在本次范围」。
2. **C1 最小切片必须在 C2/C3 任何 oa4rust 重构之前拿到首批行为断言**（路线图 :108、:116「3 必须在 C2/C3 任何 oa4rust 重构之前」；依赖链 `: C1 → C2 / C3`，:136）。本次只做后端 45 条 `behavior_tests.rs` 接入生成器 behavior 注入，**前端契约测试迁移与变异评分放 Next**（路线图 :108、:123）。
3. **不引用 t3 抽查判 FAIL 的前端测试计数旧口径**：该口径不可复现（机会报告 attempt5 实测为 295 测试文件 / 205 `readFileSync` / 179 `toContain`，:281；路线图 :7、:225 已证伪）。本计划全文不使用那组判 FAIL 的数字作为任何判断依据，只采信上述实测值与变异分数口径。

---

## 1. C4 · 管理面后端授权（2 人日，路线图 :106）

### 现状证据（`文件:行号`）

- 前端 admin 守卫是唯一边界：`oa4rust/frontend/apps/desktop/src/main.ts:247-259`，其中 `:256` 判断 `to.path.startsWith('/admin')`、`:258` `roles.some(role => role.toLowerCase() === 'admin')`、`:259` 非 admin 重定向 WorkbenchToday；日志页路由 `/admin/log-viewer` 在 `main.ts:230`。
- 后端 `/log/list` 注册：`oa4rust/backend/crates/cms_assemble_control/src/routes.rs:484` `.route("/log/list", get(log_list))`，旁支家族 `:485-488`（`/log/list/app|category|document|level`）。
- handler 无 admin 检查：`oa4rust/backend/crates/cms_assemble_control/src/lib.rs:6185-6187`，`pub async fn log_list(pool: Extension<Pool>)` 直接 `list_from_table_filtered_legacy(&pool, "x_cms_log", "", &[])`，无角色参数、无 `is_admin`。
- 授权注册表把 `/cms` 归为 Authenticated：`oa4rust/backend/crates/shared/src/middleware/rbac.rs:259` `register_prefix("/cms", PermissionLevel::Authenticated)`；未命中路径兜底 `Authenticated` 于 `rbac.rs:482-484`。
- `requires_admin` 只覆盖写操作：`oa4rust/backend/crates/shared/src/middleware/security.rs:177-197`，`:178` 仅 `POST|PUT|DELETE` 进入判断，`:194-196` 其他方法（含 `GET`）直接 `return false`——`/log/list` 是 GET，故永不触发 admin。
- 前端合法调用方：`oa4rust/frontend/apps/desktop/src/views/LogViewerApp.vue:110` `const listEp = '/log/list'`（门面直连）。
- 现有测试基建可复用：`oa4rust/backend/crates/cms_assemble_control/src/tests_u3.rs:344-373` 的 `call(method, uri, body, sess)` 可注入 `Session`；`:1271-1300` 已有「x_cms_log 写→/log/list 读」闭环测试。生成测试 `tests_generated.rs:3643-3663` 的 `test_log_list` 只断言路由已注册，不验鉴权。

### 起步动作（顺序不可颠倒）

1. **先写前后端路由对照测试，确认合法调用方清单**：新增测试枚举前端所有 `/admin/*` 路由（权威表 `main.ts:210/:216/:222/:230`）所调后端端点，断言每个都要求 `Admin`；同时列出当前 `/log/list` 的合法调用方（已知 `LogViewerApp.vue:110`），确认运维只读账号是否属于合法方（机会报告 :95「监控账号未必是 admin」，需区分「运维只读」与「业务 admin」）。
2. **确认清单后再上后端 `Admin`**：在 `rbac.rs` 为 `/log/*` 家族（`routes.rs:484-488`）显式 `register_prefix("/log", PermissionLevel::Admin)`；保留 revert。
3. 前端 `main.ts:256-259` 守卫降级为 UX，不再是安全边界。

### 验证命令

- 对照测试：`cd oa4rust/backend && cargo test -p cms_assemble_control --lib log_list -- --nocapture`（新增的鉴权用例；现有 `tests_u3.rs:1271` 闭环需带库，CI 建库见 `.github/workflows/oa4rust-ci.yml:204-208`）。
- 全量后端门禁：`cargo test --workspace --lib --no-fail-fast`（`oa4rust/backend/README.md:21`、`.github/workflows/oa4rust-ci.yml:139`）。
- 前端类型/单测（仅在改到前端时）：在 `oa4rust/` 运行 `pnpm test && pnpm typecheck`（`oa4rust/README.md:19-21`）。

### 回滚方案

- 单个 revert commit 移除 `rbac.rs` 的 `/log` Admin 注册即可恢复（路线图 :211「保留 revert」）。对照测试可保留（它描述期望态），如误伤则同步修正调用方清单而非放宽到 Authenticated。

### 人日

- **2 人日**（路线图 :106）：对照测试 ~0.5、调用方清单确认 ~0.5、后端守卫 + 验证 ~1。

---

## 2. C5 · 错误吞噬改 Fail loud（1 人日，路线图 :107）

### 现状证据（`文件:行号`）

- **本次仅改两处**，均在 `oa4rust/backend/crates/process_surface/src/lib.rs` 的 `list_ids`（`:17-56`）：
  - `:21` 池获取失败 → `return Json(ActionResult::legacy_success(Value::Array(vec![]), 0, 0))`
  - `:34` SQL `query` 失败 → 同上返空数组
  - 正常返回在 `:55`，SQL 见 `:26-29`。
- 路由入口：`oa4rust/backend/crates/process_surface/src/routes.rs:9` `/process/list/ids` → `list_ids`。
- 全仓规模：实测 `legacy_success` **619 处**；`process_surface` 内 **6 处**（`:21/:34/:55/:126/:136/:171`），其中 `:55/:171` 是正常成功信封、`:126/:136`（`record_list` 失败分支）与 `:65`（`get_by_flag` 池失败返 mock）**本次均不动**——严格只改 `:21` 与 `:34`。
- 正确写法已存在：`AppError::internal_with_source` 定义 `oa4rust/backend/crates/shared/src/error.rs:104-113`，错误枚举 `InternalWithSource` 在 `:65-66`，全仓已用 **2718 处**（本轮实测，如 `attendance/src/lib.rs:72`）；其 500 映射与不泄内部信息有测试 `error.rs:342-343`。
- 现有测试缺口：`oa4rust/backend/crates/process_surface/src/tests.rs` 仅 4 个 mock 信封测试（`:6-52`），无失败池/失败 SQL 用例，故改后需补。

### 改动点

1. `lib.rs:21` 与 `:34` 两处 `legacy_success(空数组)` 改为返回 `Err(AppError::internal_with_source(concat!(file!(), ":", line!()), e))`，`list_ids` 返回类型相应从 `Json<ActionResult<Value>>`（:17）改为 `Result<Json<ActionResult<Value>>, AppError>`（与 cms handler `log_list` 的 `Result` 形态 `cms_assemble_control/src/lib.rs:6185` 一致）。
2. 补两类失败用例（复用 `shared::testing::test_pool()` 的失败池变体或注入坏池）：断言 `:21`、`:34` 命中后响应为 5xx 而非 200 空数组。
3. 加一条静态门禁（可选，棘轮基线）：`legacy_success` 不得出现在 `Err(_)` / 池失败分支，先做基线不阻塞（机会报告 :73）。

### 验证命令

- 定向：`cd oa4rust/backend && cargo test -p process_surface --lib -- --nocapture`
- 全量：`cargo test --workspace --lib --no-fail-fast`（`oa4rust/backend/README.md:21`）；`cargo check --workspace --locked`（同 :21）。
- 前端错误态确认（不改码，只人工核对存在性）：`LogViewerApp.vue` 已有错误态组件则无需改（机会报告 :75「现有错误态组件应已覆盖」）。

### 回滚方案与灰度（写入风险，路线图 :210）

- **只在 `process_surface` 单 crate 灰度这两处**，其余 617 处不在本次范围；上线后**观察 1 个迭代的 5xx 比率与空列表比例**；保留**一行 revert commit**。
- 风险：依赖「失败返空、下游继续」的调用方会从静默空列表变显式错误，可能链路断裂——灰度期内重点观察 `/process/list/ids`（`routes.rs:9`）调用方；一旦 5xx 异常升高立即 revert。

### 人日

- **1 人日**（路线图 :107）：两处改动 ~0.3、失败用例 ~0.5、灰度观察配置 ~0.2。

---

## 3. C1 · 测试/门禁说真话——最小切片（≤3 人日，路线图 :108）

### 现状证据（`文件:行号`）

- 手工行为测试文件：`oa4rust/backend/crates/parity/src/behavior_tests.rs` 共 **559 行**，含 **45 条** `parity_test!`（本轮实测）：`route_exists` 18、`list_returns_array` 26、`login_returns_token` 1（与机会报告 :291 一致）。文件头 :4-7 自述「手工维护、非生成物」。
- 该文件经 `oa4rust/backend/crates/parity/src/lib.rs:303-315` 的 `mod behavior_tests` + `include!` 编入测试。
- 生成器无 behavior 注入：`oa4rust/backend/scripts/generate_parity_tests.py` 共 545 行，输出路径写死 `:52`（`OUTPUT_PATH = .../generated_tests.rs`），当前不读 behavior spec。
- 生成物空转：实测 `generated_tests.rs` **61,940 行**中 `behavior:` 出现 **0 次**；生成物头 `lib.rs:292` 标 `AUTO-GENERATED — DO NOT EDIT`。
- 行为分支骨架已存在但弱：`parity/src/lib.rs:104-148`，`login_returns_token` :106-120、`list_returns_array` :121-145（`:136-144` 允许「array 或 object」，几乎不会失败）、`route_exists` :146 空操作。
- 其余门禁背景（本次不动）：`// SKIPPED:` 占位实测 **766 处 / 34 文件**；parity 只断言非 404（`lib.rs:6-8`、`:97-102`）。这些属 Next，不在本切片。

### 改动点（仅后端 45 条接生成器 behavior 注入）

1. 新建 `oa4rust/backend/crates/parity/src/behavior_specs.rs`：一张 `route → BehaviorSpec` 注册表，作为 45 条行为的唯一真相（机会报告 :301，Next 扩面复用）。
2. 改 `generate_parity_tests.py:52` 输出逻辑：读取 spec，对命中路由生成带 `behavior:` 的宏形式；未命中仍走 `route_exists`，保证零回归（:302）。
3. 加严 `parity/src/lib.rs:121-145` 的 `list_returns_array`：把 `array 或 object 都放行` 收紧为「array 或 `{ total, list:[] }` 形状」，让断言会失败（机会报告 :312）。
4. 以现有 45 条 `behavior_tests.rs` 为试点底稿逐条加严（:303），重新生成 `generated_tests.rs`（不手改）。
5. 每条记录一条「故意改坏能变红」的变异（:312）；本次**不做变异评分全量统计、不做前端 205 个读源码测试迁移**（放 Next，路线图 :123、硬约束 §0.3）。
6. **2026-12-14 语义纠偏（CI 红灯驱动）**：CI `integration-tests` job 首次跑加严断言即 4 red——`calendar_list_my` 返回 `{follow_calendars, my_calendars, unit_calendars}`、`status_list` 返回 `{active, deleted, total}`，二者是**聚合对象端点**，被原始 45 条清单误标为 `list_returns_array`。修正不是放宽断言，而是新增第四类契约 `object_returns_nonempty`（200 + `data` 为非空 JSON 对象；空对象/数组/标量/错误码全部变红，`lib.rs::behavior_assertion_tests` 的 O1/O2 变异用例证明），两条 spec 及对应手工/生成用例改挂此契约。分类计数从 `route_exists 18 / list 26 / token 1` 变为 `18 / 24 / 1 / object 2`；生成器读 spec 重新生成，生成物 diff 仅此两行。此纠偏保留「加严会失败」的初衷，同时不再把真实对象响应判为缺陷。

### 验证命令

- 定向：`cd oa4rust/backend && cargo test -p parity --lib`（`.github/workflows/oa4rust-ci.yml:210`；注意该 job 先建库 `:204-208`，`test_pool()` 硬编码 localhost:5432，见 `:202`）。
- 生成一致性：重跑 `python scripts/generate_parity_tests.py`（脚本路径 `generate_parity_tests.py:49-52`），确认 `generated_tests.rs` diff 仅来自 spec 命中项、无手改。
- 真覆盖抽检：抽 50 条改坏 handler 返回体，统计变红率（机会报告 :317；试点目标 ≥60% 属 Next 度量，见 :315）。

### 回滚方案（路线图 :214）

- **只增断言不改生产代码**；若动了生成器则保留原 `generated_tests.rs` diff 便于整体 revert（:214）。45 条加严断言可逐条回退，不影响路由注册底线（L0 2811 条保留，机会报告 :307）。

### 人日

- **≤3 人日**（路线图 :108）：spec 框架 ~0.5、生成器接入 ~1、45 条加严 + 变异记录 ~1、验证 ~0.5。（机会报告 :319 估「生成器 + spec + 50 试点 3–5 人日」；本切片用现有 45 条为池、范围更小，按路线图 ≤3 计。）

---

## 4. 三项依赖顺序与边界

- 顺序：三项互不依赖、可并行三 PR；唯一硬依赖是 **C1 首批行为断言须先于 C2/C3 任何 oa4rust 重构落地**（路线图 :108/:116/:136）。C4、C5 与 C1 无依赖（路线图 :116「1/2/4/5/6/9 互相独立可并行」）。
- Now 边界：前端契约测试迁移（机会报告 :321-335，205 个读源码测试）、变异评分试点 ≥60%/全量 ≥80%（:315）、Top200 人工 spec（:309/:319）均属 Next，不进本计划。

---

## 5. 证据来源

- 路线图：`docs/work/cross/research/2026-12-14-next-evolution/09-roadmap-final.md`（§0 :15-17；§4 Now :104-108、依赖 :116；§7 :208-219、C5 :210/C4 :211/C1 :214；§8 :225）。
- 机会报告：`docs/work/cross/research/2026-12-14-next-evolution/03-oa4rust-opportunities.md`（#5 :69-77、#7 :89-97、#17 :201-209；attempt5 深化 :281/:291/:301/:303/:312/:315/:319/:321-335）。
- 源码实测：`process_surface/src/lib.rs:21/:34`（C5 两处）、`:55/:126/:136/:171`（不动）；`routes.rs:9`；`tests.rs:6-52`；`shared/src/error.rs:47/:65-66/:104-113/:342-343`。
- C4 源码：`cms_assemble_control/src/routes.rs:484-488`、`lib.rs:6185-6187`；`shared/middleware/rbac.rs:259/:482-484`；`security.rs:177-197`；`frontend/apps/desktop/src/main.ts:230/:247-259`；`views/LogViewerApp.vue:110`；`tests_u3.rs:344-373/:1271-1300`。
- C1 源码：`parity/src/behavior_tests.rs:4-7`（45 条统计）；`parity/src/lib.rs:104-148/:292/:303-315`；`scripts/generate_parity_tests.py:49-52`；`.github/workflows/oa4rust-ci.yml:201-219`。
- 计数口径（本轮 `Get-ChildItem -Recurse | Select-String` 实测）：`legacy_success` 619、`internal_with_source` 2718、`// SKIPPED:` 766/34 文件、`behavior_tests.rs` 45 条（route_exists 18/list_returns_array 26/login_returns_token 1）、`generated_tests.rs` 61,940 行且 `behavior:` 0 次。
