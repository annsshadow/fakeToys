# mocked e2e：AttendanceApp 申诉审核写操作闭环（t525）

- 日期：2026-12-19
- 来源：`docs/work/oa4rust/notes/2026-12-19-050-approval-write-mocked-e2e.md` 的 L 项（t521）
- 新增：`oa4rust/e2e-mocked/attendance.appeal.spec.ts`（2 条）
- 运行：`cd oa4rust && pnpm exec playwright test --config=playwright.mocked.config.ts e2e-mocked/attendance.appeal.spec.ts`

## 1. 取证：页面首屏查询与渲染依赖（file:line）

| 端点 | 调用点 | 响应形状（真实代码怎么消费） |
|---|---|---|
| `GET /attendance/assemble/control/attendancedetail/filter/list?month&page&size` | `AttendanceApp.vue:573-596` | `data` 为数组（兼容 `{list,total}`），**count 在信封顶层** |
| `POST /attendance/assemble/control/v2/leave/list/1/size/50` | `:599-613` | `data.data` 或 `data` 为数组 |
| `GET /attendance/appeal/list` | `:614-618` | `data` 为数组 |
| `onMounted(loadData)` | `:1650` | 触发上表第一条 |

**按钮 10s 不可见的根因**：申诉按钮（`:67` 申诉审核、`:68` 申诉校验）在 `<EndpointFold>` 的 `#group-appeal` 插槽里；`EndpointFold.vue` 的面板是 `v-show="open"` 且 `open = ref(defaultOpen=false)`，触发器 `[data-testid="endpoint-fold-toggle"]`。所以按钮在 DOM 里但默认 `display:none`。另外 `devToolsEnabled` 默认 `import.meta.env.DEV`（vite dev 下可见）。

## 2. mocked 形状

按上表 mock（含 `/authentication/who`，admin 角色），另加 catch-all `{type:'success', data:{}}`。测试先点 `endpoint-fold-toggle` 展开，再点「申诉审核」。

## 3. 写操作闭环（成功 + 失败）

`attWrite3('appealAudit')` 分支（`AttendanceApp.vue:1170-1171`）：

- `PUT /attendance/assemble/control/attendanceappealInfo/audit`，body `{}`；
- 成功：`toast.success('考勤操作已提交')`；失败：`toast.error('操作失败: ' + 服务端 message)`（`guardedWrite` 透传）。
- mocked 对审核端点延迟 300ms，让「在途 → 按钮禁用」窗口可观测。

断言：恰好一次 PUT、方法/路径/body 正确；成功 toast 文案 / 失败 toast 含服务端原文；在途按钮禁用且只多一次请求；结束后按钮恢复。

## 4. 真实缺陷与修复（先红后绿）

**缺陷**：`attWrite3` 没有在途守卫，按钮也不禁用 → 在途连点会重复提交。

RED（修复前，同一 spec）：
```
× 考勤申诉审核（audit-ok）… 
× 考勤申诉审核（audit-fail）…
> 139 | await expect(audit, '写请求在途时按钮必须禁用（防重复提交）').toBeDisabled()
expect(locator).toBeDisabled() failed
```

修复（最小）：
- `const attWriteBusy = ref(false)`；`attWrite3` 首行 `if (attWriteBusy.value) return`、进入置位、`finally` 复位；
- 「申诉审核」「申诉校验」两个按钮加 `:disabled="attWriteBusy"`。

GREEN：`2 passed (6.9s)`。

**注入反证**（同时去掉守卫与 `:disabled`，随后按 SHA256 还原一致）：
```
Error: 写请求在途时按钮必须禁用（防重复提交）
expect(locator).toBeDisabled() failed
2 failed
```

## 5. 既有测试同步（未改断言）

`AttendanceApp.writeEnvelope.contract.test.ts` 用源码切片 + `new Function(prelude + body)` 跑 `attWrite3`；新增模块级 `attWriteBusy` 后，prelude 需同形 stub（与既有 `rows`/`moreItems`/`configForm` 同一做法）：`attWriteBusy = { value: false }`。断言一字未改，64/64 通过。

## 6. 门禁

| 命令 | 结果 |
|---|---|
| `pnpm exec playwright test --config=playwright.mocked.config.ts e2e-mocked/attendance.appeal.spec.ts` | EXIT=0（2 passed） |
| `pnpm typecheck` | EXIT=0 |
| `pnpm exec vitest run`（全量） | EXIT=0（357 files / 2664 tests） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

未碰 `.local.keys`，未 git add/commit/push。
