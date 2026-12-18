-- Copyright (C) 2026 annsshadow
-- SPDX-License-Identifier: AGPL-3.0-or-later

-- +goose Up

-- 幂等键表的过期清理索引。
--
-- 00027 的清理是「写入时顺带」：每次带 Idempotency-Key 的写请求（玩家商城购买、
-- 管理端写接口）在业务事务里多跑一条
--
--   DELETE FROM admin_idempotency_keys
--    WHERE ctid IN (SELECT ctid FROM admin_idempotency_keys
--                    WHERE created_at < now() - $1::interval LIMIT 100)
--
-- 表上只有主键 (endpoint, key)，没有 created_at 索引，于是这条子查询每次都是
-- **全表 Seq Scan**。稳态下几乎没有过期行可删（清理随写发生），所以最坏情况
-- 恰恰是常态：扫完整张表、删 0 行。
--
-- 实测（5 万行、全部未过期）：Seq Scan 3.66ms；加本索引后 Index Scan 0.29ms
-- （12.6 倍）。绝对值不大，但它串在业务事务里、且玩家购买路径此时正持着钱包行锁
-- —— 扫描时间直接变成锁持有时间。表越大越糟，而清理每轮只删 100 行，
-- 积压时无法自愈。
--
-- # 为什么不用 CONCURRENTLY
--
-- 本仓库的迁移在单事务里跑（见 store.go 的 goose.NewProvider），
-- 而 CREATE INDEX CONCURRENTLY 不能进事务块（goose issue #292）。
-- 普通 CREATE INDEX 会持 SHARE 锁阻塞写入，但本表的规模由 24 小时幂等
-- 窗口决定，远未到需要退出事务的量级。
--
-- 将来若它真长到必须 CONCURRENTLY，先读判据文档
-- docs/work/laiyipao/notes/2026-12-19-002-migration-concurrently-criteria.md
-- （NO TRANSACTION 注解、注解大小写敏感）；
-- 建索引前先 SET lock_timeout，避免无限等锁。
CREATE INDEX IF NOT EXISTS idx_admin_idempotency_created
    ON admin_idempotency_keys (created_at);

-- +goose Down

DROP INDEX IF EXISTS idx_admin_idempotency_created;
