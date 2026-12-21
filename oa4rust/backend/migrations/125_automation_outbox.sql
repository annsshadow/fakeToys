-- 审批自动化地基：事务性 outbox（t969，设计见 docs/work/oa4rust/notes/2026-12-21-t954-approval-automation-design.md）
--
-- 只在业务事务内入队（enqueue_automation_event），由后续 worker 投递；
-- 本迁移不接路由、不发网络请求。
CREATE TABLE IF NOT EXISTS x_automation_outbox (
    id              BIGSERIAL PRIMARY KEY,
    rule_id         TEXT        NOT NULL,
    event_type      TEXT        NOT NULL,
    -- 幂等键：automation:<rule>:<event>:<task_id>
    event_key       TEXT        NOT NULL UNIQUE,
    payload         JSONB       NOT NULL DEFAULT '{}'::jsonb,
    status          TEXT        NOT NULL DEFAULT 'pending',
    attempts        INTEGER     NOT NULL DEFAULT 0,
    next_attempt_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    lease_until     TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT x_automation_outbox_status_chk
        CHECK (status IN ('pending', 'delivered', 'failed'))
);

-- worker 认领路径：按状态 + 下次尝试时间取行。
CREATE INDEX IF NOT EXISTS idx_automation_outbox_claim
    ON x_automation_outbox (status, next_attempt_at);
