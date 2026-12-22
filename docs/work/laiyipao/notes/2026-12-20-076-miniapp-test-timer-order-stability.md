# miniapp 测试稳定性：真实计时器与顺序依赖改造（T601）

- 任务：t601（attempt `ac0dc280-711b-4f0d-9be5-6b7719647989`）
- 结论：测试里的真实计时器等待全部改为可控时钟；打乱执行顺序暴露的 6 条顺序依赖已修，均为测试侧 mock/模块状态泄漏，不是产品竞态。未改任何产品代码，只改 11 个测试文件。

## 1) 盘点：测试里的真实计时器

| 文件 | 处数 | 原用法 | 处理 |
| --- | ---: | --- | --- |
| `src/pages/battle/battle.test.ts` | 15 | `await new Promise(r => setTimeout(r, TICK*N / 850 / 60 / 650))` | 文件级可控时钟 + `advanceTimersByTimeAsync` |
| `src/render/canvas.test.ts` | 14 | `await new Promise(res => setTimeout(res, TICK_MS*N))` | 同上 |
| `src/pages/me/me.test.ts` | 13 | 等组件 30ms 延迟，睡 60ms | 同上 |
| `src/subPackages/extra/pages/verify/verify.test.ts` | 8 | 同上 | 同上 |
| `src/pages/me/me_challenge_inflight.test.ts` | 2 | 同上 | 用例内可控时钟 |
| `src/subPackages/extra/pages/verify/verify_inflight.test.ts` | 2 | 同上 | 同上 |
| `src/pages/me/me_challenge_history_sync.test.ts` | 1 | 同上 | 同上 |
| `src/pages/me/me_defense_delete_history_sync.test.ts` | 1 | 同上 | 同上 |
| `src/subPackages/extra/pages/verify/verify_r17_diff.test.ts` | 1 | 同上（`doReplay` 辅助函数） | 同上 |

合计 57 处真实等待。

## 2) 分类与改法

**A. 组件 30ms `schedulePending` 等待（me / verify 系列）**

`me.vue` / `verify.vue` 在发起挑战、重放前用 `schedulePending(fn, 30)` 延迟执行（同时保证卸载后不再跑）。测试原先靠真实睡 60ms。改为：

```ts
vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval'] })
try {
  await button.trigger('click')
  await vi.advanceTimersByTimeAsync(30)
} finally {
  vi.useRealTimers()
}
await flushPromises()
```

只接管定时器，**不接管 `setImmediate`**（`@vue/test-utils` 的 `flushPromises` 在 Node 下用它）与 `Date`（页面用 `Date.now()` 估服务端时钟）。大文件在 `beforeEach/afterEach` 统一开关，小文件在用例内开关。

**B. 渲染循环 tick 等待（canvas / battle）**

`BattleRenderer.start()` 的逻辑时钟是 `setInterval`，绘制降级时钟也是定时器。同 A 的时钟配置下把 `await new Promise(r => setTimeout(r, TICK_MS*N))` 换成 `await vi.advanceTimersByTimeAsync(TICK_MS*N)`；文件里原本就用 `vi.useFakeTimers()` 的倍速/暂停用例保持不变（内层再次启用只是重置时钟）。

**C. 顺序依赖（打乱顺序才暴露）**

- `src/store/game.test.ts`：`账号登录闸门` 用例会把 `hasUsableToken` / `loadProfile` 改成常驻实现，`clearAllMocks` 不会复位实现。在 `beforeEach` 显式复位 `hasUsableToken → false`、`loadProfile → null`。
- `src/subPackages/extra/pages/signin/signin.test.ts`：多个用例留下常驻 `mockImplementation` 与 `mockResolvedValueOnce` 队列。`afterEach` 由 `vi.clearAllMocks()` 改为 `vi.resetAllMocks()`（`beforeEach` 已重新设置公共默认值）。

## 3) 证据

- 每类改完，全量跑 2 次：`Test Files 306 passed | 1 skipped (307)`、`Tests 2721 passed | 2 skipped (2723)`，两次一致。
- 每个改动的用例连续跑 5 次同结果：
  - 5 个单点文件：`7 passed` ×5
  - `verify.test.ts`：`15 passed` ×5
  - `me.test.ts`：`29 passed` ×5
  - `canvas.test.ts`：`49 passed` ×5
  - `battle.test.ts`：`81 passed` ×5
  - `game.test.ts`：`51 passed` ×5（打乱顺序，seed 601–605）
  - `signin.test.ts`：`28 passed` ×5（打乱顺序，seed 601–605）
- 顺序无关性：全量 `--sequence.shuffle.files --sequence.shuffle.tests`，seed 601/602/603 全部通过。
- 改造前 seed 601 打乱顺序会红 6 条（game.test.ts 4、signin.test.ts 2），改造后同 seed 全绿。

## 4) 是否产品竞态

否。30ms 延迟是产品既有的防重入设计，测试只需能推进时钟；打乱顺序的两处红都是 mock 状态泄漏，不是页面行为竞态。

## 5) 门禁

- `npm run type-check`：exit 0
- `npm run type-check:test`：exit 0
- 全量 `npx vitest run` 2 次：exit 0
- `npm run build:h5`：exit 0
- `node scripts/check-docs-integrity.mjs`：58 份 solutions、失效 0、tracked 7282，exit 0
- 未 `git add/commit/push`，未碰 `.local.keys`。
