# JPushApp.test.ts：68 条源码断言转请求面行为断言（T731）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/views/JPushApp.test.ts`（只改这一份测试）
- 判据：沿用 note 083/091。能行为化的改行为；不可行为化的保留并写理由；冗余删除并注明覆盖者。
- 与 `JPushApp.behavior.test.ts`（t690）的关系：那一份判「挂载期只发 GET、不 GET 写端点、至少取数」；
  本份判「请求面**恰好**是这两条 + 点击触发的那一条」并断言 DOM 渲染。互补，不删除它。

## 1. 逐条判断（原 25 个 `it`）

| 原断言类别 | 分类 | 处置 |
|---|---|---|
| 正向：设备/模板清单来自真路由（`api.get('/jpush/device/list')`、`/jpush/template/list`），并赋值给 `devices`/`templates` | 可行为化 | 改行为：挂载后请求清单精确等于 `get /jpush/device/list` → `get /jpush/template/list`（顺序即原先的 loadDevices→loadTemplates）；另断言设备/模板数据真渲染进 DOM |
| 全部否定式「does not query / auto-run X」：写端点 GET、未挂载读端点、重复查询、占位 id、admin unbind、message send/test、save/delete/update、config、core 重复面等 | 可行为化（被更强的判据覆盖） | **删除源码断言**，覆盖者 =「请求面精确相等」这一条行为断言：任何多余的读/写请求都会让清单不等。逐条 needle 不再各自保留 |
| 重复面：同一路径 `match(...)` 恰好 1 次 | 可行为化 | 覆盖者同上（清单是列表，重复会出现两次） |
| 推送配置：`device/config/push/type` 只出现一次，且只在 `loadPushConfig` / 定义与模板 `@click` 处 | 可行为化 | 改行为：挂载期清单里**没有**该路径；点「推送配置」按钮后恰好出现一次 |

**不可行为化：0 条。保留：0 条。** 全部 68 条计数都被上面三条行为断言覆盖或更强。

## 2. 新行为断言

真挂载 `JPushApp.vue`（`createApp` + jsdom），模块边界替身：`@oa4rust/sdk`（按路径回包并记录调用）、`@tanstack/vue-query`、`vue-router`（照 t690 的 harness）。

1. `挂载期恰好两条 GET：设备清单 → 模板清单，顺序固定`
   `expect(shape()).toEqual(['get /jpush/device/list', 'get /jpush/template/list'])`
2. `推送配置只在点击之后发一次（挂载期零调用）`
3. `设备与模板清单真渲染进 DOM`（设备行显示 platform/token 前缀；切到「推送模板」页签后显示模板标题）

## 3. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把视图里的 `api.get('/jpush/device/list')` 注入成 `/jpush/device/list_wrong`：

```
× 挂载期恰好两条 GET：设备清单 → 模板清单，顺序固定
AssertionError: expected [ Array(2) ] to deeply equal [ 'get /jpush/device/list', …(1) ]
× 设备与模板清单真渲染进 DOM
AssertionError: expected '系统管理 · 管理员JPush 推送运维工具…' to contain 'h5'
```

还原后 `JPushApp.vue` SHA256 前后一致：

```
0230A82442A7136A88AC5CF0122F7EE8AFE12AC007B509585DC1D4CBA785C5E1
```

## 4. 格式无关证明（只改引号）

把 `api.get('/jpush/device/list')` 改成双引号：

- 新行为断言仍 **3 passed**（请求路径不变）；
- 旧 needle `toContain("api.get('/jpush/device/list')")` 命中 **False** ⇒ 旧断言必红。

随后还原，SHA 回到 `0230A824…`。

## 5. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/apps/desktop/src/views/JPushApp.test.ts` | 0 | 3 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

（按任务要求不跑全量。）

## 6. 边界

- 只改这份测试；产品代码零改动（注入/格式实验后逐字节还原并复核 SHA）。
- 没有删除 `JPushApp.behavior.test.ts`（t690）或 `JPushApp.writeEnvelope.contract.test.ts`（不同族）。
- 未碰 `.local.keys`，未 git add/commit/push。
