# R581.jpushDeviceDomain：源码断言改造（t726）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/R581.jpushDeviceDomain.contract.test.ts`

## 1. 逐条判断

| 用例 | 原断言 | 判断 | 处置 |
|---|---|---|---|
| ① 设备域端点 | 精确字符串 `api.get('/jpush/device/list')`、`devices.value = r.data ?? []` | 真挂载 JPushApp 需 sdk/vue-query/session harness（本族外）；可格式无关化 | 改 `toMatch(/api\.get\(\s*['"]\/jpush\/device\/list['"]\s*\)/)` 等 |
| ② 身份字段 | `String(d.token || '').slice(0, 12)`、`d.platform`、`d.userId` | 同上 | 改空白容忍正则 + `\bd\.platform\b` |
| ③ 统计/role=note | `<strong>{{ devices.length }}</strong><span>注册设备</span>` 等 | 同上 | 改令牌序列正则 |
| ④ 删除真实 id | `encodeURIComponent(String(d.id`、确认文案 | 同上 | 改正则 |
| ⑤ 平台兑底 | `platformLabel(d.platform) || '—'` | 同上 | 改正则 |
| ⑥⑦⑧ mutate 反证元测试 | 对源码做一次性 `replace` 再断言守卫失守 | **删除**：反证由外部注入证明取代（下节） | 注明覆盖者 = 外部注入证明 |

保留源码断言的理由（一行写在文件头）：真挂载 JPushApp 需要 sdk/vue-query/session 整套 harness，超出本族范围。

## 2. 外部注入证明（改坏行为 → 精确红 → SHA256 还原）

把 `JPushApp.vue` 的 `api.get('/jpush/device/list')` 改回 `api.get('/jpush_assemble_control/device/list/jpush')`（随后还原，哈希一致）：

```
× ① loadDevices 读 /jpush/device/list，不再读 x_jpush 通道实体列表
Tests  1 failed | 4 passed (5)
AssertionError: expected '<template>\n  <div class="page-shell …' to match /api\.get\(\s*['"]\/jpush\/devic…/jpush\
```

## 3. 格式无关证明（仅空白/引号）

对 `JPushApp.vue` 跑 `biome format --write` 后重跑 R581：**5 passed**（视图 SHA256 还原）。
如实说明：本次格式化没有改写旧 needle `<strong>{{ devices.length }}</strong><span>注册设备</span>`，所以「旧断言必红」那一半没有在该 needle 上单独演示；新断言对空白/引号变化是结构性容忍的。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（5 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
