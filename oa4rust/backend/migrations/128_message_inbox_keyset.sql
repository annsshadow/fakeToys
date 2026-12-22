-- 消息收件箱 keyset 游标复合排序索引（t96）
--
-- 收件箱按 create_time DESC, id DESC 排序并以末行 id 作游标续页；
-- 复合表达式索引与 ORDER BY / keyset 谓词同形，避免顶部插入新消息时 offset 跳条。

CREATE INDEX IF NOT EXISTS idx_x_message_inbox_keyset
    ON x_message (COALESCE(create_time, '') DESC, COALESCE(id, '') DESC)
    WHERE deleted_at IS NULL;
