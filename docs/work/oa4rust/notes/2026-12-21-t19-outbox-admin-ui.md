# outbox 管理界面调研与最小实现方案（t19）

> 只读调研，未改任何生产代码。证据基线：HEAD 734a9ae（工作树另有他人未提交改动，outbox 相关文件均无改动）。
> 外部资料只拿到搜索摘要：本机直连被 SSRF 策略拦截（域名解析到私有地址），因此第 3 节标注为低证据，只作方向参考。

## 0. 一页结论

1. **现在只做 UI 价值低**：投递链在生产上尚未闭环——worker 没有启动点、生产 `OutboxSender` 未实现、入队 payload 不含 `url`。页面只会显示永远 `pending` 的行，重试也没有消费者，属于「假交互」。
2. **最小可交付 = Tier 1（只读列表 + 单条重试/丢弃）**，权限 `admin`，URL 脱敏，动作写审计；不做批量、编辑、清理、暂停（Tier 2）。
3. **后端 3 条路由**：`GET /automation/outbox`、`POST /automation/outbox/{id}/retry`、`POST /automation/outbox/{id}/discard`；handler 内 `is_admin`（与 approval_automation.rs 现有管理出口同型）。
4. **需要迁移 127**：`last_error`、`last_attempt_at`、`delivered_at`、`discarded` 状态、动作审计表、列表索引。现有表无法解释失败原因。
5. **分期**：P0 投递链前置（独立任务）→ P1 只读页 → P2 重试/丢弃 → P3 保留期/批量/告警。P0 未完成前不建议开工 P1。
6. **最低成本先行项**：先给 `/metrics` 加 outbox 指标（各状态条数、最老 pending 年龄）+ 一段 SQL runbook。现有 `/metrics` 端点（shared_http/src/router.rs:48，rbac.rs:175 注册为 Authenticated）已经可用，一天内能上线，页面随后。

## 1. 现状取证

### 1.1 数据模型（迁移 125）

`oa4rust/backend/migrations/125_automation_outbox.sql:5-25`：

```sql
x_automation_outbox(
  id BIGSERIAL PK,
  rule_id TEXT NOT NULL,          -- 无外键，规则删除后成孤儿
  event_type TEXT NOT NULL,
  event_key TEXT NOT NULL UNIQUE, -- 幂等键 automation:<rule>:<event>:<task_id>
  payload JSONB NOT NULL DEFAULT '{}',
  status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','delivered','failed')),
  attempts INTEGER NOT NULL DEFAULT 0,
  next_attempt_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  lease_until TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
)
CREATE INDEX idx_automation_outbox_claim ON x_automation_outbox (status, next_attempt_at)
```

缺口：没有 `last_error`、`last_attempt_at`、`delivered_at`、`discarded_at`；没有按 id 倒序的列表索引；没有投递审计表（t954 设计里的 `x_automation_delivery` 未落地）。

### 1.2 写入点（唯一）

- `approval_automation.rs:1133-1149` `enqueue_automation_event`：`INSERT ... ON CONFLICT (event_key) DO NOTHING`。
- 调用链：`lib.rs:4428-4439`（task_complete 事务内）→ `automation_outbox.rs:185-208` `enqueue_with_savepoint` → `:485-503` `enqueue_matching_rules` → `:453-480` `match_rules_for_event`（只 `SELECT id, event_type`）。
- payload 只有 `{ task_id, work }`（lib.rs:4434），**不含规则的 `action_config.url/title/body`**。

### 1.3 认领 / 重试 / 死信 / 租约

| 机制 | 实现 | 位置 |
|---|---|---|
| 认领 | `UPDATE ... WHERE id IN (SELECT ... FOR UPDATE SKIP LOCKED) RETURNING`，attempts+1、lease 300s | automation_outbox.rs:60-88 |
| 成功 | status=delivered，lease=NULL | :97-108 |
| 失败未到上限 | status=pending，退避 60/300/1800/7200/43200s | :121-135，常量 :20-22 |
| 死信 | attempts>=5 → status=failed（终态） | :109-120 |
| 租约 | 300s；发送超时 60s | :24-27 |
| 一轮 | `run_outbox_once` 返回 (delivered,retry,failed) | :152-179 |

注意：`attempts` 在**认领时**自增，死信判定用认领后的值；失败行没有错误文本可查。

### 1.4 清理

**没有**。worker 不删除也不归档 `delivered` 行，表只增不减；迁移里也没有保留期配置或定时清理任务。

### 1.5 现有运维入口

- 路由：无。`routes.rs:67-73` 只有 rules 列表、enabled 开关、rule 创建/更新/删除。
- worker 启动：无。全仓 `run_outbox_once` 只出现在测试里；`TimerRegistry::start_background_with_interval`（lib.rs:4847-4881）是现成的后台 ticker 宿主，但里面没有 outbox。
- 指标：无。`/metrics` 只有 HTTP 计数/延迟（shared_http/src/metrics.rs），没有 outbox backlog。
- CLI/脚本：无。

### 1.6 前端可复用模式

- 管理页样板：`AutomationRulesView.vue`（PageHeader + AsyncState + EmptyState + ConfirmDialog + toast；`onMounted(load)`，每次 CRUD 后 `await load()`）；`AutomationRulesView.test.ts` 用真挂载 + mock 门面/会话/toast。
- 路由与导航：main.ts:228-232（`/admin/automation-rules`）、pcPrimaryNav.ts:51（PC_ROUTE_PATHS）与 :107（系统管理分组）。
- 通用组件（frontend/packages/ui/src/components）：`DataTable.vue`（columns/rows/rowKey/loading/emptyText + `actions` 插槽）、`Pagination.vue`（page/pageSize/total 双向绑定）、`AsyncState.vue`、`EmptyState.vue`、`ConfirmDialog.vue`（open/title/message/tone/busy）、`StatusTag.vue`、`PageHeader.vue`。
- 门面与类型：`frontend/packages/apis/src/domainFacades.ts`（automation 段 :116-147，类型 :418+）；定向测试 `domainFacades.automation.test.ts`。

### 1.7 权限

- 中间件：`/processplatform` 前缀默认 `Authenticated`（shared_http/src/middleware/rbac.rs:267）；现有 automation 管理 handler 自己查 `shared::middleware::is_admin`（approval_automation.rs:283/341/430/461/489）。
- 前端：`/admin` 路由守卫按 admin 角色拦截（main.ts:268-272），页面内再判 admin（AutomationRulesView 的 `isAdmin`）。前端只是体验层，真正的门在 handler。
- outbox 行含 webhook URL（可能带 token）与消息正文，属于运维敏感面：建议 handler `is_admin` **并且**在 rbac 注册表显式注册为 Admin（纵深防御）。

## 2. 前置缺口（不修则管理页无意义）

| id | 严重度 | 位置 | 问题 | 要求 |
|---|---|---|---|---|
| G1 | high | automation_outbox.rs；lib.rs:4847-4881 | worker 没有生产启动点，行永远 pending | 在后台 ticker 里按间隔调用 `run_outbox_once`（多实例靠 SKIP LOCKED 安全），加开关与并发上限 |
| G2 | high | automation_outbox.rs:29-36 | `OutboxSender` 只有 trait，生产实现 TODO，没有真实 HTTP | 实现 reqwest sender：超时、SSRF 白名单、签名头、幂等头 `X-Automation-Event-Id` |
| G3 | high | lib.rs:4434；automation_outbox.rs:453-480,160-171 | payload 无 `url`；worker 只认 `payload.url`，message 动作没有落库通道；一旦接线所有行都会失败到死信 | 匹配规则时带出 `action_type/action_config`，按动作类型构造 payload；message 类型写 `x_message_instant`（复用 approval_automation.rs:243-269 的原语） |
| G4 | medium | 迁移 125 | 没有失败原因/最近尝试时间，UI 无法解释失败 | 迁移 127 加 `last_error`、`last_attempt_at`；settle 时写入 |
| G5 | medium | automation_outbox.rs | delivered/failed 永久保留，表与索引无限增长 | 保留期清理（如 delivered 30 天、discarded 90 天）或运维脚本 + 文档 |
| G6 | low | 迁移 125:7 | `rule_id` 无外键，规则删除后孤儿 | 列表 LEFT JOIN 规则名，缺失显示「规则已删除」；不做级联删 |
| G7 | medium | routes.rs / frontend | 无 outbox 路由、无页面入口 | 本方案第 5 节 |
| G8 | medium | automation_outbox.rs；approval_automation.rs:327 | 进程内总开关只被管理面展示，worker 不读；接线后 UI 会显示「已停用」但仍在投递 | 接线时让 worker 尊重开关，或去掉该展示避免误导 |

## 3. 外部实践（低证据：只有搜索摘要，未能抓全文）

| 参考 | 做法摘要 | 对本项目的启示 |
|---|---|---|
| Hangfire Dashboard（[官方文档](https://docs.hangfire.io/en/latest/configuration/using-dashboard.html)、[异常处理](https://docs.hangfire.io/en/latest/background-processing/dealing-with-exceptions.html)） | Dashboard 暴露方法名/参数等敏感信息，可执行 retry、delete、trigger；文档明确要求配置授权。有 Failed / Retries 分页。 | 列表 + 单条动作是成熟形态；**授权必须在服务端**，页面隐藏不算。 |
| Sidekiq Web UI（[Error Handling](https://sidekiq.org/wiki/Error-Handling)、[Web 界面](https://deepwiki.com/sidekiq/sidekiq/4-web-interface)） | 浏览器端监控/管理：队列、重试集、死信集（dead）、worker；错误处理文档强调「重试只用于意外错误，业务错误用状态机」。 | 重试与死信分开呈现；**业务性失败不应无限重试**，保留人工处置入口。 |
| Bull Board（[read-only mode](https://felixmosh.github.io/bull-board/recipes/read-only-mode)、[dashboard](https://felixmosh.github.io/bull-board/guide/exploring-the-dashboard)） | 内置只读模式：关闭所有破坏性动作（retry、删除、队列操作），用于给支持/干系人共享受限仪表盘；按状态过滤总览。 | 支持「只读 / 可操作」两档开关，权限分级而不是一刀切。 |
| BullMQ（[Retrying Jobs](https://docs.bullmq.io/guide/jobs/retrying-job)） | 提供手动 retry 把失败 job 移回等待队列，与自动 attempts 重试区分。 | 手动重试要**显式重置 attempts**，否则立刻再死信。 |
| Flower（[主页](https://flower.readthedocs.io/en/latest/)、[API](https://flower.readthedocs.io/en/latest/api.html)） | Celery 集群监控与管理；API 在未启用认证时默认关闭。 | 运维面默认要认证，不能匿名。 |
| django-celery-outbox（[Admin 界面](https://barsoomx.github.io/django-celery-outbox/operations/admin-interface/)） | outbox 的 Django Admin 视图是只读的，只配少量运维批量动作。 | outbox 管理以**只读为主 + 少量动作**最合适。 |
| 事务性 outbox 模式（[microservices.io](https://microservices.io/patterns/data/transactional-outbox)、[Debezium Outbox Event Router](https://debezium.io/documentation/reference/stable/transformations/outbox-event-router.html)） | outbox 保证业务状态与事件原子一致，投递通常是 at-least-once。 | UI 必须接受重复投递；重试要提示消费端幂等（t1033 note 已约定 `X-Automation-Event-Id` = event_key）。 |

共同点：状态过滤列表、单条/批量动作、只读模式、强制认证、可审计。

## 4. 两档方案对比

| 能力 | Tier 0 只读监控 | **Tier 1 只读 + 单条重试/丢弃（推荐）** | Tier 2 全量管理 |
|---|---|---|---|
| 列表/过滤/分页 | 有 | 有 | 有 |
| 失败原因、尝试次数、下次时间 | 有（G4 修后） | 有 | 有 |
| 单条 retry / discard | 无 | 有（确认 + 审计） | 有 |
| 批量 retry / discard | 无 | 无 | 有 |
| 清理/保留期 purge | 无 | 无（运维脚本） | 有 |
| 暂停/恢复投递 | 无 | 无 | 有 |
| payload 查看/编辑、指定 next_attempt | 无 | 脱敏查看 | 有 |
| 导出 CSV、按规则统计、告警 | 无 | 无 | 有 |
| 后端路由 | 1 | 3 | 6+ |
| 前端文件 | 4-5 | 6-7 | 10+ |
| 风险 | 低 | 中（重复投递、误操作） | 高（误改、越权、性能） |
| 价值 | 能发现积压 | **能处置死信，闭环** | 长期运维效率 |

建议：Tier 1。Tier 0 可作为 P1 先落；Tier 2 等真实死信量和运维流程稳定后再评估。

## 5. 最小可交付方案（Tier 1）

### 5.1 后端 API 契约

全部要求会话 + `shared::middleware::is_admin`（与 approval_automation.rs:283 同型），并在 rbac 注册表把前缀注册为 Admin。

```text
GET  /processplatform/service/processing/automation/outbox
     query: status=pending|delivered|failed|discarded（可选）, rule_id（可选）, limit=1..200 默认 50, offset>=0
     data: { items: OutboxItem[], total: number, counts: { pending, delivered, failed, discarded, oldest_pending_at: string|null } }

POST /processplatform/service/processing/automation/outbox/{id}/retry
     data: 更新后的 OutboxItem；404 不存在；409 状态不允许或仍在租约内

POST /processplatform/service/processing/automation/outbox/{id}/discard
     data: 更新后的 OutboxItem；404 不存在；409 非 failed
```

`OutboxItem`（**永不返回完整 payload**）：`{ id, rule_id, rule_name, event_type, event_key, status, attempts, next_attempt_at, lease_until, last_error, created_at, updated_at, target: { scheme, host, path } | null, action_type }`。

脱敏规则：从 payload 取 `url` 解析，只回 scheme+host+path，去掉 userinfo/query/fragment；解析失败回 `<invalid>`；message 动作回 title 长度而不回正文。日志与错误信息同样不得打印原始 URL。

状态迁移必须用条件 UPDATE，避免与 worker 竞态：

```sql
-- retry：只允许 failed，或 pending 且租约已过期；重置 attempts 才会重新投递
UPDATE x_automation_outbox
   SET status='pending', attempts=0, next_attempt_at=now(), lease_until=NULL,
       last_error=NULL, updated_at=now()
 WHERE id=$1 AND status IN ('failed','pending')
   AND (lease_until IS NULL OR lease_until < now())
RETURNING ...;
-- discard：只允许 failed → discarded（保留行，不物理删除）
UPDATE x_automation_outbox SET status='discarded', updated_at=now()
 WHERE id=$1 AND status='failed' RETURNING ...;
```

审计与业务更新同事务：`INSERT INTO x_automation_outbox_action (outbox_id, actor, action, from_status, to_status, note, created_at)`，actor 取 `session.person_unique`。

### 5.2 迁移 127（示意）

```sql
ALTER TABLE x_automation_outbox
  ADD COLUMN IF NOT EXISTS last_error TEXT,
  ADD COLUMN IF NOT EXISTS last_attempt_at TIMESTAMPTZ,
  ADD COLUMN IF NOT EXISTS delivered_at TIMESTAMPTZ;
ALTER TABLE x_automation_outbox DROP CONSTRAINT IF EXISTS x_automation_outbox_status_chk;
ALTER TABLE x_automation_outbox ADD CONSTRAINT x_automation_outbox_status_chk
  CHECK (status IN ('pending','delivered','failed','discarded'));
CREATE INDEX IF NOT EXISTS idx_automation_outbox_ui
  ON x_automation_outbox (status, id DESC);
CREATE TABLE IF NOT EXISTS x_automation_outbox_action (
  id BIGSERIAL PRIMARY KEY, outbox_id BIGINT NOT NULL, actor TEXT NOT NULL,
  action TEXT NOT NULL CHECK (action IN ('retry','discard')),
  from_status TEXT, to_status TEXT, note TEXT, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

同时配套 rollback 文件；`last_error` 由 `settle_outbox_delivery` 在失败分支写入（截断到 1000 字符，且已脱敏）。

### 5.3 前端页面与交互

新增 `frontend/apps/desktop/src/views/AutomationOutboxView.vue`：

- 路由 `/admin/automation-outbox`（main.ts 系统管理段，meta.title「自动化投递」）；pcPrimaryNav.ts 的 PC_ROUTE_PATHS 与系统管理分组各加一项。
- 门面：`listAutomationOutbox(params)`、`retryAutomationOutbox(id)`、`discardAutomationOutbox(id)` + 类型。
- 顶部：状态筛选（全部/待投递/已投递/失败/已丢弃）、刷新；四张计数卡（含最老 pending 时间）。
- 表格（DataTable）：ID、状态（StatusTag）、规则名（孤儿显示「规则已删除」）、事件、动作类型、尝试次数、目标 host、下次尝试、创建时间、失败原因（截断 + title 全文）。
- 行操作（仅 failed 显示重试/丢弃）：ConfirmDialog 二次确认，文案说明「重试可能造成重复投递，消费端需按事件幂等」；busy 期间禁用；成功后 toast + 重新拉列表；失败 toast 原文。
- 状态：AsyncState 处理加载/错误/重试；EmptyState 无数据；非 admin 显示「仅管理员可访问」。
- 分页：Pagination（page/pageSize/total）。

复用组件：PageHeader、DataTable、Pagination、AsyncState、EmptyState、ConfirmDialog、StatusTag。

### 5.4 测试策略

后端：
- 纯函数单测：URL 脱敏（带 token、无 scheme、非法 URL、IPv6）；状态迁移判定。
- 带库（#[ignore]，一次性 PG）：列表过滤/分页/计数；retry 重置 attempts 并可被再次认领；discard 终态；租约未过期时 409；审计行落库；非 admin 403/无会话 401。
- 注入反证：去掉 is_admin → 权限用例红；retry 不重置 attempts → 重试用例红；去掉脱敏 → 脱敏用例红。
- 生成物：`gen_openapi_paths.py`、`gen_mcp_tools.py`、`generate_handler_tests.py`、`generate_parity_tests.py`、`regen_endpoints.py` 后跑 `check_generated_artifacts_up_to_date.py` / `check_generated_tests_up_to_date.py`；更新 `tests/contracts/backend-route-methods.fixture.ts`。

前端：
- 门面测试：精确断言 method/path/params（照 domainFacades.automation.test.ts 的 mock sdk 写法）。
- 视图挂载测试：照 AutomationRulesView.test.ts（真挂载 + mock 门面/会话/toast）覆盖渲染、筛选、重试确认/取消、丢弃、错误态、非 admin。
- 契约：route-methods guard、pcPrimaryNav 冒烟/导航完整性。

### 5.5 生成物与门禁

新路由会牵动 openapi、mcp_server generated_routes、parity generated_tests、crate tests_generated、前端 route fixture。必须同一提交内重跑生成脚本，否则 CI 的 up-to-date 门禁失败。

## 6. 分期与依赖

| 期 | 内容 | 依赖 | 产出 |
|---|---|---|---|
| P0 | 投递链接线：worker 启动、sender、payload、last_error、开关语义、保留期 | 无 | 真实可投递 + 可观测 |
| P0.5 | `/metrics` outbox 指标 + SQL runbook | 无 | 一天内可用的运维兜底 |
| P1 | 迁移 127 + 只读列表路由 + 只读页 | P0/P0.5 | 可见积压与失败原因 |
| P2 | retry/discard + 审计 + 确认交互 | P1 | 死信可处置，闭环 |
| P3 | 批量、保留期 purge、暂停开关、告警、导出 | P2 + 真实量 | 运维效率 |

## 7. 风险与缓解

| 风险 | 影响 | 缓解 |
|---|---|---|
| 重复投递（at-least-once + 手动重试） | 外部 webhook 重复副作用 | 文档约定消费端按 `X-Automation-Event-Id` 幂等；确认弹窗明示；审计可追 |
| URL 泄露（token 在 query） | 凭据泄漏 | 后端脱敏 + 前端只显示 host/path + 不写日志 |
| 与 worker 竞态 | 同一行双投递 | 条件 UPDATE + 租约检查；不直接改 status 为 delivered |
| 误点重试风暴 | 外部系统压力 | 单条 + 确认 + 审计；P3 再做限流/批量 |
| 表无限增长 | 查询变慢、磁盘 | 保留期清理；列表索引；分页强制上限 |
| 越权 | 任意登录用户看到 webhook URL | handler is_admin + rbac Admin + 前端守卫三层 |
| 页面先于投递链上线 | 假交互、误导运维 | 分期门禁：P0 完成前不开工 P1 |
| 生成物遗漏 | CI 红 | 5.5 的脚本清单 |
| 规则删除孤儿 | 列表显示异常 | LEFT JOIN + 兜底文案 |

## 8. 验收标准（真实用户闭环）

1. admin 从「系统管理」进入「自动化投递」，看到各状态计数与列表；刷新后数据仍在。
2. 造一条失败行（错误 URL），按状态筛选能找到它，能看到失败原因与尝试次数。
3. 点「重试」→ 确认 → 行变 pending、attempts 归零；worker 下一轮投递成功后变 delivered，失败则按退避再次失败。
4. 点「丢弃」→ 确认 → 行变 discarded 且不再被 worker 认领；审计表有 actor/时间/前后状态。
5. 非 admin：导航不可见、直达路由被重定向、直接调接口 403。
6. 任何页面/日志/接口响应都不出现完整 webhook URL 或消息正文。
7. 连点两次重试不会产生两条审计或双重投递；租约未过期时返回 409 且有可读提示。

## 9. 待产品决策

- 是否接受「先只读 + 指标」，还是必须一步到重试/丢弃？
- discard 语义：保留行（推荐）还是物理删除？保留期多久？
- 是否允许管理员编辑 payload / 指定 next_attempt_at？（Tier 2）
- 投递失败是否需要站内信/邮件告警？阈值？
- message 类型动作的投递通道：写 `x_message_instant`（已有原语）还是只支持 webhook？
- outbox 是否受进程内总开关控制？

