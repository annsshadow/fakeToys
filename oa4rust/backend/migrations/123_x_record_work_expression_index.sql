-- 123_x_record_work_expression_index.sql
-- x_record 的 work 维度表达式索引（只加索引，不改任何查询语义）。
--
-- 查询与调用点：processplatform_assemble_surface/src/worklog.rs 的 worklog 列表
--   ... FROM x_record r ... WHERE rec.xwork = $1 ...
--   rec.xwork = COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), ''))
-- 子查询会被 PG 展平，外层谓词直接落在该表达式上；work_id 与 work 都不是稳定真源
-- （历史行有的只有 work），所以现有 (work_id) / (work_id, record_type) 索引服务不了它。
--
-- 实测（一次性 PG，x_record 5 万行，EXPLAIN (ANALYZE, BUFFERS, COSTS OFF)）：
--   查询（真实 worklog SQL，3 轮中位）：8.74 ms -> 0.78 ms（约 11 倍）；
--   写入（批量 1 万行 INSERT，3 轮中位）：61.7 ms -> 107.6 ms（+45.9 ms / 万行 ≈ +4.6 µs 每行）；
--   索引体积：3.1 MB / 5 万行（堆表 4 MB），约 62 MB / 100 万行。
-- 判据：一次查询省 7.96 ms ≈ 省回 1 730 次插入的维护代价，读多写少的 worklog 面净收益为正。
CREATE INDEX IF NOT EXISTS idx_x_record_work_expr
  ON x_record ((COALESCE(NULLIF(TRIM(work_id), ''), NULLIF(TRIM(work), ''))), create_time DESC);
