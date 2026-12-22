# 2026-12-20 stage.vue 战斗导航锁失败残留修复（t654）

> 来源：t652 盘点审计 `2026-12-20-001-laiyipao-open-items-recon.md` 的唯一 P2 候选（§3 第 10 项）。
> 范围：`laiyipao/miniapp/src/pages/stage/stage.vue` + `stage.test.ts`，不碰 `.local.keys`，不 git。

## 1. 问题与口径

`stage.vue` 的 `startBattle()` 用 `battleNavigating`（`ref(false)`，`:428`）做导航在途锁：
第一击置 `true`（原 `:826`），第二击 `if (battleNavigating.value) return` 挡住，
防「双击生成两个 battle.vue 实例各自 `api.startBattle` → 服务端扣两次体力」。

**缺陷**：唯一复位点在 `onShow`（`:854`）。`uni.navigateTo` 无 `fail`/`complete` 回调，
一旦导航失败（页面栈满 / 目标页加载失败），锁永久停在 `true`，玩家再点「开始战斗」
被静默挡住，只能退出页面重进。超时无独立路径（uni.navigateTo 无 timeout 概念），归入失败/异常。

**修复口径**：fail/complete 都是**异步**回调，同步双击的第二次 tap 发生在回调之前，
仍被锁挡住 ——「双击只导航一次」的成功路径语义不变。异常用 `try/catch` 兜底同样复位。

## 2. 改动

`stage.vue:826-846`（`startBattle` 尾段）：引入 `resetNavLock = () => { battleNavigating.value = false }`，
`uni.navigateTo({ url, fail: resetNavLock, complete: resetNavLock })` 包进 `try/catch`，
catch 里也调 `resetNavLock()`。成功路径锁保持 `true`（页面真正跳走，返回时 `onShow` 复位），
不改变既有防重入语义。

`stage.test.ts`：
- 两处旧断言 `toHaveBeenCalledWith({ url })` → `toHaveBeenCalledWith(expect.objectContaining({ url }))`
  （因调用对象新增 `fail`/`complete` 字段，值断言不变）。
- 新增用例①「导航失败后复位锁，再次点击可重新导航」：`mockImplementationOnce(opts => opts?.fail?.())`
  模拟失败，第二击应能再导航（旧代码锁残留 → navigateTo 仍 1 次 → 红）。
- 新增用例②「navigateTo 同步抛异常后复位锁，再次点击可重新导航」：`mockImplementationOnce(() => throw)`
  验证 catch 兜底复位。

## 3. 注入反证（判据有牙）

临时移除 `fail`/`complete` 回调与 catch 里的 `resetNavLock()`（回到旧行为），同一测试文件：

```
❯ src/pages/stage/stage.test.ts (25 tests | 2 failed)
 × startBattle：导航失败后复位锁，再次点击可重新导航 15ms
 × startBattle：navigateTo 同步抛异常后复位锁，再次点击可重新导航 12ms
 FAIL … 导航失败后复位锁 …
   AssertionError: expected "vi.fn()" to be called 2 times, but got 1 times
 FAIL … navigateTo 同步抛异常后复位锁 …
   AssertionError: expected "vi.fn()" to be called 2 times, but got 1 times
 Tests  2 failed | 23 passed (25)
```

注入前 SHA256 `B2EA613C4AADB8D3E83AE9ADEE1829110197DABC61957940528E062ADD80EA71`，
还原后 SHA256 一致（`SHA_MATCH=True`），字节级还原成立。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| `npx vitest run src/pages/stage/stage.test.ts` | EXIT=0：25 passed |
| `npm run type-check`（vue-tsc --noEmit） | EXIT=0 |
| `npm run type-check:test`（tsc --noEmit -p tsconfig.vitest.json） | EXIT=0 |
| `npm test`（全量） | EXIT=0：Test Files 307 passed \| 1 skipped (308)；Tests 2727 passed \| 2 skipped (2729) |
| `node scripts/check-docs-integrity.mjs` | EXIT=0：58 份 solutions、失效 0、tracked 7347、`.tmp-*` 0 |

## 5. 未做 / 边界

- 真机弱网 / 页面栈满的端到端未做（无设备）；组件测试以 mock `navigateTo` 失败 / 抛错覆盖逻辑层闭环。
- `onShow` 的成功路径复位保持不变，未在 `success` 回调里额外复位（无必要，且会引入成功时序分支）。
