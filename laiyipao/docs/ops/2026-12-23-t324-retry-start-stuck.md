# t324：retryStart 早退后 starting 卡死

> 元数据补录（t396，来源：团队任务记录与提交历史）：
> 任务 t324 · attempt f3d43342-993f-4df0-b431-5dc510475243 · 执行主体 lyp-owner · 日期 2026-12-23 · 状态 completed。
> 独立结果：t336 独立验收 → PASS（lyp-verifier，按 t333 预写验收卡）；其余不可证字段不填。

- 任务：t324（修 t320 审计的非阻断缺陷 F1）
- 目录：laiyipao/miniapp

## 1. 问题

`retryStart` 先同步置位 `starting = true`（保证连点单飞），再调 `setup()`。
`setup` 的登录失败分支（battle.vue:1997-2002）在 `try`/`finally` 之前就
`return`，内部 `finally` 不会执行，`starting` 永久为 true：重试按钮
`aria-disabled="true"` 且 `retryStart` 永远早退，只能退出重进。

## 2. 依据

- `retryStart` 同步置位：battle.vue（t312 单飞注释）。
- `setup` 的登录早退发生在 `starting.value = true`（try 之前）之前。
- 模板重试按钮 `:aria-disabled="String(starting)"` 绑定 `retryStart`。

## 3. 改动

`laiyipao/miniapp/src/pages/battle/battle.vue`：`retryStart` 改为
`void setup().finally(() => { starting.value = false })`。复位挂在 setup
的完成上，任何早退/失败分支（登录失败、页面已卸载、异常）都会复位；同步
置位保留，单飞不变。内部的 `finally` 仍在（覆盖 onLoad 直接调用路径），
两次复位幂等。

`laiyipao/miniapp/src/pages/battle/battle.test.ts`：新增 describe
「retryStart 早退复位（t324）」1 个用例：
1. 登录失败 → 点重试（连点两下）→ 只跑一轮 setup（guestLogin 只加一次）、
   未申请凭证；`aria-disabled` 必须回到 false；
2. 再点一次（登录成功）→ `startBattle` 恰好一次、引擎建成。

## 4. 验证

- RED（修复前）：用例失败于
  `aria-disabled 期望 false 实得 true`。
- 修复后 `pnpm vitest run src/pages/battle/battle.test.ts`：111/111 通过
  （t311/t312/t317/t319 既有用例无回归）。
- `pnpm type-check`、`pnpm lint`、`pnpm a11y:check`（7 条 WCAG 2.2 AA 规则、
  3 个场景）通过。

## 5. 遗留风险

- 复位依赖 setup 返回的 Promise：setup 内部已 catch 全部业务错误，不会
  以 rejected promise 结束；若未来在 try 之外抛出，`.finally` 仍会复位，
  但会成为未处理的 rejection（与改动前 `void setup()` 一致，未新增吞错）。
- 真机上的重试时序仍无法在本仓验证。
