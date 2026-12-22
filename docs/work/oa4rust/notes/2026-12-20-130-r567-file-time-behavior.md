# R567 文件空间更新时间：源码取函数体 + new Function → 真挂载行为测试（t776）

- 尝试：attempt 2，`attempt_id = 3c401f9b-16a4-4bac-9731-d2008e0e42bb`
- 盘点行：note 088 第 115 行 `apps/desktop/src/views/R567.fileTimeDisplay.contract.test.ts`（对象 ContentFilesView.vue，1 条源码断言，P1，可行为化=部分）
- 选择理由：更新时间是用户直接看到的列；同一视图已有真挂载先例（`src/contracts/R119.fileUpdateTime.contract.test.ts` 挂载 ContentFilesView）；旧文件用正则取 `fileTimeText` 函数体再 `new Function` 执行，外加模板字符串接线与 3 条内存变异元测试。
- 在途检查：`.agent-teams/evolution-continuous/team.json` 当时仅 t766（srv-oc2，服务端）与 t776（本单）在途，无前端文件重叠；`git status --porcelain -- oa4rust/frontend` 为空。

## 逐条判断（旧文件的 8 个 it）

| 旧断言 | 处理 |
| --- | --- |
| 基线：函数可定位、`{{ fileTimeText(f) }}`、抽屉接线 | 删。挂载用例分别覆盖表格单元格与抽屉文本。 |
| ① 微秒+时区 → 分钟级 | 转行为：读取第 3 列单元格，`toBe('2026-12-10 23:40')`。 |
| ② 空串 → 「—」 | 转行为：同一单元格 `toBe('—')`。 |
| ③ 纯空白 → 「—」 | 转行为：同上。 |
| ④ uploadTime 回落 | 转行为：同上。 |
| ⑤⑥⑦ 内存变异元测试 | 删。变异由本单的注入反证在视图外完成（见下），元测试只自证 `new Function` 机制。 |
| 抽屉 `selectedFile ? … : '—'` 守卫 | 可达部分（选中文件的抽屉文本）转行为；`null` 分支因模板 `v-if="selectedFile"` 在 DOM 不可达，保留 1 条源码正则断言并写明理由。 |

## 测试

文件仍是 `apps/desktop/src/views/R567.fileTimeDisplay.contract.test.ts`，3 个 it：

1. 表格：微秒+时区 → 分钟级；空串 / 纯空白 / 缺字段 → 「—」；uploadTime 回落。
2. 抽屉：选中文件后 `更新时间：2026-12-10 23:40`；无任何时间的文件 `更新时间：—`。
3. 抽屉 null 兜底（源码，理由见上）。

说明：期望值是本机时区（Asia/Shanghai）下的渲染结果，与旧测试同口径，本单未改变时区假设。

## 注入反证

- 注入：`ContentFilesView.vue` 的 `fileTimeText` 去掉 `.trim()`（`String(row.updateTime ?? row.uploadTime ?? '').trim()` → 不 trim）。
- 结果：3 个用例中仅第 1 个红：`AssertionError: 纯空白应显示「—」: expected '' to be '—'`；抽屉两条仍绿。
- 还原后 SHA256 前后一致：`00C462AAE8D87F45F0187CDF3C673337388D5A11C4405785162F0EB8D4B698F5`。

## 格式无关证明

- 只改空白：模板 `{{ fileTimeText(f) }}` → `{{  fileTimeText(f)  }}`。
- 旧测试（HEAD 版，临时拷入同目录运行后删除）：基线用例红，`expected '<script setup lang="ts">…' to contain '{{ fileTimeText(f) }}'`。
- 新测试：3 passed。
- 视图已从备份还原，SHA256 同上；临时文件已删。

## 门禁

- 定向 `npx vitest run src/views/R567.fileTimeDisplay.contract.test.ts` → 3 passed。
- `npx tsc --noEmit`（apps/desktop）→ exit 0。
- `node scripts/check-docs-integrity.mjs` → exit 0。
- 未 `git add`/commit/push；未碰 `.local.keys`。
