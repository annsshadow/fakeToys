# mocked e2e：考勤申诉校验 成功/失败补齐（t551）

- 日期：2026-12-19
- 扩展：`oa4rust/e2e-mocked/attendance.appeal.spec.ts`（原有 audit-ok / audit-fail；本单 + check-ok / check-fail）
- 运行：`cd oa4rust && pnpm exec playwright test --config=playwright.mocked.config.ts e2e-mocked/attendance.appeal.spec.ts`

## 1. 取证（AttendanceApp.vue）

| 动作 | 入口 | 端点 / body | 错误出口 |
|---|---|---|---|
| 申诉审核 | `EndpointFold` 展开后「申诉审核」（`:67`）→ `attWrite3('appealAudit')` | `PUT /attendance/assemble/control/attendanceappealInfo/audit` body `{}`（`:1171`） | `toast.error('操作失败: ' + 服务端 message)`（attWrite3 catch）；成功 `toast.success('考勤操作已提交')` |
| 申诉校验 | 同组「申诉校验」（`:68`）→ `attWrite3('appealCheck')` | `PUT …/attendanceappealInfo/check` body `{}`（`:1173`） | 同上 |
| 列表查询 | 首屏 | `GET /attendance/assemble/control/attendancedetail/filter/list?month&page&size`（`:573-596`）、`POST …/v2/leave/list/1/size/50`（`:599-613`）、`GET /attendance/appeal/list`（`:614-618`） | — |
| 按钮状态 | 两个按钮都 `:disabled="attWriteBusy"`（t525 加），`attWrite3` 首行 `if (attWriteBusy.value) return`，`finally` 复位 | | |

## 2. 新增断言（check-ok / check-fail）

- mock 新增 `PUT …/attendanceappealInfo/check`（300ms 延迟；`check-fail` 返回 400 `{message:'申诉记录不存在'}`）。
- 每条：恰好一次请求、方法 PUT、路径含 `/attendanceappealInfo/check`、body `{}`；成功 toast「考勤操作已提交」/失败 toast「操作失败: 申诉记录不存在」；再次点击时在途按钮禁用、只多一次请求、结束后恢复。

## 3. 结果

GREEN：`4 passed (9.9s)`（audit-ok、audit-fail、check-ok、check-fail）。

## 4. 注入反证（还原 SHA 一致）

去掉 `attWriteBusy` 守卫与两个按钮的 `:disabled`（随后按 SHA256 还原一致）：

```
× 考勤申诉审核（audit-ok）…
× 考勤申诉审核（audit-fail）…
× 考勤申诉校验（check-ok）…
× 考勤申诉校验（check-fail）…
expect(locator).toBeDisabled() failed
> 155 |     await expect(audit, '写请求在途时按钮必须禁用（防重复提交）').toBeDisabled()
> 186 |     await expect(check, '写请求在途时按钮必须禁用（防重复提交）').toBeDisabled()
4 failed
```

## 5. 全套 e2e-mocked 与全量 vitest

- 全套 e2e-mocked：`28 passed / 1 failed`。唯一红是 `content.write.spec.ts` 的 create-fail（时序抖动；该文件单跑 `2 passed`，与本次改动无关）。`pages.usability.spec.ts`（`test.fixme` 隔离巡检）本轮为 skipped。
- 全量 `pnpm exec vitest run`：EXIT=0（357 files / 2664 tests passed）。

## 6. 门禁

| 命令 | 退出码 |
|---|---|
| 本 spec（playwright mocked） | 0（4 passed） |
| `pnpm typecheck` | 0 |
| `pnpm exec vitest run`（全量） | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `.local.keys`，未 git add/commit/push。
