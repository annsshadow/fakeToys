# t25 — P0 自动化投递链闭环（2026-12-21）

## 目标与依据
t23（只读核验）确认 outbox 投递链三处生产缺口：①入队 payload 不含 url/action_type（worker 无从投递）；②无任何 Sender 实现（run_outbox_once 永远是占位）；③worker 无生产启动点（只在测试调用）。t21 已做真 kill switch 门控（enqueue_matching_rules 入口，仅挡新事件，在途不受影响）。本任务把 A→D 四阶段全部闭环并真实带库验证。

## 四阶段与提交（分支 opt1000/laiyipao-r660，未推远端）
- Phase A 936c738e5：enqueue 时把 action_config.url / action_type / rule_id / event_key 固化进 payload（match_rules_for_event 读 action_config），保证 worker 出队即可自足投递。带库测试断言 webhook payload 带 url。
- Phase B 5c63e2e5e：生产 Sender。`HttpOutboxSender`（reqwest，60s 超时，AUTOMATION_WEBHOOK_SECRET 环境变量，`webhook_signature`=HMAC-SHA256(body+"\n"+event_key) hex，`validate_webhook_url` 仅 http(s) 且拒绝带用户名、错误不回显裸 url）；`dispatch_outbox_row` 分流 webhook/message/其他-error，message 经 `validate_target`+`deliver_in_app_messages` 投站内信、fail-closed。Cargo.toml 加 reqwest/hmac/sha2/hex。带库测试：message 真投递+幂等、未知动作 fail-closed、特权目标拒绝；非库测试：签名向量、URL 校验。
- Phase C d8cdd5956：worker 生产启动点。`automation_outbox::start_background(pool)` 在 router() 构造时 spawn（与 maintenance::start_background 并列），周期 tick（默认 30s，AUTOMATION_OUTBOX_INTERVAL_SECS 可配，>=1）调用 run_outbox_once(&client,&HttpOutboxSender::from_env(),20)。源码断言测试 RED→GREEN。
- Phase D d5fcc3753：端到端带库测试。本地假 webhook（TcpListener）→真 enqueue→真 run_outbox_once→断言收到 POST /hook、X-Automation-Event-Id、X-Automation-Signature:sha256= 与 HMAC 一致、body 含 action_type/event_key、落库 status=delivered。

## 验证
- `cargo +1.100.1 fmt` 与 `fmt -- --check` 干净。
- 全 lib 测试（设置 MIGRATIONS_DIR=D:\WORKSPACE\fakeToys\oa4rust\backend\migrations，DATABASE_URL=postgres://postgres:postgres@localhost:55462/oa4rust）：302 passed / 0 failed / 48 ignored。
- 此前 6 个 t210_null_row_tests 失败系 MIGRATIONS_DIR 指向不存在的临时 checkout（fakeToys-t35）导致，非本次改动；修正环境后全绿。
- Phase A/B/C/D 各阶段 RED→GREEN 或带库验证通过，均小批量独立提交，只含本人改动文件。

## 状态与遗留
- t25 交付完成，待 oa-verify-b（t26）独立复核。
- 遗留：真实公网 webhook 未联调（仅本地假 server + HMAC 向量验证）；worker 周期投递的跨进程并发/租约在 t19 note 有完整状态机说明，本轮未新增压测。
- 后续：t41 修复 t35 对 t21 kill switch 的 F1-F5 review findings。
