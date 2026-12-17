-- 00039_client_events_occurred_index.sql — 埋点明细按时间保留的前导索引
--
-- # 问题
--
-- client_events 是埋点明细，只增不减（日汇总 client_events_daily 在写入时
-- 同事务累加，明细本身只用于排查与回溯）。cmd/prune 新增
-- `--client-events-days` 按 occurred_at 分批删除；现有索引只有
-- (occurred_at AT TIME ZONE 'Asia/Shanghai')::date 的表达式索引与
-- (user_id, occurred_at DESC)，没有以 occurred_at 打头的索引，批量删除
-- 每批都要全表扫。
--
-- # 修法
--
-- 建 (occurred_at)：`WHERE occurred_at < $1 ORDER BY occurred_at LIMIT n`
-- 正好沿索引前缀推进，每批线性。迁移在事务里跑，不用 CONCURRENTLY。

-- +goose Up
CREATE INDEX idx_client_events_occurred ON client_events (occurred_at);

-- +goose Down
DROP INDEX IF EXISTS idx_client_events_occurred;
