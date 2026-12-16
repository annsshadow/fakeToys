-- 00038_expired_token_indexes.sql — 过期登录令牌清理的前导索引
--
-- # 问题
--
-- refresh_tokens / admin_tokens 每次登录或刷新都会插入一行，过期之后
-- 只是再也验证不通过，却没有任何代码删除它们。cmd/prune 现在提供
-- `--expired-tokens` 按 `expires_at < now()` 分批清理；没有索引时每批
-- 子查询都要全表扫描，删除成本随表大小平方增长（越删越慢）。
--
-- # 修法
--
-- 建 (expires_at)：批量删除的 `WHERE expires_at < now() ORDER BY expires_at
-- LIMIT n` 正好沿索引前缀推进，每批线性。迁移在事务里跑，不用 CONCURRENTLY。

-- +goose Up
CREATE INDEX idx_refresh_tokens_expires ON refresh_tokens (expires_at);
CREATE INDEX idx_admin_tokens_expires ON admin_tokens (expires_at);

-- +goose Down
DROP INDEX IF EXISTS idx_admin_tokens_expires;
DROP INDEX IF EXISTS idx_refresh_tokens_expires;
