# R648c job_v2_view 身份盲读甄别（验证型 / 零源码改）

- 轮次：R648c（t362）  判级：**P2**（独立三分，见下）  类型：验证型甄别，零源码改、零测试入库
- 审计对象：`processplatform_service_processing::u2::job_v2_view`（只读，未修改）
- 生产影响面：任一已登录会话，只要把 URL 中的 `person` 段改成他人标识，即可读取该人 job 任务视图（title / activity / activity_token / person / task_status）。

## 1. 缺陷锚点（逐行核实）

- `src/u2.rs:986-1000`：`pub async fn job_v2_view(pool: Extension<Pool>, Path((job, person)): Path<(String, String)>) -> H`，**无 Session 参数**；`client.query("SELECT id, title, activity, activity_token, person, task_status FROM x_task WHERE work = $1 AND (person = $2 OR $2 = '')", &[&job, &person])`；`:999` 回传 `{"job":job,"person":person,"count":tasks.len,"taskList":tasks}`。`person` 完全由路径控制，无任何会话归属校验。
- `src/routes.rs:157`：`/api/processplatform/service/processing/job/v2/{job}/person/{person}/view` → `get(u2::job_v2_view)`，路由真注册。
- 兄弟正确门 `src/lib.rs:415-419` `u4_session`、`424-437` `u4_require_actor`、`444-468` `u4_require_work_owner`：同 crate 引擎运行面写端点系统性取 Session + `require_owner`；空归属仅 admin（fail-closed）。全 crate 加门，唯此读端点漏。
- 前端真实调用：`ProcessTaskCenterApp.vue:528` 在 `loadEngineMore()` 内 `api.get(...job/v2/${id}/person/${id}/view)`，由 `:25` 引擎扩展按钮触发；编译产物 chunk 中亦见同形状调用。故端点在真实 UI 链路上可达。
- 台账避重：`docs/ops/current-state.md` 对 `job_v2_view` 零命中；`audits/` 下无同主题文档，属首次专项甄别。

## 2. 真测试（独占 scratch PG + axum oneshot，验证缺陷存在）

- 基建：独占 PostgreSQL 容器（端口 <TEST_PORT>，占位口令注入，`DATABASE_URL` 由环境提供；避免与同机其他任务端口冲突）；`shared::migrate::run_migrations` 建表；seed 两条 bob 任务、一条 alice 任务（不同 job）。oneshot 经 `router(pool)` 注入 `Extension(test_session)` 直调真实路由；无会话层臂则不注入。
- 命令：`DATABASE_URL=<TEST_DATABASE_URL> cargo test -p processplatform_service_processing --test r648c_job_v2_view_idor_contract -- --nocapture --test-threads=1`
- 结果：**test result: ok. 1 passed; 0 failed; 0 ignored**；退出码 **0**。测试输出：`R648C five arms OK: cross-person bob task read via alice 200, person is filter key, self 200, anonymous handler 200 (prod 401 out of scope), route reachable, source guard passed`。

| 臂 | 操作 | 实测 | 结论 |
|---|---|---|---|
| ① | alice 会话、路径 person=bob 读 r648c-job | 200，bob 任务 title/activity_token/task_status 全量回显，且不含 alice 任务、不含其他 job 任务 | 跨人盲读坐实；person 为过滤键，work 过滤仍生效 |
| ② | alice 读 person=alice | 200，见自身任务 | 本人视角正常 |
| ③ | 无会话层 oneshot 读 bob | handler 层仍 200 并读到 bob 任务 | 端点层无门；生产全局 auth_middleware 的 401 见 Fail Loud |
| ④ | bob 读 person=bob、job=other | 200，见 other job 下 bob 任务 | oneshot 真调已注册路由 → 可达，SKIPPED 矛盾裁决 |
| ⑤ | 源码守卫 | handler 签名无 Session、SQL 以路径 person 过滤、兄弟门存在 | 与源码逐行一致 |

## 3. SKIPPED 矛盾裁决

- `src/tests_generated.rs:693` 确有 `// SKIPPED: job_v2_view not accessible`；但同段 `:685-706` 把 `job_delete`、`read_delete`、`record_create` 等大量明显可达端点一并标为 `not accessible`，属生成测试工具无法自动构造某些参数形状（本端点需 `Path<(String,String)>` 双参数）的批量跳过，**不是端点不可达的证据**。
- oneshot 臂④ 真调 `router(pool)` 注册的 URL 并得到 200 + 正确 handler 回显，决定性证明端点可达、非死代码。故不降 L1，维持 P2 判级。

## 4. 三分判级（P2，据实不硬凑）

- **不判 P0/P1**：需要有效登录会话（生产经全局认证中间件），纯读、不写库、不改权限、不触发越权操作；危害限于信息回显。
- **不判 P3**：回显含任务标题、`activity_token`、任务状态等内部工作信息；`person` 在同 crate 反复作为归属键（兄弟门作证）；且由真实前端按钮链路可达，非纯前端展示值域错配。
- **维持 P2**：登录用户改路径 `person` 即可读任意人任务视图，真实跨人读越权；无写、需登录，故 P2 而非 P1。

## 5. 行为变化

- 无（本次为零源码改甄别）。缺陷现状记录如上；后续真修复方向：handler 增加 Session 参数，对路径 person 与会话身份做 `require_owner` 门（空/不匹配 fail-closed），对齐同 crate `u4_require_actor`。本轮不实施。

## 6. SHA 与证据口径（据 meta 分列）

- `docSha`：本文档全文 SHA-256；因自引用无法在文内完全自洽，以提交入库后该文件 `ops_stat.revision` 为准。
- `runnerSha`（临时契约，跑完即删，据 meta 分列、不可复算）：`3fe87b72e176def3b9bac44766c8bcb17fb71ce34ebe468e1817bd7d96b354fa`（116 行 / 6813 bytes）。
- 审计对象 `src/u2.rs` sha256（只读未改）：`af5758380778f04db98f63f5c2977dea127bd13291a5451973b6525a0af8d279`。
- 路由证据 `src/routes.rs` sha256（只读未改）：`37939c44a58e038e8fb5369ba1b7aa908546bed70fd0feb259ccca84738467e4`。

## 7. Fail Loud 与诚实披露

- 匿名臂③ 的 200 是 **handler/router oneshot 层**行为；生产全局 `auth_middleware` 是否端到端拦截匿名请求未在本轮验证，不做 401 断言。
- 未运行 GUI/浏览器（环境无 vitest/jsdom），前端可达性依据为源码 `ProcessTaskCenterApp.vue:528` 与编译产物调用链，非 UI 实测。
- 契约与 scratch 库为临时验证资产，跑完删除、不入库；唯一新增文件为本甄别文档。
- 零真值：连接串、口令、端口均以 `<TEST_*>` 占位，未落真实域名/IP/口令。
