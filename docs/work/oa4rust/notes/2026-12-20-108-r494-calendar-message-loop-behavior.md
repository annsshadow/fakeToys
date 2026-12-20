# R494 calendarMessageLoop：搭 harness 并转行为断言（t709）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/R494.calendarMessageLoop.contract.test.ts`
- 对象：`oa4rust/frontend/apps/desktop/src/views/CalendarApp.vue`（793 行）、`oa4rust/frontend/packages/apis/src/index.ts`（门面）
- 状态：**完成**。前两次因上下文不足失败，本次先搭挂载 harness 再逐条转。

## 1. 为什么不直接改断言（harness 先行）

R494 原文件 113 行/5 it：it1/it2 已是 mock 门面行为断言（保留）；it3 门面源码字面断言；it4 CalendarApp 源码断言（读/写调用存在 + 写后重拉）；it5 模板源码断言（文案不暴露路径）。it4/it5 要行为化必须先能真挂载 CalendarApp.vue —— 它 import 了 sdk、vue-query、多个 utils 与子组件，直接照搬会挂载失败。故先按 R613:14-62 / R91:9-65 先例搭最小 harness。

## 2. 挂载 harness（jsdom + createApp）

- `@vitest-environment jsdom`，`createApp(CalendarApp)` + `mount(host)` + `flush()`（80 轮 `await Promise.resolve(); await nextTick()`，覆盖挂载期的 `loadCalendars`/`loadMessages`/`loadCalMeta` 多级 Promise.all）。
- mock `@oa4rust/sdk`：`api.get/post/put/delete/patch` 全部记录到 `H.calls`；`get('/calendar/calendar/list/my')` 回 my_calendars、`get('/calendar_assemble_control/message/list')` 回留言、`put('/calendar_assemble_control/event/list/filter')` 回空数组。
- mock `@tanstack/vue-query`：`useQuery` 真跑 `queryFn` 并把结果写进 data ref。
- mock `@oa4rust/ui`（AsyncState/EmptyState）、`../utils/localPrompt`（LocalPromptHost）、`./ListLoadError.vue`：组织选择器/无关子组件按需 stub，避免把各自 store/router 依赖拉进挂载图。
- `app.component('router-link', …)` 注册轻量替身。

**冒烟先行**：先写一个「挂载即发 GET message/list」用例验证挂载成功（167ms 通过），再逐条转换其余断言。

## 3. 逐条判断

| # | 原断言 | 判断 | 新形式 |
|---|---|---|---|
| it1 | 门面 messageList 发 GET（mock 记录） | 已是行为断言 | 保留 |
| it2 | 门面 messageCreate 发 POST 且透传（mock 记录） | 已是行为断言 | 保留 |
| it3 | 门面源码 `toContain` messageList/messageCreate 字面 | **冗余**：it1/it2 已用精确端点+body 断言覆盖，字面守卫是格式敏感 | 删除 |
| it4 | CalendarApp 源码含读/写调用 + 写后重拉顺序 | **可行为化** | 拆 3 条：挂载发读调用、留言 DOM 渲染、`选中日历→填表→提交→POST(带 body)→写后重拉` |
| it5 | 模板源码文案不泄露路径 | **可行为化** | 挂载后取 DOM `textContent` 断言不含端点/字段列名/文件名 |

删除 it3 而不留「覆盖者注释」在原文件，是因为 it1/it2 就在同一 describe 中、本身就是覆盖者；note 在此记录理由。

## 4. 注入证明（改坏行为必红，均 SHA 还原一致）

CalendarApp.vue SHA256 全程 `1D6DDCE5D8E6D47E404750DAEAFA98F440120098ECEE2563763545AF0599D699`：

1. 去掉 `toast.success('留言已发布')` 后的 `await loadMessages()` → it4 写后重拉精确红：`AssertionError: 写成功后应重新拉取留言列表: expected false to be true`，其余 5 绿，`1 failed | 5 passed`，EXIT=1。
2. 写调用 path 改 `/calendar_assemble_control/message/BROKEN` → it4 写调用精确红：`AssertionError: 应发出留言写调用: expected -1 to be greater than -1`，其余 5 绿，`1 failed | 5 passed`，EXIT=1。

两次均 `SHA_MATCH=True`，产品代码未留改动。

## 5. 格式无关证明

只把写调用 path 的单引号改双引号（`api.post('/calendar_assemble_control/message',` → `api.post("/calendar_assemble_control/message",`，纯格式、行为不变）：

- 旧 needle `api.post('/calendar_assemble_control/message'` 在原文 True → 改格式后 False（旧源码断言必然误红）。
- 新行为断言 6/6 绿，`FORMAT_TEST_EXIT=0`，`SHA_MATCH=True`。

## 6. 门禁

| 命令 | 退出码 | 结果 |
|---|---|---|
| `npx vitest run apps/desktop/src/R494.calendarMessageLoop.contract.test.ts`（定向） | 0 | 6 passed |
| `pnpm typecheck` | 0 | 7 workspace 项目全通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0，.tmp-* 0 |

按任务要求不跑全量 vitest 以省时间。

## 7. 边界与纪律

- 只改该族测试文件 + note 088 第 30 行 + 本 note；CalendarApp.vue 两次注入均还原、工作树干净。
- it5 用 DOM textContent 而非源码，挂载失败时 `text.trim() !== ''` 守卫会红，避免空转。
- 无 git 操作，未碰 .local_keys。
