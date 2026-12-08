# x_task 投影三列补写方案（增补 · 供审核）

- 任务：t5（后端 x_task 三列写入补全方案）
- 日期：2026-12-08
- 状态：方案，待用户审核。审核通过后才进入实施 → 部署测试服 → 独立审计。
- 关联：t2 核查结论（投影字段未生效到 UI，三重叠加）；迁移 119（三列已就位）。
- 真值约束：本文不写任何密钥 / 真实域名 / IP / 个人路径；配置走环境变量与占位符。

> 路径基准：下文 `lib.rs`、`u2.rs` 均指 `oa4rust/backend/crates/processplatform_service_processing/src/` 下同名文件；
> 投影文件指 `oa4rust/backend/crates/processplatform_assemble_surface/src/lib.rs`；迁移指 `oa4rust/backend/migrations/`。

## 0. 一句话结论
投影 SELECT 与迁移列都已就绪，唯一缺口是 processplatform_service_processing 中 **7 处生产 x_task INSERT** 未写
`application_name / activity_name / due_time`。补齐这 7 处即可让 `applicationName / activityName` 对新建任务真实非空；
`due_time` 无可靠业务来源，**保持 NULL 并沿用投影现有 fallback，不伪造**。不改端点签名、不改响应结构、不需要新迁移。

## 1. 背景与根因（来自 t2 核查）
截图仍大量显示 `startprobe-w-…` 原始 ID。t2 判定为三重叠加：

1. **写入缺口**：processplatform_service_processing 的 8 处 x_task INSERT 均未写三列，列恒为 NULL。
2. **前端缺口**：`WorkbenchTodo.vue:6` 写死「数据源暂不提供应用名/活动名/截止时间」，且全前端对
   `applicationName/activityName/dueTime/taskStatus/jobId/currentNode` grep 0 命中 —— 前端不消费这些字段（属前端任务）。
3. **数据性质**：消息接口中的 test 内容为 `migrations/055_seed_message_test_data.sql` 的种子数据，非真实业务数据。

本方案只解决第 1 项后端写入缺口；第 2 项由前端任务解决，第 3 项属数据治理，不在本方案范围。

## 2. x_task INSERT 全量清单（8 处，含 1 处测试夹具）

| # | 位置 | 场景 | application 来源 | activity_name 来源 | due_time | 生产? |
|---|------|------|------------------|--------------------|----------|-------|
| 1 | `lib.rs:245` | `execute_process` | 需补查 `x_work.application` 或 `x_work.process → x_process_definition.name` | 上下文仅 `activity='start'`，无业务名 → 留空靠 fallback | NULL | 是 |
| 2 | `lib.rs:1311` | `replace_task` | 旧行三列多为 NULL，继承无效 → fallback 到 x_work / 定义 | 继承旧 `activity`（技术标识）→ 留空靠 fallback | NULL | 是 |
| 3 | `lib.rs:1516` | split | 前置 `SELECT id,title,process,application,work_status FROM x_work` 已有 → `row.get("application")` 直接取 | `activity='default'` → 留空靠 fallback | NULL | 是 |
| 4 | `lib.rs:3600` | Start Event | 需补查 x_work.application | `activity='start'` → 留空 | NULL | 是 |
| 5 | `lib.rs:4181` | fork | 需查 `work_id → x_work.application` | `to_activity` 是技术标识，不作业务名 → 留空 | NULL | 是 |
| 6 | `u2.rs:2263` | `work_start` | `x_work.application` 在 `u2.rs:2255` 硬写空串 → **必须经 `x_work.process → x_process_definition.name`** | `activity='start'` → 留空 | NULL | 是 |
| 7 | `u2.rs:2602` | manual 批量 | 前置 `SELECT id,title,creator FROM x_work` → 补查 application | `activity='manual'` → 留空 | NULL | 是 |
| 8 | `u2.rs:2945` | 测试夹具 `run_log_long_detained_at` | — | — | — | 否（`#[cfg(test)]`，不补） |

> 全量核查口径：`grep 'INSERT INTO x_task'` 命中 8 处；`u2.rs:2945` 为 `#[cfg(test)]`，其余 7 处为生产路径。

## 3. 三列值来源与 fallback 规则

### 3.1 application_name（应用 / 业务名）
优先级：
1. `x_work.application`（非空时）——列定义见 `migrations/020_create_processplatform_tables.sql:8`；
   `lib.rs:166 create_process` 由 `req.category` 写入，`lib.rs:873 split` 继承父 work。
2. `x_work.process` 关联 `x_process_definition.name` —— `u2.rs:2255` 把 application 硬写空串，但 process 存的是定义 id，
   可 `SELECT name FROM x_process_definition WHERE id = $1`（`lib.rs:1088`、`lib.rs:3146` 已有同款读取）。
3. 以上皆空 → 写 NULL / 空，投影层已有 `pp_c_work.xapplicationName` fallback。

> 关键：`application_name` 不能只依赖 `x_work.application`，否则 u2 发起的工作永远为空；必须带第 2 级关联。

### 3.2 activity_name（节点业务名）
- `shared/src/process_definition.rs:108` 的 `FirstManualTask.activity_name` 与 `:307` 的解析
  （`activity.name` 为空则回退 `activity.id`）说明系统已有「节点业务名」概念。
- 但 7 处 INSERT 上下文里的 `activity`（`start/default/manual/to_activity`）都是**技术标识**，不能当业务名写入。
- 策略：仅在能解析到过程定义节点 `name` 的路径（如 fork 有 `to_activity` 可查定义）写入业务名；
  其余路径写 NULL，**靠投影 `pp_c_work.xactivityName` fallback**。绝不把技术标识伪装成业务名。

### 3.3 due_time（截止时间）
- 7 处 INSERT 上下文均无真实截止时间字段；`x_task` 自身也没有到期列。
- 策略：**保持 NULL，不伪造**。投影 `assemble_surface/src/lib.rs:16441` 已有 fallback：
  `pp_c_work.xactivityArrivedTime`（按 `xjob = t.work`、`xcreateTime DESC` 取最新一行）。
- 未来若业务要求到期时间，应新增明确来源列并由业务写入，不在本次补写里塞猜测值。

### 3.4 一致性原则
- 三列可空；有可靠来源才写，无来源写 NULL，由投影统一 fallback。
- Rust 内部 snake_case，API 输出 camelCase 由投影别名转换（迁移 119 注释口径）。
- 同一 work 的多个 task 允许 activity_name 不同（不同节点），application_name 应一致（同一应用）。

## 4. 迁移决策
- **不需要新迁移**。迁移 `119_o10_projection_and_new_capabilities.sql` 已用
  `ALTER TABLE x_task ADD COLUMN IF NOT EXISTS application_name / activity_name / due_time`，列可空。
- 存量数据不回填、不伪造（迁移 119 注释原则）：历史行三列保持 NULL，投影返回空字符串，UI 显示「未知」。
- 迁移由 `shared/src/migrate.rs:33-35` 运行时 `read_dir` 加载，`MIGRATIONS_DIR` 可覆盖；119 已随发布到位，本次只改写入代码。

## 5. 影响面与不改动项
- **改动**：仅 `processplatform_service_processing/src/lib.rs` 与 `u2.rs` 的 7 处生产 INSERT
  （加列、补 `row.get` / 查定义、加绑定值）。
- **不改**：
  - 投影 SELECT（`assemble_surface/src/lib.rs:16436-16504`）已就绪，不动。
  - 端点签名与响应结构（camelCase 别名不变）。
  - `task_status` 的分散 UPDATE（`lib.rs:724/754/928/1240/1259/1304/1336/1363/1425/1453/1480/2048/2535` 及 `task_complete` 写 completed）
    —— 与三列无关，不动。
  - 测试夹具 `u2.rs:2945`。
  - 迁移 119 及其 rollback 文件。

## 6. 单测与契约门禁
- 为 7 处路径各加 1 个 `#[tokio::test]`（风格参考 `security_gate_tests.rs`）：建 work + 触发对应 INSERT，
  断言新建 x_task 行 `application_name` 非空（有来源时）、`activity_name` 符合来源规则、`due_time` 为 NULL（无来源不伪造）。
- 静态门禁：新增 / 复用 grep 断言 —— 7 处生产 INSERT 的 SQL 文本均含 `application_name` 与 `activity_name`；
  `u2.rs:2945` 测试夹具豁免。
- 契约门禁：投影端点 `task_list_my_paging` 对新建任务返回的 `applicationName / activityName` 非空；
  `taskStatus / jobId / currentNode` 保持既有结构（前端另案消费）。

## 7. 部署校验与回滚
- 部署：代码随服务发布；确认迁移 119 已执行（`MIGRATIONS_DIR` 指向的目录含 119 文件）。
- 校验（只读，占位符，真值不入库）：
  - `SELECT count(*) FROM x_task WHERE start_time >= now() - interval '1 hour' AND application_name IS NULL AND deleted_at IS NULL;`
    —— 新建任务应接近 0（无来源者除外）。
  - 抽查一条新建任务：`SELECT id, application_name, activity_name, due_time FROM x_task WHERE ...;`，
    确认经投影返回 `applicationName / activityName` 非空。
- 回滚：`git revert` 本次代码提交即可；三列可空，存量 NULL 不受影响；如需彻底移除列，用 119 同编号 rollback 文件（DROP COLUMN IF EXISTS）。

## 8. 三端一致性评估
- 后端投影是 PC / H5 / 移动端共用接口来源，三列写入修复后三端拿到同一份真实字段，无分叉。
- **PC 前端**：`WorkbenchTodo.vue:6` 写死「数据源暂不提供…」且全前端未消费这些字段 —— 后端补写后仍需前端任务接入，否则 UI 不变。
  此项依赖前端任务，需 captain 协调排期。
- **H5 / 移动端**：若使用同一投影端点，字段自动一致；若有独立末端接口，需另案核对是否读取同样字段（本次未发现独立末端投影）。
- 响应结构不变，三端无需改契约。

## 9. 待用户审核确认项
1. 是否同意「`due_time` 不伪造、保持 NULL + fallback」口径（而非猜测一个截止时间）？
2. 是否同意「存量数据不回填」（历史行仍显示「未知」）？
3. 前端消费字段（WorkbenchTodo 等）是否纳入本次一并安排，还是拆为独立前端任务？
4. fork 路径 `to_activity` 是否要查过程定义取节点业务名写入 `activity_name`，还是统一留空靠 fallback？

> 审核通过后，按「实施 → 部署测试服 → 独立审计」推进。
