# t229 Analysis 空态守卫补强（撤销初值必须 RED）

> 五段式台账：改动 / 依据 / 验证 / 结果 / 遗留风险。

## §1 元数据

| 字段 | 值 |
|---|---|
| 任务 | t229（timeline tree-3cdad65818f4113b） |
| attempt | 50db6bdb-d848-45de-bede-5359189cef61 |
| 执行主体 | aug-owner（DeepSeek Harness AgentTeams 成员） |
| 日期 | 2026-12-23（Asia/Shanghai） |
| 父提交 | 534eebc284d435c78605b693da875adb4ea264a6（反证 worktree 的固定提交也是它） |
| 判定 | 守卫改写后：只撤初值 RED、整体撤销 RED、现行代码 GREEN；未改生产逻辑 |

## §2 依据与范围

依据：t229 任务描述（t230 的补强要求）与 t3 台账 `augmentor-t3-analysis-empty-state.md`。

问题：t3 的「取数中不闪假空态」用例先 `await waitFor(getDataFiles 被调用)` 再查 DOM。那一刻 effect 早已把 `filesLoading` 置 true，所以把 `useState(true)` 撤回 `useState(false)` 仍然 2 passed——守卫对「首帧闪空态」零保护力。

写域：`augmentor/**`，只改测试与必要夹具，不改生产逻辑。未触碰 `oa4rust/`、`laiyipao/`。

## §3 改动

- `web/src/pages/Analysis.test.tsx`（唯一产品侧改动文件）：
  - 改写 `Analysis 文件列表空态（t3）` 的第二条为 `取数中不闪「没有数据集」的假空态（含首帧）`：
    - 拦截 `Node.prototype.appendChild` / `insertBefore`，在节点**插入时刻**记录文本；`render` 返回后立刻在 `finally` 里还原。理由：首帧空态在同一次 `act` 里就被 effect 覆盖，事后查 DOM 看不到；`MutationObserver` 的回调也只在覆盖之后才拿到记录（实测两种做法都抓不到，见 §4）。
    - 断言：请求未完成前 `flashes` 必须为空（首帧也不许渲染空态）；随后才 `resolveFiles({ files: [] })` 并断言空态出现（只在请求完成后才允许）。
    - 结尾把 `getDataFiles` 夹具复原为默认 resolved 值：`afterEach` 只 `clearAllMocks` 不重置实现，否则后续用例选不到文件。

## §4 验证

- 反证 worktree：`git worktree add $TEMP\t229-guard HEAD --detach`（固定提交 534eebc28），`node_modules` 用 junction 指回主树，只替换本测试文件。
  - 反证一（只撤初值 `useState(true)→false`）：**RED**。`AssertionError: expected [ '还没有可分析的数据集', …(2) ] to deeply equal []`；`Tests 1 failed | 41 skipped`。
  - 反证二（再撤渲染条件 `!filesLoading &&`）：**RED**。`expected document not to contain element`；`Tests 1 failed | 41 skipped`。
  - 还原两处生产代码后同一 worktree：**GREEN**（`1 passed | 41 skipped`），随后删除 worktree。
- 主树 GREEN：`Analysis.test.tsx` 42 passed；三套 Analysis（`.test` / `.loadRace` / `.staleResult`）合计 **44 passed**。
- `tsc -p tsconfig.json --noEmit` EXIT 0；`eslint Analysis.test.tsx` EXIT 0。

## §5 结果

守卫改写后三重对照全部符合预期，**生产逻辑零改动**（`web/src/pages/Analysis.tsx` 一行未改，唯一产品侧改动是 `Analysis.test.tsx`）：

- 只撤初值（`useState(true)→false`）：**RED** —— 首帧空态在插入时刻被记录，`expected [ '还没有可分析的数据集', …(2) ] to deeply equal []`。
- 再撤渲染条件（`!filesLoading &&`）：**RED** —— `expected document not to contain element`。
- 还原两处生产代码：**GREEN** —— 反证 worktree `1 passed | 41 skipped`；主树 `Analysis.test.tsx` 42 passed，三套 Analysis（`.test` / `.loadRace` / `.staleResult`）合计 **44 passed**。
- `tsc -p tsconfig.json --noEmit` 与 `eslint Analysis.test.tsx` 均 EXIT 0。

## §6 遗留风险

1. 守卫在 render 期间临时改写 `Node.prototype`，属测试白盒手法；已用 `finally` 保证还原，但若同文件将来并行渲染需注意。另一条路（React 测试钩子观察提交）需要引入额外依赖，权衡后不取。
2. 该用例依赖空态标题字面量 `还没有可分析的数据集`；改文案时需同步本守卫。
3. vitest 配置对失败用例有 `retry x1`，RED 输出里两次尝试都失败，不是偶发。
