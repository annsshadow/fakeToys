-- 00037_admin_audit_admin_id_index.sql — 后台审计按管理员筛选的前导索引
--
-- # 问题
--
-- 审计列表与导出都按管理员过滤（internal/service/adminapi.go
-- AdminListAuditLogs / AdminExportAuditLogs）：
--
--   WHERE ($2 = 0 OR admin_id = $2) ... ORDER BY id DESC
--
-- admin_audit_logs 上只有 (created_at DESC) 与 (action, created_at DESC)，
-- 没有以 admin_id 打头的索引。admin_id 是外键，也是「这个管理员做过什么」
-- 的唯一直达入口；列表每次打开都要算 COUNT(*)，没有索引就是全表扫描。
-- 审计表只增不删，只会越来越慢。
--
-- # 修法
--
-- 建 (admin_id, id DESC)：等值条件 + ORDER BY id DESC 分页都能走索引。
-- 同时把查询里的 `COALESCE(admin_id, 0) = $2` 改成 `admin_id = $2`：
-- $2 > 0 时两者语义完全等价（NULL 行都被排除），但 COALESCE 包住列
-- 会让索引失效。$2 = 0 的「不过滤」哨兵分支不变。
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
CREATE INDEX idx_admin_audit_logs_admin_id_id
    ON admin_audit_logs (admin_id, id DESC);

-- +goose Down
DROP INDEX IF EXISTS idx_admin_audit_logs_admin_id_id;
