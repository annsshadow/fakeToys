# 分享落地页闭环：share.vue 解析新生成的 share_code（t470）

- 日期：2026-12-19
- 范围：`laiyipao/miniapp/src/pages/share/`（share.vue + share.test.ts），本 note。
- 不接微信 SDK、不加诱导分享。

## 1. 取证：落地页怎么跑

| 事实 | file:line |
|---|---|
| 落地页只读 `?share_code=`，经 `parseShareLanding` 解析 | `share.vue:22,31-37`；`shareLanding.ts:29-41` |
| 形状口径：恰好一个 `.`，两段非空 base64url | `shareLanding.ts:20` |
| 缺码 → 「无分享码」；畸形 → 「无效分享码」；形状合法才请求 | `shareLanding.ts:33-40` |
| 未登录先登录（已有令牌复用） | `share.vue:41-48` |
| 解析走 `POST /share/resolve`（requireUser） | `share.vue:51`（`api.resolveShareCard`） |
| 只信服务端 `level_id`，跳 `/pages/stage/stage?level=` | `share.vue:52-54` |
| 服务端 400 → 「无效分享码」；其它/网络 → 「网络异常，请稍后重试」 | `share.vue:55-65` |
| 过期语义：分享码**没有 TTL**（设计如此，旧业务日码仍有效） | 见 `shareLanding.ts` 头注释与 `domain/share.go` |

## 2. 发现的真实缺口与最小修复

**缺口**：`onLoad` 在同一页面实例上可能重复触发（返回再进 / 重定向回退），旧实现没有守卫 ⇒ 重复 `POST /share/resolve` + 重复 `redirectTo`（状态被重复消费）。

**修复**（`share.vue`）：

```ts
// onLoad 在同一页面实例上可能重复触发（返回再进 / 重定向回退）：
// 分享码只消费一次，避免重复解析与重复 redirectTo。
let handled = false
...
onLoad(async (query?: Record<string, string>) => {
  if (handled) return
  handled = true
  ...
})
```

同时补了页面级「畸形码」用例（此前只有纯函数 `shareLanding.test.ts` 覆盖）。

## 3. RED → GREEN 原文

RED（先加测试、未加守卫）：

```
 ❯ src/pages/share/share.test.ts (6 tests | 1 failed) 43ms
     ✓ 成功解析 → 跳到返回 level_id 对应关卡
     ✓ 服务端 400（无效/篡改码）→ 可读提示，不跳转
     ✓ 缺码 → 「无分享码」提示，不请求、不跳转
     ✓ 网络失败 → 可读提示，不跳转、不抛未捕获异常
     ✓ 畸形码（形状不符）→ 无效分享码提示，不请求、不跳转
     × 同一页面 onLoad 重复触发 → 只解析/跳转一次（状态不重复消费）
AssertionError: expected "vi.fn()" to be called 1 times, but got 2 times
 Tests  1 failed | 5 passed (6)
```

GREEN（加守卫后）：`Test Files 1 passed (1) / Tests 6 passed (6)`。

## 4. 注入反证（字节级还原）

把 `if (handled) return / handled = true` 两行临时删掉：

```
before DE8BF9E42E8118BF38EB7B402DE5291C204EFDAB092C4BA00A9697EF1E88C776
× AssertionError: expected "vi.fn()" to be called 1 times, but got 2 times
 Tests  1 failed | 5 passed (6)   INJECTED_EXIT=1
after  DE8BF9E42E8118BF38EB7B402DE5291C204EFDAB092C4BA00A9697EF1E88C776
sha256_equal=True；还原后 RESTORED_EXIT=0
```

## 5. 门禁退出码

| 命令（workdir=laiyipao/miniapp） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run src/pages/share/share.test.ts` | 0 | 6 passed |
| `npm run type-check`（vue-tsc --noEmit） | 0 | 无错误 |
| `npm test`（全量） | 0 | 300 passed / 1 skipped（301 files）；2653 passed / 2 skipped |

## 6. 未验证 / 限制

- 没有在真机或微信开发者工具里跑；「返回再进状态不残留」是用同一页面实例重复触发 `onLoad` 模拟的，不是真实页面生命周期。
- 分享码本身无过期语义，所以「过期码」分支不存在；服务端 400 覆盖签名错/篡改。
- 未提交 git。
