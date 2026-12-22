# mocked e2e：日历日程创建写操作闭环（t529）

- 日期：2026-12-19
- 来源：t527 的替代项（会议模块已裁撤，改做真实存在的日历日程）。
- 新增：`oa4rust/e2e-mocked/calendar.write.spec.ts`（2 条）
- 运行：`cd oa4rust && pnpm exec playwright test --config=playwright.mocked.config.ts e2e-mocked/calendar.write.spec.ts`

## 1. 取证：端点与响应形状（CalendarApp.vue，file:line）

| 端点 | 调用点 | 响应形状 |
|---|---|---|
| `GET /calendar/calendar/list/my` | `:323-351` | 信封 `data.my_calendars` 才是列表（也兼容数组/`list`/`unit_calendars`） |
| `GET /calendar/calendar/{id}` | `:446` | 日历详情对象 |
| `GET /calendar/event/list/{calendarId}` | `:489-501` | `data` 为数组（行按 `normalizeCalendarEvent`） |
| `GET /calendar_assemble_control/message/list` | `:399` | `data` 数组 |
| `GET .../calendar/follow/{id}`、`.../calendar/ismanager/calendar/{id}` | `:459-460` | 任意（`.catch(() => null)`） |
| `PUT /calendar_assemble_control/event/list/filter` | `:565-569` | `data` 数组 |
| **`POST /calendar/event/create`（写）** | `:503-525` | body `{calendarId,title,startTime,endTime,location?}`；成功 toast「事件已创建」；失败 toast「创建事件失败: <服务端 message>」 |

## 2. mocked 内容

`who`（admin 角色）+ 上表逐条真实形状（列表用 `data.my_calendars`，事件用 `data: []`）+ catch-all。测试选中「工作日历」后再填写并提交。

## 3. 两条流程（成功 + 失败）

`create-ok` / `create-fail`：
- 断言恰好一次 `POST /calendar/event/create`，路径含该端点，body `matchObject({calendarId:'cal-1', title:'E2E 日程', startTime:'2026-12-20T10:00', endTime:'2026-12-20T11:00'})`；
- 成功：toast「事件已创建」；失败：toast「创建事件失败: 日程时间冲突」（服务端原文）；
- 在途：按钮禁用；结束后：按钮恢复。

## 4. 真实缺陷与修复（先红后绿）

**缺陷**：`createEvent`（`:503`）没有在途守卫，提交按钮也没有 `:disabled` → 连点会重复创建日程。

RED（修复前，同一 spec）：
```
× 日历新建日程（create-ok）…
× 日历新建日程（create-fail）…
Error: 写请求在途时按钮必须禁用（防重复提交）
expect(locator).toBeDisabled() failed
Locator:  getByRole('button', { name: '新建日程' })
```

修复（最小）：
- `const creatingEvent = ref(false)`；`createEvent` 首行 `if (!activeCal.value || creatingEvent.value) return`，进入置位，`finally` 复位；
- 提交按钮加 `:disabled="creatingEvent"`（**不改按钮文字**，避免 locator 名字漂移）。

GREEN：`2 passed (4.4s)`。

**注入反证**（同时去掉守卫、`:disabled` 与 `finally`，随后 SHA256 还原一致）：
```
Error: 写请求在途时按钮必须禁用（防重复提交）
expect(locator).toBeDisabled() failed
2 failed
```

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `pnpm exec playwright test --config=playwright.mocked.config.ts e2e-mocked/calendar.write.spec.ts` | EXIT=0（2 passed） |
| `pnpm typecheck` | EXIT=0 |
| `pnpm exec vitest run`（全量） | EXIT=0（357 files / 2664 tests） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

未碰 `.local.keys`，未 git add/commit/push。
