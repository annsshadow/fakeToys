-- 工作实例建单幂等键（t31）
--
-- startWork 在服务端建单时写入客户端提供的幂等键；同一 creator + 幂等键只建一单，
-- 网络抖动/超时重试返回原单，避免重复审批单。creator 取会话身份（非请求体），
-- 故按 (creator, idempotency_key) 建部分唯一索引：无键的旧流量不受约束。

ALTER TABLE x_work ADD COLUMN IF NOT EXISTS idempotency_key VARCHAR(255);

CREATE UNIQUE INDEX IF NOT EXISTS uq_x_work_creator_idempotency_key
    ON x_work (creator, idempotency_key)
    WHERE idempotency_key IS NOT NULL;
