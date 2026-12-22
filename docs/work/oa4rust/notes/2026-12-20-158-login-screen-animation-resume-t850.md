# LoginScreen 后台恢复后动画不重启（animFrame 未重置）

- 日期：2026-12-20
- 任务：t850（attempt 2，attempt_id `876420e0-ffba-4877-9417-284e495a5c19`）
- 来源：t846（note 156）行为化时发现
- 改动：`oa4rust/frontend/packages/ui/src/components/LoginScreen.vue`、`oa4rust/frontend/packages/ui/src/components/LoginScreen.performance.contract.test.ts`

## 一、取证（改前）

| 行 | 内容 |
| --- | --- |
| :174 | `let animFrame: number`（无初值） |
| :309 | `animFrame = requestAnimationFrame(animate)`（唯一赋值点） |
| :315–317 | `cleanupParticles()`：`if (animFrame) cancelAnimationFrame(animFrame)`，**不重置** |
| :329–335 | `handleVisibility()`：`document.hidden` → cleanup；否则 `else if (!animFrame)` → `initParticles()` |
| :340/:344/:346 | 挂载监听、卸载清理 |

缺陷：隐藏时 cancel 后 `animFrame` 仍是旧的 truthy id，恢复分支永远进不去 → 从后台回来动画不再启动。

## 二、最小修复

```diff
-let animFrame: number
+let animFrame: number | null = null
@@
 function cleanupParticles(): void {
-  if (animFrame) cancelAnimationFrame(animFrame)
+  // t850：cancel 后必须置空，handleVisibility 的恢复分支靠它判断是否重新启动。
+  if (animFrame !== null) cancelAnimationFrame(animFrame)
+  animFrame = null
 }
```

只改这两处；`handleVisibility` 的判据不用改。恢复时 `initParticles()` 同步跑一帧并重新调度，`animFrame` 再次变为 truthy，重复的 visibilitychange 不会二次启动。

## 三、测试（先红后绿）

在 `LoginScreen.performance.contract.test.ts` 中新增用例「页面从后台恢复后重新启动动画，且只保留一个循环」：

- rAF 桩改为 `Map<number, callback>`：`cancelAnimationFrame` 会真正移除待执行帧（更贴近浏览器）。
- 断言：隐藏后待执行帧为 0；恢复后 `requestAnimationFrame` 调用数 +1 且待执行帧恰为 1；跑一帧后仍为 1；重复恢复事件仍为 1。
- RED（改前）：`AssertionError: 恢复后应重新调度: expected 1 to be 2`（6 tests | 1 failed，只有新用例红）。
- GREEN（改后）：6 passed。

## 四、注入反证

把 `cleanupParticles` 还原成旧写法（cancel 后不置空）：

- 结果：仅新用例红，`AssertionError: 恢复后应重新调度: expected 1 to be 2`；其余 5 条绿。
- 还原后 SHA256 `CFDDA736FCF0E724EB65EBCAFC26D517150DD12EE3DBC92F3355467898EB94B6` 与注入前一致。

## 五、格式无关证明

`if (animFrame !== null) cancelAnimationFrame(animFrame)` → `if (animFrame  !==  null)  cancelAnimationFrame( animFrame )`（只动空白）：6 passed。说明断言观察的是调用行为，不依赖源码排版。

## 六、门禁

- 定向 vitest：`npx vitest run src/components/LoginScreen.performance.contract.test.ts` → 6 passed。
- typecheck：`packages/ui` `npx tsc --noEmit` → exit 0。
- docs-integrity：`node scripts/check-docs-integrity.mjs` → exit 0。

## 七、纪律

手术式改动：只碰 LoginScreen.vue 与该族测试；未碰 `.local.keys`；未做任何 git 操作。
