# laiyipao admin 后台逐页行为审计（t489）

- 日期：2026-12-19
- 范围：`laiyipao/admin/src/views` 全部 14 页（Battles/Content/Dashboard/Defenses/Economy/Equipment/Levels/Login/Recomputes/Retention/Seasons/Skills/Users/Wiki）+ `components/` 关键组件。
- 口径：五类判据（静默失败 / 加载态残留 / 假成功 / 空错态缺失 / 无防重），**不把「页面能打开」当可用**。
- 结论：**未发现真缺陷，零改动**。逐页证据如下。

## 1. 扫描方法（确定性，非按命名猜）

1. 按函数体（大括号配对）扫：`X.value = true` 是否有同函数 `= false`（加载态残留）；写门面调用是否有 busy 守卫或在途早退（无防重）。
2. `catch` 体去注释后为空 / 只有 `console.*` / 只 `return 常量` → 静默失败候选，再人工读上下文。
3. 「成功提示」候选：含 `ElMessage.success` 且有 `await`，再结合 API 客户端是否对非 2xx 抛错判定假成功。
4. 空/错态：逐页检查 template 是否有 `error` 分支与空态文案。
5. 防重真伪：对每个 busy 旗标核对「置位 → finally 复位 → 按钮/对话框绑定」。

API 客户端语义（判假成功的前提）：`admin/src/api/client.ts:5` 明确「非 2xx 一律抛 ApiError」，`:192-201`、`:242-257` 对坏 JSON/HTTP 错误/网络错误都抛错。因此 `await 请求; ElMessage.success(...)` 不会在失败时提示成功。

## 2. 逐页表格（页面 → 判据 → 结论 → 证据）

图例：`L` 加载态、`E` 错误态、`∅` 空态、`B` 防重、`C` 失败反馈（catch 里可见的反馈数）。数字是用上面脚本对当前字节的实测（行号会漂移，以函数/旗标名为准）。

| 页面 | 静默失败 | 加载态残留 | 假成功 | 空/错态 | 无防重 | 证据 |
|---|---|---|---|---|---|---|
| BattlesView | 无 | 无 | 无 | 有 | 无 | L 1/1；E 2；∅ 19；B 1；C 6 |
| ContentView | 无（1 处有意兜底） | 无 | 无 | 有 | 无 | L 2/2；E 8；∅ 23；B 5；C 19；ContentView.vue:292 `catch {}` 有注释「各加载函数已分别报错；这里兜底避免未处理拒绝」 |
| DashboardView | 无 | 无 | 无 | 有 | 无 | L 1/1；E 2；∅ 6；B 1；C 1 |
| DefensesView | 无 | 无 | 无 | 有 | 无 | L 1/1；E 4；∅ 15；B 1；C 6 |
| EconomyView | 无 | 无 | 无 | 有 | 无 | L 1/1；E 4；∅ 16；B 1；C 8 |
| EquipmentView | 无 | 无 | 无 | 有 | 无 | L 1/1；E 2；∅ 8；B 1；C 1 |
| LevelsView | 无（1 处解析守卫） | 无 | 无 | 有 | 无 | L 2/2；E 4；∅ 19；B 5；C 6；LevelsView.vue:280 `JSON.parse` 失败返回 null，调用方展示校验错误 |
| LoginView | 无 | 无 | 无 | 有 | 无 | L 1/1；B 1；LoginView.vue:70-71 `errMsg.value = (e as Error).message` + 模板 `<el-alert type="error">`（:112-114） |
| RecomputesView | 无 | 无 | 无 | 有 | 无 | L 2/2；E 2；∅ 14；B 3；C 4 |
| RetentionView | 无 | 无 | 无 | 有 | 无 | L 1/1；E 2；∅ 2；B 1；C 1 |
| SeasonsView | 无 | 无 | 无 | 有 | 无 | L 1/1；E 2；∅ 2；B 1；C 2 |
| SkillsView | 无 | 无 | 无 | 有 | 无 | L 1/1；E 2；∅ 9；B 2；C 3 |
| UsersView | 无（2 处非缺陷） | 无 | 无 | 有 | 无 | L 2/2；E 2；∅ 24；B 2；C 9；UsersView.vue:207 非 JSON 原因原样展示；:300-305 取消与失败已分开（`isCancel(e) return`，否则 `ElMessage.error`） |
| WikiView | 无 | 无 | 无 | 有 | 无 | L 1/1；E 2；∅ 36；B 1；C 1 |

四类计数：**加载态残留 0、写路径无 busy 0、真吞错 catch 0（4 处候选全部有意）、成功提示无结果判定 0**（43 条「成功提示」候选经分类：剪贴板复制、导出下载、或 `await` 之后（客户端非 2xx 已抛错））。

## 3. 假成功候选的分类（43 条）

- 剪贴板类（`copyReplayHash` / `copyBattleId` / `copyAnnBody` / …）：提示的是 `navigator.clipboard` 的结果，与后端无关。
- 导出类（`onExportCsv` / `onExportOrdersCsv` / `onExportAnnouncements` / …）：提示的是本地 Blob 下载完成。
- 写操作类（`submitAnnouncement` / `onToggleAnnPublished` / `onDeleteAnn` / `submitCodeBatch` / `onDeleteDefense` / `patchShop` / `moveShopItem` / `toggleOnSale` / `toggleEnabled` / `submitEdit` / `onRegen` / `saveWaves` / `rebuildWavesFromGenerator` / `onReconcile` …）：均为 `await api...` 成功返回后才提示；`api/client.ts` 对非 2xx 抛 `ApiError`，catch 里都有 `ElMessage.error`/错误 ref，故不是「无论结果都提示成功」。

## 4. 待办清单（产品规则不明 / 未改）

- 无新的产品规则不明项。既有的只读守卫/危险操作确认已由 t31/t32/t48 覆盖（本单不重复报）。

## 5. 注入反证（审计判据有牙）

不改仓库：把 `BattlesView.vue` 复制到临时目录并把第一个 `catch` 体清空，用同一判据扫描：
```
原文件吞错 catch: []
注入后（临时副本）吞错 catch: [171]
```
即：原文件 0 条，注入后精确点名第 171 行；临时副本随即删除。

## 6. 门禁

| 命令 | 结果 |
|---|---|
| `cd laiyipao/admin && npx vitest run`（全量） | EXIT=0：Test Files 93 passed (93) / Tests 1034 passed | 2 skipped (1036) |
| `cd laiyipao/admin && pnpm type-check`（vue-tsc --noEmit） | EXIT=0 |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

未碰 `.local.keys`，未 git add/commit/push。
