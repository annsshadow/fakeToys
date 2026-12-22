-- 回滚 127：移除建单幂等键列及唯一索引（t31）
DROP INDEX IF EXISTS uq_x_work_creator_idempotency_key;
ALTER TABLE x_work DROP COLUMN IF EXISTS idempotency_key;
