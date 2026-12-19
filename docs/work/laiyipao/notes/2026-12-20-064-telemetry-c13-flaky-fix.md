# telemetry C13 隐私白名单 flaky 修复（2026-12-20）

## 背景与根因

来源：t555 全量 `npm test` 首跑 1 例红 —— `src/utils/telemetry.test.ts:142` C13「凭证键、设备指纹与精确位置一律不进队列」偶发假红；6 次单测重跑全绿，确认为既有 flaky。

根因（读 `telemetry.ts` 与 `telemetry.test.ts` 确认）：

1. `makeEventID()`（`telemetry.ts:80-83`）生成为 `${Date.now().toString(36)}-${seq.toString(36)}-${Math.random().toString(36).slice(2,8)}`，末尾 6 字符来自 `Math.random`，形如 `mxunifpm-1-qb11z2`。
2. 原测试（改前 `telemetry.test.ts:128`）对**整段** `JSON.stringify(q)` 逐词 `not.toContain(secret)`，其中禁词含短串 `'fp'`。随机 event_id 偶然包含 `fp` 子串 → 假红。
3. 本质：断言作用域错位。敏感用户数据的唯一入口是 `props`（`track()` 的 `props` 参数经 `sanitizeProps` 裁剪）；`event_id`（系统生成随机元数据）与 `ts`（时间戳）不携带调用方传入的敏感值。对整段序列化串做子串匹配把系统元数据也纳入了隐私判断，才引入随机误报。

## 修复（方向 B：断言精确匹配，不降低语义）

只改 `laiyipao/miniapp/src/utils/telemetry.test.ts` 的 C13 用例，**未改生产实现**：

1. 检查对象从整段 `JSON.stringify(q)` 收窄到用户数据入口：
   `const serialized = JSON.stringify(q.map((e) => e.props))`，并加注释说明 event_id/ts 是系统元数据、不参与隐私判断（引用 t555/t561）。
2. 末尾断言从 `expect(q[0].props.level_id).toBe('7')` 升级为精确全量断言
   `expect(q[0].props).toEqual({ level_id: '7' })`。

语义不降反升：原断言只保证「敏感词不出现在整段串里」；修复后既保证敏感词不出现在 props，又用精确断言钉死 `props` 恰好只剩白名单键 `level_id='7'`——任何被误放进 props 的敏感键/值都会让精确断言变红。**不改 `makeEventID` 的随机性**（那是 event_id 唯一性所需的产品设计），而是修正断言作用域，从根上消除误报来源。

## 验证

- 修复后单次：`npx vitest run --config vitest.config.ts src/utils/telemetry.test.ts` → 11 passed，EXIT=0。
- **连跑 25 次**：同一文件 25 轮全部 EXIT=0（pass=25 / fail=0），证明稳定（要求 ≥20 次）。
- 注入反证（证明语义未降低、断言对真实泄漏仍敏感）：临时把 `telemetry.ts` 的 `sanitizeProps` 两道过滤（白名单键检查 + 禁用词检查）绕过，模拟实现真的漏出敏感值到 props——重跑该用例 → **RED**，精确报 `expected '[{"level_id":"7","guest_token":"GUEST…' not to contain 'GUEST_SECRET'`（INJECT_EXIT=1）。还原后 `telemetry.ts` SHA256 `D93170CA68E6ECF7A20FAF3D75967795E3F0BA0CE6920AC9963B31EAF2973209` 与注入前一致、`git diff` 为空。
- 还原后定向重跑：11 passed，EXIT=0。

## 门禁（全部通过）

- `npm run type-check:test`（tsc --noEmit -p tsconfig.vitest.json）→ EXIT=0。
- `npm test`（全量，307 files / 2723 tests）→ **306 passed | 1 skipped，2721 passed | 2 skipped**，EXIT=0。
- `node scripts/check-docs-integrity.mjs`（仓库根）→ 失效 0，DOCS_EXIT=0。

## 边界

- 仅改 `src/utils/telemetry.test.ts`（测试作用域修正），未改 `telemetry.ts` 生产实现、未改事件白名单/裁剪规则。
- 未 git add / commit / push，未触碰 `.local_keys`，未跨子项目改动。
