# #559 邮件日状态表收敛说明

## 背景

`laiyipao/server/internal/service/mail.go` 曾保留通用发信链（`MailSendInput` / `validateMailSendInput` / `SendMail` / `EnsureMailDailyState`）及读邮件时写 `user_daily_state` 的逻辑，但生产代码中零调用：

- 没有补偿/运营发信入口，只有 `ensurePeriodicMails` 按 Asia/Shanghai 自然日/周补足两封固定模板邮件；
- `user_daily_state` 只写不读，也没有每日领取上限（领取仅靠 mailboxes.claimed_at 幂等）。

## 处置（方案 2：收敛）

- 删除零调用通用发信链与 `mailPeriods`，固定模板改为 `mailTemplate`；
- `ensurePeriodicMails` 只 UPSERT `mailboxes`，不再写 `user_daily_state`；
- 回归测试 `TestT4NoUnreadDailyStateRows` 与 `mail_db_test.go` 断言 `user_daily_state` 零新增行，`TestPeriodicMailTemplatesRewardWhitelist` 保留钱包白名单守卫。

## 已知边界

- 历史遗留的 `user_daily_state` 行不再增长，但未被本变更删除（表保留以兼容既有迁移/DB，需一次性清理时另行安排）。
- 若未来引入运营补偿发信或每日领取上限，须重新设计发信入口与对应状态 reader，并补充权限校验；不要复活已删除的零调用接口。
- 邮件分页契约见 `internal/service/mail.go` 的 `ListMailsPage` / `MailPage`（cursor、has_more、next_cursor、total、unclaimed_count）。
