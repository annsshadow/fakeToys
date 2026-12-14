-- +goose Up
CREATE TABLE IF NOT EXISTS mailboxes (
  id BIGSERIAL PRIMARY KEY,
  user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  code TEXT NOT NULL,
  title TEXT NOT NULL,
  body TEXT NOT NULL,
  period TEXT NOT NULL CHECK (period IN ('daily','weekly','onetime')),
  reward_json JSONB NOT NULL,
  period_start DATE NOT NULL DEFAULT ((now() AT TIME ZONE 'Asia/Shanghai')::date),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX IF NOT EXISTS mailboxes_user_code_period_idx
  ON mailboxes (user_id, code, period_start) WHERE period <> 'onetime';
CREATE INDEX IF NOT EXISTS mailboxes_user_created_idx ON mailboxes (user_id, created_at DESC, id DESC);
COMMENT ON TABLE mailboxes IS 'C15: 玩家邮件模板实例（仅本用户可见，按 Asia/Shanghai 自然日/周去重）';

CREATE TABLE IF NOT EXISTS mail_items (
  id BIGSERIAL PRIMARY KEY,
  mailbox_id BIGINT NOT NULL REFERENCES mailboxes(id) ON DELETE CASCADE,
  user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  claimed BOOLEAN NOT NULL DEFAULT false,
  claimed_at TIMESTAMPTZ,
  UNIQUE (mailbox_id, user_id)
);
CREATE INDEX IF NOT EXISTS mail_items_user_claimed_idx ON mail_items (user_id, claimed);
COMMENT ON TABLE mail_items IS 'C15: 邮件领取状态；领取在事务内 SKIP LOCKED 防并发重复发奖';

CREATE TABLE IF NOT EXISTS user_daily_state (
  user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  period_start DATE NOT NULL,
  period TEXT NOT NULL CHECK (period IN ('daily','weekly','onetime')),
  claims INTEGER NOT NULL DEFAULT 0 CHECK (claims >= 0),
  PRIMARY KEY (user_id, period_start, period)
);
COMMENT ON TABLE user_daily_state IS 'C15: 日/周累计计数；周期复用 tasks/ClaimTask 的 periodStart 语义，不新增任务 scope';

-- +goose Down
DROP TABLE IF EXISTS user_daily_state;
DROP TABLE IF EXISTS mail_items;
DROP TABLE IF EXISTS mailboxes;
