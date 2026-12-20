# R601.documentPublishTime 断言收口（t837）

- 任务：t837，attempt 2 `0cb8d19c-6361-4b61-b317-d74db34f033d`。
- 对象：`oa4rust/frontend/apps/desktop/src/views/R601.documentPublishTime.contract.test.ts`（note 088 分诊表行；目标视图 `ContentDetailView.vue`，`git ls-files` 确认存在，254 行内容 / 288 行文件，`git status` 无同文件冲突）。
- 结论：14 个 it / 33 个 `expect` 调用 → 9 个 it / 27 个 `expect`；删除 5 个内存变异元测试，3 个原意改为真挂载行为，0 条源码断言保留。

## 一、原断言清单与去向

| 原 it | 行号 | expect 数 | 性质 | 去向 |
| --- | --- | --- | --- | --- |
| ① 源码：发布时间在创建时间之后、概要分区内、dt/dd 成对、限定 document | 151-159 | 4 | 源码文本 | 改为真挂载 DOM：概要分区内 `.kv dt` 顺序（创建时间 < 发布时间）且 `ddFor('发布时间')` 可查；document 域限定由 ④ 覆盖，取值由 ②⑨⑩ 覆盖 |
| ② document 域挂载：微秒串 → 分钟精度 | 161-167 | 2 | 真挂载 | 保留 |
| ③ 空值诚实：缺失/空串 → 「—」 | 169-178 | 4 | 真挂载 | 保留 |
| ④ 非文档来源不渲染发布时间行 | 180-186 | 1 | 真挂载 | 保留 |
| ⑤ 既有内容零改动：domain-note、StatusTag、审核轨迹、操作入口 | 188-194 | 5 | 源码文本 | 改为真挂载 DOM/调用：note 原文、状态徽标非空、`[data-testid=review-audit-trail]`、`a[href="/content/documents"]`、点「刷新」后重新 `api.get('/document/…')` |
| ⑥ 取值改成 create_time → 守卫必红 | 198-201 | 2 | 内存变异元测试 | 删除；外部注入反证覆盖（见 §三） |
| ⑦ 空值伪造固定日期 → 守卫必红 | 203-206 | 2 | 内存变异元测试 | 删除；同上 |
| ⑧ 非文档来源也渲染 → 域守卫必红 | 208-211 | 2 | 内存变异元测试 | 删除；同上 |
| ⑨ 只给 snake_case publish_time 必须渲染 | 223-228 | 1 | 真挂载 | 保留 |
| ⑩ 只给 camelCase publishTime 仍渲染 | 230-235 | 1 | 真挂载 | 保留 |
| ⑪ 两键都缺失/空串 → 「—」 | 237-246 | 4 | 真挂载 | 保留 |
| ⑫ 取键改回只认 camelCase → 回归用例必红 | 248-252 | 2 | 内存变异元测试 | 删除；同上 |
| ⑬ category_name 空串/空白 → 栏目「—」 | 279-281 | 1 | new Function 求值模板表达式 | 改为真挂载：`category_name='   '` → 「—」；有值原样；类时间值不被格式化 |
| ⑭ 兜底改回纯 ?? → 栏目用例必红 | 283-287 | 2 | 内存变异元测试 | 删除；同上 |

## 二、测试方案

沿用原文件的 mock（`@oa4rust/sdk` 记调用、`@tanstack/vue-query` 的 `useQuery` 真执行 `queryFn`）与 `createApp(ContentDetailView).mount(host)` + `settle()`；`router-link` 用 `<a :href="to">` 桩，所以返回列表入口可在 DOM 断言。新增 ⑤ 的刷新断言：清空 `H.calls` 后点「刷新」，`settle()` 后再断言 `api.get('/document/…')` 被调用。

## 三、注入反证

`ContentDetailView.vue` 的栏目兜底 `…trim() || '—'` → `…trim()`：

- 只有 ⑬ 红：`AssertionError: expected '' to be '—'`；其余 8 条绿。
- 还原后 SHA256 `479BD5385C52A18C8392DA5F045CE7C570570D368BE6F7B71780376DBA3D9B4C` 前后一致，`git status` 对该文件无输出。

## 四、格式无关证明

把模板 `>发布时间<` 改成 `>  发布时间  <`（只改空白）：

- 旧测试（HEAD 版临时拷入同目录）：14 个里 **4 failed**（①⑥⑦⑫，均为依赖源码字符串的断言）。
- 新测试：9 passed。
- 视图从备份还原，SHA 同上，临时旧测试已删除。

## 五、门禁

- `npx vitest run src/views/R601.documentPublishTime.contract.test.ts`：9 passed。
- `npx tsc --noEmit`（apps/desktop）：exit 0。
- `node scripts/check-docs-integrity.mjs`：exit 0（58 份 solutions、失效 0、tracked 7542）。
- 未 `git add`/commit/push；未碰 `.local.keys`；未编辑 note 088 / note 134。
