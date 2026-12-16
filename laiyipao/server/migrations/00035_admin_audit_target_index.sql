-- 00035_admin_audit_target_index.sql — 后台封禁/解封记录的 target 前导索引
--
-- # 问题
--
-- AdminUserDetail 的「封禁/解封记录」段
-- （internal/service/adminuserdetail.go 第 10 段）按 target 精确过滤：
--
--   WHERE action IN ('ban_user','unban_user') AND target = $1
--   ORDER BY id DESC LIMIT 20
--
-- admin_audit_logs 上只有 (created_at DESC) 与 (action, created_at DESC)：
-- 没有以 target 打头的索引。action 的两个值合起来覆盖全表里所有封禁事件，
-- 优化器要么全表 Seq Scan，要么倒扫主键/扫 action 索引后逐行 Filter，
-- 打开任意玩家的后台抽屉都要扫一遍全表。审计表只增不删，只会越来越慢。
--
-- 注意：审计列表页的 target 筛选是**子串**（strpos，见 AdminListAuditLogs），
-- 不走 btree；本索引服务的是「target 精确等值」的查询（当前即封禁记录）。
--
-- # 修法
--
-- 建 (target, id DESC)：等值条件 + ORDER BY id DESC LIMIT 20 全部走索引。
-- 不改查询 SQL，返回集合与顺序保持不变。
--
-- # 为什么不用 CONCURRENTLY
--
-- 本仓库的迁移在单事务里跑（见 store.go 的 goose.NewProvider），
-- CREATE INDEX CONCURRENTLY 不能进事务块。
--
-- # 回滚
--
-- 下行用 goose 的 Down 段 DROP INDEX。

-- +goose Up
CREATE INDEX idx_admin_audit_logs_target_id
    ON admin_audit_logs (target, id DESC);

-- +goose Down
DROP INDEX IF EXISTS idx_admin_audit_logs_target_id;
