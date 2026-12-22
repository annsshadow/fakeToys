# R547.approvalFormDirty：契约断言转行为断言（t811，note 088 分诊表 #20）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/views/R547.approvalFormDirty.contract.test.ts`（原 187 行 / 9 it）
- 判据：note 083/084/085/086（源码文本断言 → 真挂载 DOM/调用断言）
- 编号：143 已被并行 agent 双重占用（r509/r527），故用 144。未编辑 note 088/134。

## 1. 原断言清单与逐条判断

| 原 it | 断言 | 类型 | 处置 | 覆盖者 |
|---|---|---|---|---|
| ① L112-116 | `guardDisabled(SRC)` + `toContain(':disabled="!actionable"')` + `toContain('data-testid="task-form-readonly-note"')` | 源码文本守卫 | 删除 | 新 it①（不可办理→2 输入框全 disabled + role=note 说明 DOM）+ 注入反证 |
| ② L118-122 | `guardDirtySave(SRC)` + `toContain('const formBaseline = reactive...')` + `toContain('if (value !== formBaseline[key]) changed[key] = value')` | 源码文本守卫 | 删除 | 新 it③（只回写脏字段 body）+ it④（无改动不调用）+ 格式无关证明 |
| ③ L124-132 | 真挂载：不可办理→全禁用 + 只读说明可见 | 真行为 | 保留→新 it①（加 role=note DOM 断言） | — |
| ④ L134-141 | 真挂载：可办理→可编辑 + 无只读说明 | 真行为 | 保留→新 it② | — |
| ⑤ L143-156 | 真挂载：只回写改过字段 | 真行为 | 保留→新 it③ | — |
| ⑥ L158-166 | 真挂载：全未改动不调用 saveFormData | 真行为 | 保留→新 it④ | — |
| ⑦ L170-174 | `noDisabled` 内存变异 → guardDisabled 判红 | 内存变异元测试 | 删除 | 外部注入反证（改 :disabled="false" → 新 it① 红） |
| ⑧ L176-180 | `noDirty` 内存变异 → guardDirtySave 判红 | 内存变异元测试 | 删除 | 格式无关证明（改 dirty 行空白 → 旧 needle 消失、新 it③/④ 仍绿）；脏检查行为由新 it③/④ 覆盖 |
| ⑨ L182-186 | `noEmptyText` 内存变异 → guardEmptyState 判红 | 内存变异元测试（且无正向行为） | 删除 | 新增新 it⑤（空表单真挂载 DOM 显示诚实文案 + 不伪造字段 + 仍可提交） |

原 9 it（3 源码守卫 + 3 运行时行为 + 3 内存变异元测试）→ 5 it 全行为断言：①不可办理禁用+role=note、②可编辑无说明、③只回写脏字段、④无改动不调用、⑤空表单诚实文案。

## 2. 注入反证（改坏行为，不是格式）

把 `ApprovalTaskDetail.vue:63` 的 `:disabled="!actionable"` 改成 `:disabled="false"`：

```
FAIL it①：AssertionError: expected false to be true  // inputs.every(i => i.disabled)
 Test Files  1 failed (1)   Tests  1 failed | 4 passed (5)
```

还原：ApprovalTaskDetail.vue SHA256 `CEE2F8DA0769ACFF78923BA1DCCD1B077DC01653FDD77CDAD5B3FB7B73BEA90A` MATCH=True。
此注入即被删 it①/⑦ 的覆盖者（外部改产品代码 → 行为用例红，而非测试内内存 replace）。

## 3. 格式无关证明（只改空白/引号）

两处同时改：
- `ApprovalTaskDetail.vue:63` `:disabled="!actionable"` → `:disabled = '!actionable'`（加空格 + 换引号，Vue 模板等价）
- `ApprovalTaskDetail.vue:284` `if (value !== formBaseline[key]) changed[key] = value` → `if ( value !== formBaseline[key] )  changed[key] = value`（加空格）

```
OLD_DISABLED_NEEDLE=False    ← 原 it① 的 toContain(':disabled="!actionable"') 必红
OLD_DIRTY_NEEDLE=False       ← 原 it② 的 toContain('if (value !== formBaseline[key]) changed[key] = value') 必红
 Test Files  1 passed (1)    ← 新行为族仍绿
      Tests  5 passed (5)
```

还原：ApprovalTaskDetail.vue SHA256 `CEE2F8DA0769ACFF78923BA1DCCD1B077DC01653FDD77CDAD5B3FB7B73BEA90A` MATCH=True。

## 4. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `pnpm exec vitest run apps/desktop/src/views/R547.approvalFormDirty.contract.test.ts` | 0（5 passed） |
| `pnpm typecheck`（整仓） | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 5. 纪律与限制

- 只改该族测试 + 本 note；产品代码注入/格式改动均按 SHA256 还原一致（两次 MATCH=True）；未碰 .local.keys；未做 git 操作。
- 未编辑 note 088/134。
- 新 it⑤（空表单诚实文案）是新增行为覆盖：原 it⑨ 只有源码守卫 + 内存变异，无正向行为断言；现改为真挂载后断言 `EMPTY_TEXT` 可见、无表单字段、审批动作仍提交，行为等价且可证伪。
- 源码证据（只读）：`ApprovalTaskDetail.vue:63` input `:disabled="!actionable"`；`:65` role=note 说明；`:67` 空表单诚实文案；`:274-285` formBaseline/dirtyFormValues；`:498-507` saveChangedFormValues（只回写脏键 + 恢复快照）；`:265-271` formFields 从 formData/form/data 派生，空对象→[]。
