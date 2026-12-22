-- 00043_settle_recomputes_mode_off.sql
--
-- 让 settle_recomputes.mode 接受 'off'。
--
-- 背景：00015 的 chk_settle_recomputes_mode 只允许 ('shadow','enforce')，
-- 但闸门在 off 档同样会重算并写台账（off 只表示「不拒发」，不是「不算」）。
-- 于是 mode='off' 的行会被 CHECK 拒掉，而 RecordRecompute 的设计是
-- 「写入失败只打日志、不影响结算」—— 结果就是 off 档的台账静默丢失。
--
-- t126：空哈希在 enforce 档改为 fail-closed 之后，off 档的「如实记录」
-- 更不可少（运营要能回答「这局为什么没被拒」）。
-- 约束名沿用 00015，保证历史文档与排障命令仍然对得上。

-- +goose Up

ALTER TABLE settle_recomputes
    DROP CONSTRAINT chk_settle_recomputes_mode;

ALTER TABLE settle_recomputes
    ADD CONSTRAINT chk_settle_recomputes_mode
        CHECK (mode IN ('off', 'shadow', 'enforce'));

-- +goose Down
--
-- 注意：mode='off' 的行在旧约束下不合法。回滚前必须先确认没有这类行，
-- 否则这里会失败（有意如此 —— 静默改写审计数据比失败更糟）。
ALTER TABLE settle_recomputes
    DROP CONSTRAINT chk_settle_recomputes_mode;

ALTER TABLE settle_recomputes
    ADD CONSTRAINT chk_settle_recomputes_mode
        CHECK (mode IN ('shadow', 'enforce'));
