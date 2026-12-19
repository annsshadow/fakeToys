# 索引回归验证：121/122 之后代表性查询的 plan 只变好不变坏

- 日期：2026-12-20（工作树取证时间 2026-12-19）
- 任务：t611
- 结论：**无回归**。7 条代表性查询里，唯一的实质性变化是维护扫描 **−62.1%**；其余持平（含一条先前单跑看似 +10.3% 的噪声）。

## 1. 方法

1. 一次性 PG（postgres:16-alpine，端口 55480，用完已删）+ 全部迁移（124 条）。
2. 造数：`x_work` 3 000、`x_task` 30 000（active 2% / completed 84% 等真实分布）、
   `x_record` 50 000、`x_read` 5 000、`x_org_unit` 500；`ANALYZE`。
3. 从源码**抽查询原文**（脚本按标记取 Rust 字符串字面量、反转义、代入 `$n` 字面量），共 7 条：
   - Q1 待我处理分页（`surface/src/task.rs:303-321`）
   - Q2 维护扫描（`service_processing/src/lib.rs:2413`）
   - Q3 worklog（`surface/src/worklog.rs`，真实长 SQL）
   - Q4 任务详情（`service_processing/src/lib.rs` `FROM x_task WHERE id = $1`）
   - Q5 work 详情（同上 `FROM x_work WHERE id = $1`）
   - Q6 已读列表（`surface/src/read.rs:277`）
   - Q7 部门树首页（`organization_assemble_control/src/lib.rs:135`）
4. 每个连接固定 `SET max_parallel_workers_per_gather = 0`，每条 `EXPLAIN (ANALYZE, BUFFERS, COSTS OFF)`。
5. 两态：先 `DROP INDEX idx_x_task_person_create_time, idx_x_task_task_status_start_time`（基线），
   再原样 `CREATE`（加索引后），各跑 6 轮，取**后 5 轮中位数**（首轮是冷缓存）。

## 2. 结论表（5 轮中位数）

| 查询 | 基线（ms / buffers） | 加索引后（ms / buffers） | 时间差 | buffers 差 | 判定 |
|---|--:|--:|--:|--:|---|
| Q1 待我处理分页 | 0.397 / 11 | 0.380 / 11 | −4.3% | 0% | 持平 |
| Q2 维护扫描 | 2.625 / 1529 | 0.996 / 1501 | **−62.1%** | −1.8% | **变好** |
| Q3 worklog | 8.976 / 637 | 8.759 / 637 | −2.4% | 0% | 持平 |
| Q4 任务详情 | 0.068 / 5 | 0.061 / 5 | −10.3% | 0% | 持平（噪声级，绝对差 7µs） |
| Q5 work 详情 | 0.028 / 3 | 0.027 / 3 | −3.6% | 0% | 持平 |
| Q6 已读列表 | 0.694 / 84 | 0.700 / 84 | +0.9% | 0% | 持平 |
| Q7 部门树首页 | 0.108 / 9 | 0.095 / 9 | −12.0% | 0% | 持平（噪声级） |

判据（>10% 变差）：**没有一条命中**。

## 3. 一条噪声的处理过程（如实记）

首轮单跑时 Q3 显示 `8.663 ms → 9.557 ms（+10.3%）`，刚好过阈值。按任务要求查明原因：

- 两态 EXPLAIN 的 **plan 节点逐行相同**（同样的 `Seq Scan on x_record r` + 两层 `Nested Loop Left Join`，
  `Buffers: shared hit=637` 完全相同）；
- 5 轮中位数后为 `8.976 → 8.759（−2.4%）`。

结论：是单次运行方差，不是 planner 选错。Q4/Q7 的「变好」同样是亚 0.1ms 的噪声，只记持平不记收益。

## 4. 结论

- 121/122 两个索引对代表性查询**只变好不变坏**：唯一实质收益是维护扫描（Q2）−62.1%。
- 没有需要调整索引列顺序/部分条件/删除的候选。
- 建议：部署时在大量数据变更后照常 `ANALYZE`（本实验每轮都先 ANALYZE），否则选择性估计可能滞后。

## 5. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `python scripts/check_migration_order.py` | 0 |
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 6. 限制

- 合成数据（非生产量级）；Q3 这类大查询受 x_record 行数与分布影响。
- 没有测并行计划（刻意 `max_parallel_workers_per_gather=0`）；生产上并行 worker 数可能改变选择。
- 只验证了 121/122 两个新索引，没有逐条枚举其它索引的回归。
