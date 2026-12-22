-- 00042_users_search_trigram_index.sql — 后台玩家搜索的 trigram + 表达式索引
--
-- # 问题
--
-- 后台玩家列表 / 导出按关键词搜索用的是**一条 OR**：
--
--   WHERE ($1 = '' OR u.nickname ILIKE $2 ESCAPE '\'::char OR u.id::text = $1)
--   pattern = "%" + escaped + "%"
--
-- 位置：internal/service/stats.go:531（AdminListUsers）、:685（AdminExportUsers）。
--
-- # 为什么必须建两个索引（关键：只建一个无效）
--
-- PG16 实测（1 万行 users）：
--
--   * 只建 nickname 的 trigram 索引 → 真实 OR 查询**仍然 Seq Scan**
--     （cost=313）：OR 里 `u.id::text = $1` 那一支没有可用索引，
--     优化器无法只对 nickname 一支用 GIN，整条谓词退化为全表 Filter。
--   * 两个索引都建 → BitmapOr 组合两路，nickname 走 GIN trigram、
--     id::text 走 btree 表达式索引：
--       BitmapOr (cost=35.02)
--         -> Bitmap Index Scan on idx_users_nickname_trgm  (cost=30.68)
--         -> Bitmap Index Scan on idx_users_id_text        (cost=4.29)
--     cost 由 313 降到 152（约 2 倍）；纯数字关键词更明显（313 → 24）。
--
-- 所以 `idx_users_id_text` 不是"顺手加的"：缺了它，nickname 索引在真实
-- 查询形状下完全用不上，这个优化就是假的。`admin_users_search_index_test.go`
-- 用 EXPLAIN 钉住两路都必须命中，避免只加一半。
--
-- # 修法
--
--   CREATE EXTENSION IF NOT EXISTS pg_trgm;
--   CREATE INDEX idx_users_nickname_trgm ON users USING gin (nickname gin_trgm_ops);
--   CREATE INDEX idx_users_id_text ON users ((id::text));
--
-- GIN 是候选集 + Recheck，`ILIKE` 语义精确不变（含 ESCAPE 转义、大小写不敏感）；
-- btree 表达式索引对 `id::text = $1` 是精确匹配。不改查询 SQL —— 返回集合与
-- 顺序不变。
--
-- # 为什么不用 CONCURRENTLY
--
-- 本仓库迁移在单事务里跑（见 store.go 的 goose.NewProvider），
-- CREATE INDEX CONCURRENTLY 不能进事务块。
--
-- # 1 字符关键词的边界
--
-- 单字符关键词的 trigram 无法缩小候选集，会退回近似全扫。
-- 这是 trigram 的固有边界，不影响正确性；保留既有上限（导出 10 万行兜底）。
--
-- # 回滚
--
-- 下行只 DROP 两个索引，保留 pg_trgm 扩展（扩展创建幂等且卸载会连带删掉
-- 其它可能依赖它的对象，仓库惯例是不在 Down 里 DROP EXTENSION）。
-- 重复 Up 用 IF NOT EXISTS 幂等。

-- +goose Up
CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE INDEX IF NOT EXISTS idx_users_nickname_trgm
    ON users USING gin (nickname gin_trgm_ops);
CREATE INDEX IF NOT EXISTS idx_users_id_text
    ON users ((id::text));

-- +goose Down
DROP INDEX IF EXISTS idx_users_id_text;
DROP INDEX IF EXISTS idx_users_nickname_trgm;
