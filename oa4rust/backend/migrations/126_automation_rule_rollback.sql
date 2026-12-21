-- 回滚 126：删除自动化规则表（t974）
DROP INDEX IF EXISTS idx_automation_rule_event;
DROP TABLE IF EXISTS x_automation_rule;
