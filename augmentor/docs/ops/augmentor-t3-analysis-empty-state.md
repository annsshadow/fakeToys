# t3 数据分析页空态死路（无数据时只有空下拉）

> 五段式台账：改动 / 依据 / 验证 / 结果 / 遗留风险。

## §1 元数据

| 字段 | 值 |
|---|---|
| 任务 | t3（timeline tree-3cdad65818f4113b） |
| attempt | 7ee3cb66-0235-48d9-abfe-6a54f0da173b |
| 执行主体 | aug-owner（DeepSeek Harness AgentTeams 成员） |
| 日期 | 2026-12-23（Asia/Shanghai） |
| 父提交 | 提交前复核 `git rev-parse HEAD` |
| 判定 | 空态指引 + 刷新闭环；vitest RED→GREEN；真浏览器「空态 → 有数据 → 刷新 → 选中分析」全链路通过 |

## §2 依据与范围

依据：t2 独立验收结论第 ⑦ 条「11 路由全部渲染、无错误边界（数据分析页在无数据时只有空下拉，UX 小项）」，证据 `.workbuddy/augmentor-evidence/t2/analysis-route.png`。

问题：`Analysis.tsx` 在文件列表为空时只渲染一只空 `Select`，页面没有任何去处说明，用户落在死路上；且 `filesLoading` 初值为 `false`，即便补了空态也会在首次取数完成前先闪一帧假「没有数据集」。

写域：`augmentor/**`。未触碰 `oa4rust/`、`laiyipao/`。

## §3 改动

- `web/src/pages/Analysis.tsx`：
  - `filesLoading` 初值 `false → true`（进页面必然自动取一次列表，初值即「取数中」，杜绝假空态闪帧）。
  - 列表为空且不在取数、无错误时渲染 `Alert`：「还没有可分析的数据集 / 先到「数据管理」上传或生成数据集，再回来刷新列表。」+「刷新列表」按钮（就地重取，保留错误态自己的 Alert 与重试）。
- `web/src/pages/Analysis.test.tsx`：新增 `describe('Analysis 文件列表空态（t3）')` 两条用例：空列表出去处指引且不渲染统计卡；取数中不闪假空态。

## §4 验证

- RED：临时撤下 `Analysis.tsx` 改动（`git stash push` 只含该文件）后跑新用例 → **1 failed | 1 passed**（指引用例红）。
- GREEN：恢复后 `Analysis.test.tsx -t 文件列表空态` → 2 passed；三套 Analysis 文件 → **44 passed**；`tsc --noEmit` EXIT 0；`eslint Analysis.tsx Analysis.test.tsx --max-warnings 0` EXIT 0。
- 真浏览器（bcdp，ego 通道；隔离第二实例：临时配置 `data_roots=<临时空目录>`、API 8011、Vite 5173 指 `VITE_API_BASE`，不碰共享 8000 与真实 data/）：
  1. `/analysis` 首载 → 空态 Alert 与刷新按钮可见（截屏 `.workbuddy/augmentor-evidence/t3/00-empty-state.png`）；
  2. 点「刷新列表」（仍空）→ 空态仍在、无报错；
  3. 往临时根放入 `demo_data.json` → 再点「刷新列表」→ 空态消失；
  4. 打开下拉选中 `demo_data.json` → 真实 `GET /api/analyze/demo_data.json 200`，统计卡渲染 总数据量 5 / 平均长度 13.6 / 唯一词数 5 / 去重移除数 0（截屏 `01-loaded-after-refresh.png`）；
  5. 隔离 API 日志：5× `GET /api/data/list 200` + 1× `GET /api/analyze/demo_data.json 200`。
- 收尾：临时 API/Vite 停止、临时目录与配置删除、浏览器回 `about:blank`；浏览器令牌已释放。

## §5 遗留风险

1. 空态指引里的「数据管理」是纯文本，不是可点击路由链接——`Analysis` 在测试中独立渲染（无 Router），加 `<Link>` 牵动测试装置；如需一键直达属下一个 UX 项。
2. 该空态只在 `files.length === 0` 时出现；文件列表非空但分析失败仍走原 `loadError` Alert + 重试。
3. 其余页面相同的「空下拉死路」模式未逐一排查（本任务只闭环 t2 明确记录的数据分析页）。
