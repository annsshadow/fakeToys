# Settings.saveGuard：源码断言转行为断言（t796）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/views/Settings.saveGuard.test.ts`（原 43 行，1 条源码断言族）
- 覆盖者 note：088 逐文件表 `Settings.saveGuard.test.ts` 行
- 判据：note 083/084/085/086（源码文本断言 → 真挂载 DOM/请求断言）

## 1. 原断言清单（行号）

| 行 | 断言 | 对象 | 能否行为化 |
|---|---|---|---|
| 20 | `expect(source).toContain('const saving = ref(false)')` | Settings.vue 源码 | 否（声明存在性），但被用例①②③运行时效果覆盖 |
| 22-33 | `persistBody()` 切片：守卫 `if (saving.value) return`、占用 `saving.value = true`、`finally` 复位、`= false` 只出现一次 | 源码切片 | **是**：重入 + 复位均为可观测行为 |
| 36-42 | 三个 `<button class="save-btn">` 各含 `:disabled="saving"` | 模板源码 | **是**：真 DOM disabled 可断言 |

原 2 个 it 全是源码文本断言，零真实挂载。

## 2. 处置

- 删除全部源码文本断言与 `readFileSync`/`persistBody()` 切片辅助。
- 新行为测试真挂载 `Settings.vue`，复用同目录 `Settings.real-config.test.ts`（t756）的
  `vi.mock('@oa4rust/sdk')` + `vi.mock('../utils/toast')` + `createApp` harness。
- 用可控 deferred gate 让 `POST /config` 挂起，断言三件事：

| 用例 | 断言 | 覆盖的原源码断言 |
|---|---|---|
| ① POST 挂起连点两次只 post 一次 | `H.posts.length===1` | `if (saving.value) return` 守卫 + 占用顺序 |
| ② settle 后按钮恢复可点 | pending 时 `disabled===true` → resolve 后 `disabled===false` | `finally` 复位 + `= false` 唯一 |
| ③ 三分组按钮 pending 态都 disabled | 切 basic/security/notify 三个 tab 断言 `disabled===true` | 三按钮 `:disabled="saving"` |

数据/控制流刻意让守卫缺失时用例①精确变红（`posts.length` 从 1→2），使断言可证伪。

## 3. 注入反证（改坏行为，不是格式）

把 `Settings.vue:146` 的 `if (saving.value) return` 删除（保留 `saving.value = true`）：

```
FAIL Settings.saveGuard.test.ts > ① POST 挂起时连点两次只发一次请求（重入守卫）
AssertionError: expected 2 to be 1 // Object.is equality
  - 1
  + 2
  ❯ Settings.saveGuard.test.ts:109:28    expect(H.posts.length).toBe(1)
 Test Files  1 failed (1)   Tests  1 failed | 2 passed (3)
```

还原：`Settings.vue` SHA256 `FC9792CC6CCA2158B3D7012C7AA7CBC63A03C57B04BBEBBE07FF3EC1A96CF53C` MATCH=True。

## 4. 格式无关证明（只改空白）

把三个按钮的 `class="save-btn" :disabled="saving"` 改成 `class="save-btn"  :disabled ="saving"`
（冒号后加空格，Vue 模板等价；旧字面 needle `:disabled="saving"` 不再出现）：

```
OLD_NEEDLE_PRESENT=False    ← 旧源码断言 `toContain(':disabled="saving"')` 必红
 Test Files  1 passed (1)   ← 新行为族仍绿
      Tests  3 passed (3)
```

按备份字节还原：`Settings.vue` SHA256 同 §3，MATCH=True。

## 5. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `pnpm exec vitest run apps/desktop/src/views/Settings.saveGuard.test.ts` | 0（3 passed） |
| `pnpm typecheck`（整仓） | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 6. 限制与纪律

- 只改该测试 + note 088 对应行 + 本 note；未改产品代码（注入/格式改动均按 SHA 还原）。
- 未碰 `.local.keys`，未做 git add/commit/push。
- 用例②的 `finally` 复位只能从 DOM 可点性推断，无法直接断言"finally 块"这一语言结构——这是行为断言的固有边界，但重入守卫的运行时效果已被完整覆盖。
