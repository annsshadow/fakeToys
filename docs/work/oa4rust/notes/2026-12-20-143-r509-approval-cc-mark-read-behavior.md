# R509.approvalCcMarkRead：契约断言转行为断言（t805，note 088 分诊表 #14）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/views/R509.approvalCcMarkRead.contract.test.ts`（原 158 行 / 6 it / 11 类断言）
- 判据：note 083/084/085/086（源码文本断言 → 真挂载 DOM/调用断言）
- 本次不改 note 088 / note 134（captain 统一批量标注）；138/139/140/141/142 已被并行 agent 占用，故用 143。

## 1. 原断言清单与逐条判断

| 原 it | 断言 | 类型 | 处置 | 覆盖者 |
|---|---|---|---|---|
| 1 L94 | `facadeGuard(FACADE_SRC).toBe(true)` | 源码文本正则守卫 | 删除 | it1 门面运行时真发 PUT + 外部注入反证 |
| 1 L95 | `facadeGuard(replace markCcRead→Renamed).toBe(false)` | 内存变异元测试 | 删除 | 外部注入反证（PUT→POST） |
| 1 L96 | `facadeGuard(replace PUT→POST).toBe(false)` | 内存变异元测试 | 删除 | 外部注入反证 |
| 1 L99/100 | `aBlock.toContain('listMyReads:')`/`'read/list/my/paging/'` | 源码文本 | 删除 | 新 it2：门面运行时真发 GET 断言 |
| 3 L110 | `toContain('@click="markRead(row)"')` | 模板接线 | 删除 | it3 真挂载点按钮→真发 PUT+invalidate |
| 3 L111 | `toContain(':disabled="!!markingId"')` | 模板接线 | 删除 | it6 DOM 断言 button.disabled |
| 3 L112 | `toContain("markingId === row.id ? '标记中…' : '标记已读'")` | 模板文案 | 删除 | it6 DOM 断言按钮文案切换 |
| 3 L113 | `toContain('if (markingId.value) return')` | 源码逻辑 | 删除 | it6 busy 防重入（点两次只发一次 PUT） |
| 3 L114 | `toContain('await approvalTaskService.markCcRead(id)')` | 源码接线 | 删除 | it1/it3 真发 PUT |
| 3 L115 | `toContain("response?.data?.value !== true")` | 源码逻辑 | 删除 | 新 it5：value=false→显示未确认失败、不重拉 |
| 3 L116 | `toContain("invalidateQueries({ queryKey: ['r29','approval','cc'] })")` | 源码接线 | 删除 | it3 断言 H.invalidated |
| 3 L117 | `toContain("markError.value = describeListError(...)")` | 源码接线 | 删除 | it4 显示后端原文 |
| 3 L119 | `toContain('<AsyncState v-if="markError"')` | 模板接线 | 删除 | it4 DOM 含错误文案 |
| 3 L120 | `toContain('本列表只含未处理的待阅记录…')` | 模板文案 | 删除 | 新 it7 DOM 含该文案 |
| 3 L121 | `not.toContain('已读状态按记录 xread 显示')` | 负面文案守卫 | 删除 | 新 it7 DOM 不含该文案 |
| 2/4/5/6 | 运行时调用/DOM 断言 | 真行为 | 保留 | — |

原 6 it（其中 it1/it3 为源码断言）→ 7 it 全行为断言：it1 门面 PUT+编码、it2 门面 listMyReads GET、it3 点击→PUT+invalidate、it4 type=error 显示原文、it5 value!=true 不伪造成功、it6 busy 防重入+DOM 文案/禁用、it7 静态口径。

## 2. 注入反证（改坏行为，不是格式）

把 `domainFacades.ts:164-165` 的 `markCcRead` 中 `api.put(...)` 改成 `api.post(...)`：

```
FAIL it1：expected [ { verb: 'post', … } ] to deeply equal [ { verb: 'put', … } ]
FAIL it3：expected [] to deeply equal [ { verb: 'put', … } ]
FAIL it4：expected '抄送我的…' to contain '标记已读失败：read not found'
FAIL it6：expected +0 to be 1
 Test Files  1 failed (1)   Tests  4 failed | 3 passed (7)
```

还原：domainFacades.ts SHA256 `A337BA11D8C554EDEF16C631572951F0048FBD2D9974D5203744001E99D95AAA` MATCH=True。
此注入即被删 it1/it3 的元测试覆盖者（外部改产品代码 → 行为用例红，而非测试内内存 replace）。

## 3. 格式无关证明（只改空白/引号）

把 `ApprovalCcView.vue:32` 的 `@click="markRead(row)"` 改成 `@click = 'markRead(row)'`（加空格 + 双引号→单引号，Vue 模板等价）：

```
OLD_CLICK_NEEDLE=False     ← 原 it3 的 toContain('@click="markRead(row)"') 必红
 Test Files  1 passed (1)  ← 新行为族仍绿
      Tests  7 passed (7)
```

还原：ApprovalCcView.vue SHA256 `3748D1AE3F634D225F4799866BAC1A7005DAF56306C0476F3F0AFC98C834FCE8` MATCH=True。

## 4. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `pnpm exec vitest run apps/desktop/src/views/R509.approvalCcMarkRead.contract.test.ts` | 0（7 passed） |
| `pnpm typecheck`（整仓） | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 5. 纪律与限制

- 只改该族测试 + 本 note；产品代码注入/格式改动均按 SHA256 还原一致；未碰 .local.keys；未做 git 操作。
- 未编辑 note 088 / note 134（按任务要求由 captain 统一标注）。
- it5（value!==true）是新增的行为覆盖：原 it3 只有源码文本断言 `toContain("response?.data?.value !== true")`，现改为真挂载后断言错误文案与不重拉，行为等价且可证伪。
