-- Copyright (C) 2026 annsshadow
-- SPDX-License-Identifier: AGPL-3.0-or-later

-- +goose Up

-- C13 埋点三表：明细 / 日汇总 / 留存队列。
-- 与权威链路（结算 / score / loot / replay_hash）完全分离，不进 cmd/prune。
-- 时间一律 Asia/Shanghai（config.BusinessTimeZone），由服务端计算，客户端只送 epoch_ms。

CREATE TABLE IF NOT EXISTS client_events (
  event_id      TEXT PRIMARY KEY,
  user_id       BIGINT NOT NULL,
  event         TEXT NOT NULL,
  props         JSONB NOT NULL DEFAULT '{}'::jsonb,
  occurred_at   TIMESTAMPTZ NOT NULL,
  received_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_client_events_user_occurred
  ON client_events (user_id, occurred_at DESC);
CREATE INDEX IF NOT EXISTS idx_client_events_event_occurred
  ON client_events (event, occurred_at DESC);
CREATE INDEX IF NOT EXISTS idx_client_events_day
  ON client_events (CAST(occurred_at AT TIME ZONE 'Asia/Shanghai' AS date));

COMMENT ON TABLE client_events IS 'C13: 客户端埋点明细（event_id 幂等去重，保留期 90 天）';

CREATE TABLE IF NOT EXISTS client_events_daily (
  day           DATE NOT NULL,
  event         TEXT NOT NULL,
  page          TEXT NOT NULL DEFAULT '',
  level_id      TEXT NOT NULL DEFAULT '',
  user_bucket   TEXT NOT NULL DEFAULT '',
  event_count   BIGINT NOT NULL DEFAULT 0,
  dau_count     BIGINT NOT NULL DEFAULT 0,
  PRIMARY KEY (day, event, page, level_id, user_bucket)
);

COMMENT ON TABLE client_events_daily IS 'C13: 日汇总（DAU = count distinct user_id，保留期 13 个月）';

CREATE TABLE IF NOT EXISTS event_cohorts (
  first_day     DATE NOT NULL,
  user_bucket   TEXT NOT NULL DEFAULT '',
  users         BIGINT NOT NULL DEFAULT 0,
  d1            BIGINT NOT NULL DEFAULT 0,
  d7            BIGINT NOT NULL DEFAULT 0,
  d30           BIGINT NOT NULL DEFAULT 0,
  PRIMARY KEY (first_day, user_bucket)
);

COMMENT ON TABLE event_cohorts IS 'C13: 首访队列 D1/D7/D30 留存（按 Asia/Shanghai 自然日）';

-- +goose Down

DROP TABLE IF EXISTS event_cohorts;
DROP TABLE IF EXISTS client_events_daily;
DROP TABLE IF EXISTS client_events;
