-- 回滚 128：移除收件箱 keyset 复合排序索引（t96）
DROP INDEX IF EXISTS idx_x_message_inbox_keyset;
