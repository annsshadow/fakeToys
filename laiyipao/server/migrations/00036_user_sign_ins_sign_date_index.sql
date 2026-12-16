-- 00036_user_sign_ins_sign_date_index.sql — 看板「今日签到」计数的 sign_date 索引
--
-- # 问题
--
-- 数据看板的计数段（internal/service/stats.go 的 "dashboard counters"）：
--
--   SELECT COUNT(*) FROM user_sign_ins
--   WHERE sign_date = (now() AT TIME ZONE 'Asia/Shanghai')::date
--
-- user_sign_ins 的主键是 (user_id, sign_date)：前导列是 user_id，
-- 按 sign_date 过滤用不上它，只能全表 Seq Scan。签到表随「玩家数 × 天数」
-- 增长且只增不删，看板每轮刷新（缓存 30s）都要扫一遍全表。
--
-- # 修法
--
-- 建 (sign_date) 单列索引：等值条件走 Index Cond，代价从 O(全表)
-- 降到 O(当天签到数)。玩家侧按 user_id 查签到的路径仍走主键，不受影响。
--
-- # 为什么不用 CONCURRENTLY
--
-- 本仓库的迁移在单事务里跑（见 store.go 的 goose.NewProvider），
-- CREATE INDEX CONCURRENTLY 不能进事务块。
--
-- # 回滚
--
-- 下行用 goose 的 Down 段 DROP INDEX。

-- +goose Up
CREATE INDEX idx_user_sign_ins_sign_date ON user_sign_ins (sign_date);

-- +goose Down
DROP INDEX IF EXISTS idx_user_sign_ins_sign_date;
