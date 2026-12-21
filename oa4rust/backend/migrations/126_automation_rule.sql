-- 审批自动化规则表（t974）
--
-- 规则 = 事件类型 → 动作（webhook / message）。本批只接 task.completed 的匹配入队，
-- 不接 ticker、路由与真实网络投递。
CREATE TABLE IF NOT EXISTS x_automation_rule (
    id            BIGSERIAL PRIMARY KEY,
    name          TEXT        NOT NULL UNIQUE,
    enabled       BOOLEAN     NOT NULL DEFAULT true,
    event_type    TEXT        NOT NULL,
    action_type   TEXT        NOT NULL,
    action_config JSONB       NOT NULL DEFAULT '{}'::jsonb,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT x_automation_rule_action_type_chk CHECK (action_type IN ('webhook', 'message'))
);

-- 事件匹配只看启用的规则。
CREATE INDEX IF NOT EXISTS idx_automation_rule_event
    ON x_automation_rule (event_type) WHERE enabled;
