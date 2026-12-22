# OrganizationSelector.ariaState 断言收口

- 日期：2026-12-20
- 任务：t840（attempt 2，attempt_id `ee9edbb9-7251-48b2-bfd6-67e26dd8fdbc`）
- 目标文件：`oa4rust/frontend/packages/ui/src/components/OrganizationSelector.ariaState.contract.test.ts`（21 行 / 2 断言 / 0 变异）
- 被测源码：`oa4rust/frontend/packages/ui/src/components/OrganizationSelector.vue`

## 一、断言清单（改前）

| # | 行 | 断言 |
| --- | --- | --- |
| ① | 15 | `expect(typeButton).toMatch(/:aria-pressed="activeType === type"/)`（源码正则：type-button 模板） |
| ② | 19 | `expect(resultItem).toMatch(/:aria-pressed="isSelected\(item\)"/)`（源码正则：result-item 模板） |

`git ls-files` 确认文件存在；`git status` 对该文件无输出（无同文件冲突）。

## 二、判断表

| # | 原意 | 判定 | 处理 |
| --- | --- | --- | --- |
| ① | type-button 用 aria-pressed 暴露当前激活类型 | 模板接线，可由 DOM 覆盖 | 改为真挂载：初始「组织」true/「人员」false；点「人员」后翻转；再搜索断言 searcher 收到 `('person', '张三')`（证明 aria-pressed 反映的是真实 activeType，而非写死） |
| ② | result-item 用 aria-pressed 暴露是否已选 | 模板接线，可由 DOM 覆盖 | 改为真挂载：searcher 返回两项，搜索后均 false；点第一项 → true 且「已选择」多一条；再点 → false 且清空 |

无 jsdom 无法断言的项；0 条源码断言保留；无变异元测试。

## 三、测试与结果

- 文件：同路径（整体重写）。
- harness：`@vitest-environment jsdom` + `createApp` 真挂载；父组件用 `ref` 回写 `modelValue`（受控），自定义 `searcher` 用 `vi.fn`，不触网。
- 改前原文件为源码断言，无法直接给出「行为测试」的 RED；精确性由下面的注入反证承担。
- 改后：`2 tests passed`。

## 四、注入反证

| 注入 | 结果 | SHA256 |
| --- | --- | --- |
| `:aria-pressed="activeType === type"` → `:aria-pressed="false"` | 仅①红：`AssertionError: expected 'false' to be 'true'`；②绿 | 还原后 `8878E8E0F4A1B214F0E9C0E010AB954FE75D8A62413AAE7461D0D01909F369C7` 与注入前一致 |
| `:aria-pressed="isSelected(item)"` → `:aria-pressed="false"` | 仅②红：`AssertionError: expected 'false' to be 'true'`；①绿 | 同上 |

## 五、格式无关证明

把模板 `:aria-pressed="activeType === type"` 改成 `:aria-pressed="activeType  ===  type"`（只动空白）：

- 旧测试（HEAD 版本临时副本 `_old_R840.ariaState.test.ts`）：1 failed（`expected '<button …' to match /:aria-pressed="activeType === type"/`）。
- 新测试：2 passed。
- 之后已 `git checkout` 级还原（用备份）并删除临时文件。

## 六、门禁

- 定向 vitest：`npx vitest run src/components/OrganizationSelector.ariaState.contract.test.ts` → 2 passed。
- typecheck：`packages/ui` `npx tsc --noEmit` → exit 0。
- docs-integrity：`node scripts/check-docs-integrity.mjs` → exit 0。

## 七、纪律

只改该族测试与本 note；未改 note 152（由 captain 统一批量标注）；未碰 `.local.keys`；未做任何 git 操作。
