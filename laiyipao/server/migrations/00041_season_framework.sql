-- Copyright (C) 2026 annsshadow
-- SPDX-License-Identifier: AGPL-3.0-or-later

-- +goose Up

-- 赛季框架（t369，设计见 docs/work/laiyipao/notes/2026-12-19-008-season-framework-design.md）。
-- 默认全关：seasons.enabled=false 且应用配置 SEASON_ENABLED 默认 false ⇒ 现网行为不变。
CREATE TABLE IF NOT EXISTS seasons (
    id         BIGSERIAL PRIMARY KEY,
    code       TEXT NOT NULL UNIQUE,
    name       TEXT NOT NULL,
    starts_on  DATE NOT NULL,
    ends_on    DATE NOT NULL,
    enabled    BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT seasons_window_ordered CHECK (ends_on >= starts_on)
);
-- 同一时刻最多一个启用赛季：部分唯一索引（只在 enabled 为真的行上唯一）。
CREATE UNIQUE INDEX IF NOT EXISTS uq_seasons_single_enabled
    ON seasons (enabled) WHERE enabled;

-- 赛季任务挂在 tasks 上：season_id 为 NULL 的是 daily/weekly/achievement 老任务。
ALTER TABLE tasks ADD COLUMN IF NOT EXISTS season_id BIGINT REFERENCES seasons (id);
CREATE INDEX IF NOT EXISTS idx_tasks_season ON tasks (season_id) WHERE season_id IS NOT NULL;

-- +goose Down

DROP INDEX IF EXISTS idx_tasks_season;
ALTER TABLE tasks DROP COLUMN IF EXISTS season_id;
DROP INDEX IF EXISTS uq_seasons_single_enabled;
DROP TABLE IF EXISTS seasons;
