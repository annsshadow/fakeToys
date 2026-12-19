# x_record 表达式索引：净收益测量与决策（已写迁移 123）

- 日期：2026-12-20（工作树取证时间 2026-12-19）
- 任务：t613（接 t602 的「可行但只报」）
- 决策：**有净收益 → 已写 `migrations/123_x_record_work_expression_index.sql`（+ `_rollback.sql`）**

## 1. 方法（一次性 PG 55481，用完已删）

1. 全部迁移（含 121/122）+ `x_record` 5 万行（`work_id` 与 `work` 混合：2/3 行只有 `work_id`，1/3 行只有 `work`）+ `ANALYZE`。
2. 查询 = **真实 worklog SQL**（`processplatform_assemble_surface/src/worklog.rs` 的字面量，`$1` 代入 `'rw-7'`），
   `EXPLAIN (ANALYZE, BUFFERS, COSTS OFF)` 跑 3 轮取中位；两态都固定
   `SET max_parallel_workers_per_gather = 0`。
3. 写入 = 批量 `INSERT ... SELECT generate_series(1,10000)` 的 `EXPLAIN (ANALYZE)` 3 轮中位；
   每轮插完按前缀 `DELETE`，两态都从同样的 5 万行起点测（索引态的前缀不同，互不干扰）。
4. 两态：现状 vs `CREATE INDEX idx_x_record_work_expr ON x_record ((COALESCE(NULLIF(TRIM(work_id),''), NULLIF(TRIM(work),''))), create_time DESC)`。

## 2. 数字

| 指标 | 现状 | 加表达式索引 | 差 |
|---|--:|--:|--:|
| worklog 查询（中位） | 8.74 ms | **0.78 ms** | **−7.96 ms（约 11 倍）** |
| 批量插入 1 万行（中位） | 61.7 ms | 107.6 ms | +45.9 ms ≈ **+4.6 µs/行**（+74%） |
| 索引体积（5 万行） | — | 3.1 MB（堆表 4 MB） | ≈ 62 MB / 100 万行 |

## 3. 判据与决策

- 一次 worklog 查询省 **7.96 ms**，约等于 **1 730 次**插入的额外维护代价（7.96 ms ÷ 4.6 µs）。
  换言之：只要两次查询之间插入少于 1730 条审计记录，净收益为正。worklog 是详情页读路径、
  x_record 是逐动作追加，实际远达不到这个比。
- 写放大（+74%）与索引体积是真实代价，已在迁移注释里写明；若将来 x_record 写入成为瓶颈，
  应优先考虑 §4 的长期方案而不是删索引。
- **决策：实施**。迁移 123 已在一次性 PG 上应用并验证：
  `CREATE INDEX idx_x_record_work_expr ON public.x_record USING btree (COALESCE(NULLIF(TRIM(BOTH FROM work_id), ''::text), NULLIF(TRIM(BOTH FROM work), ''::text)), create_time DESC)`；
  `check_migration_order.py` → 0（正向 125 / 回滚 110（配对 110，仅正向 15，仅回滚 0））。

## 4. 长期方案（需改语义，本轮只建议）

1. **查询直接按 `work_id` 过滤**：`WHERE work_id = $1 OR (work_id IS NULL AND work = $1)` —— 可走现有
   `(work_id)` / `(work_id, record_type)`，不需要新索引；代价是改查询谓词（语义等价但形态变化）。
2. **写入时归一**：审计写入统一把 work 落到 `work_id`（`work` 只作历史兼容），从根上消除表达式；
   需要回填历史行 + 改所有写入点。
3. 两者任一落地后，本表达式索引可删除（回滚文件已备好）。

## 5. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `python scripts/check_migration_order.py` | 0 |
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 6. 限制

- 5 万行合成数据；生产 x_record 更大，查询收益更明显、写代价与索引体积同样更大。
- 写入代价只测了 INSERT（未测 UPDATE/DELETE 维护代价）；没有测并行计划。
- 索引态与基线态的插桩都先 `ANALYZE`；真实部署建议大批数据变更后照常 ANALYZE。
