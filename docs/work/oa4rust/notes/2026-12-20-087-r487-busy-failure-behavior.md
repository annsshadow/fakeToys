# R487 补完：busy 防重入 + 失败原文（t683）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 范围：`R487.startProcess.behavior.test.ts`（新增 2 条用例）+ 本 note。
- 说明：**it3 本轮仍未做**（见 §4）。

## 1. 关键修复点

上一轮 busy/失败用例红是因为点错了元素：`@click="pickProcess(p)"` 挂在列表里的 `<button class="process-item">`（`StartProcessView.vue:28-37`）上，点在 `<li>` 上不会触发子元素的事件处理器。改点 `.process-item` 后，标题输入框 `input[aria-label="事项标题"]` 正常出现。

## 2. 新增行为用例（现 6 个）

- **busy 防重入**：`startWork` 延迟 120ms，双击「发起流程」→ `startWorkCalls` 恰好 1 条。
- **失败原文**：`startWork` 拒绝 → `[data-testid="start-submit-error"]` 含服务端原文「发起被拒绝」。

实跑：`6 passed`。

## 3. 注入证明与格式无关证明

**注入**（去掉 busy 守卫 `if (submitting.value) return`）：

```
AssertionError: expected [ { id: 'p-1', title: '标题一' }, …(1) ] to have a length of 1 but got 2
Tests  1 failed | 5 passed (6)
inject_restore_equal=True（视图 SHA256 还原一致）
```

**格式无关**（`:disabled="submitting"` 改单引号）：

```
AssertionError: 按钮未禁用: expected '<template>...' to contain ':disabled="submitting"'
Tests  1 failed | 9 passed (10)   （契约红，行为用例绿）
format_restore_equal=True
```

## 4. it3 未做（如实）

it3 要求：api 零直连、附件走 `contentCenterService.uploadFile`、`XformRuntime` 渲染与 `v-model`、`startWork` 先于 `saveWorkData`。
需要 `getFormDefinition` 返回一个能被 `parseFormDefinition` 接受的真实表单定义（含模块/附件字段），并 mock 上传，才能走到这些分支；本轮未完成。下一轮可直接给 `getFormDefinition` 固定一份 `{modules:[...]}` 数据，并在 `startWork` 里记录时间戳与 `saveWorkData` 比较先后。

## 5. 冗余

未确认冗余项（it3 未完成前无法判断覆盖关系）。

## 6. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| 定向 vitest（R487 两文件） | 0 | 全绿 |
| `pnpm typecheck` | 0 | 全包通过 |
| `pnpm exec vitest run`（全量） | 0 | 2697 passed |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |
