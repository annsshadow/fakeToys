-- 回滚 125：删除自动化 outbox（t969）
DROP INDEX IF EXISTS idx_automation_outbox_claim;
DROP TABLE IF EXISTS x_automation_outbox;
