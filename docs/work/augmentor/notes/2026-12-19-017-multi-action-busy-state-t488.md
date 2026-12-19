# 多动作共用忙态收尾：System 两组 + DataManagement 读写共用（T488）

- 日期：2026-12-19
- 范围：`augmentor/web/src`（React），沿用 t484 在 Quality 页留下的模式。
- 性质：先写同形可证伪用例，只有实测变红的页面才改。
- 改动面：`pages/System.tsx`、`pages/System.backup.test.tsx`、`pages/System.ops.test.tsx`、
  `pages/DataManagement.tsx`、`pages/DataManagement.transform.test.tsx`。

## 1. 页面 → 动作组 → 判定 → 证据

| 页面 | 忙态 | 动作组 | 判定 | 证据 |
|---|---|---|---|---|
| `Quality` | `busy` | 10 只质量动作 | 已由 t484 修（Set） | `Quality.test.tsx` 的并发用例 |
| `System` | `busy` | 备份 create / restore / delete / verify / cleanup | **缺陷，已修** | 新用例「两只备份动作并发…」在旧实现上红（§2.1） |
| `System` | `opsBusy` | monitor / auto-test / migrate / stream | **缺陷，已修** | 新用例「两只运维动作并发…」在旧实现上红（§2.2） |
| `DataManagement` | `loading` | **列表读**（loadDataList）+ 8 只写动作 | **缺陷，已修**：列表读拆成 `listLoading` | 新用例「列表重取先回时…」在旧实现上红（§2.3） |
| `Analysis` | `loading` | 11 只分析动作 | **不是缺陷**：每个 `setLoading` 都在某个 handler 里，而它的按钮都绑 `loading={loading}` ⇒ antd 的 loading 按钮忽略点击，动作互斥 | `Analysis.tsx` 的 11 处 `loading={loading}`；无其它 `setLoading` 调用者 |
| `Settings` | `loading` / `cfgBusy` / `recommending` | save / validate / recommend 各占一只 | **不是缺陷**：没有共用组 | `Settings.tsx:471,657,410` |
| `Augmentation` | `running` | 进度轮询读 + 开始写 | **不是缺陷**：轮询只在 `progress >= 1` 时置 false（完成语义），不是忙态清理 | `Augmentation.tsx:137,194` |
| `Security` | `busy` | 仅 `handleFileChange` | 不是缺陷（单动作） | `Security.tsx:96,102` |
| `Multimodal` / `Export` | `processLoading` / `scanLoading` / `busy` | 各自独立 | 不是缺陷（Export 由 t401 已拆） | 各页 `loading=` 绑定 |
| `Versions` | `rowBusy` | 单个字符串被 rollback / delete / detail / data 四只行内动作共用 | **同类形状，本轮未修**：没有可证伪的并发编排用例；不同行动作可交叉，先回者会清掉另一行的忙态 | `Versions.tsx:181-252` |
| `AugmentForm` / `ExportDialog` / `VersionTimeline` | 各自的 busy | 单动作或已有 holder | 不是缺陷 | — |

## 2. 修复与 RED → GREEN

### 2.1 System `busy`（备份面）

- 机制：`busy` 是单个字符串，五只 handler 的 `finally` 都 `setBusy('')`。创建在飞时点校验，两只都进 busy；创建先回就把校验的 loading 清掉 ⇒ 校验可重复提交。
- RED 原文：
  `× 两只备份动作并发：先回的那只不许清掉另一只的 loading，也不许让它重复提交`
  `AssertionError: expected 'ant-btn css-dev-only-do-not-override-…' to contain 'ant-btn-loading'`
- 修法：`busyRef: Set<string>` 作并发权威 + `busyActions` 渲染；`finally` 只 `delete` 自己那一格；四处 `busy === x` 改 `busyActions.has(x)`。
- GREEN：`System.backup.test.tsx` → 22 passed。

### 2.2 System `opsBusy`（监控/自测/迁移/流式）

- 同一形状，同一修法（`opsBusyRef` + `opsBusyActions`）。
- RED 原文：`× 两只运维动作并发…` / 同一 `AssertionError: … to contain 'ant-btn-loading'`。
- GREEN：`System.ops.test.tsx` + `System.backup.test.tsx` → 36 passed。

### 2.3 DataManagement：列表读与写动作共用 `loading`

- 机制：`loadDataList()`（翻页/搜索触发的**读**）与八只写动作共用 `loading`，且两者的 `finally` 都会 `setLoading(false)`。翻页的列表请求先回时，把写动作的 loading 清掉 ⇒ 写按钮提前可点、可重复提交。分页控件不是按钮，不受 loading 约束，所以这条交叉真实可达。
- RED 原文：
  `× 列表重取先回时不许清掉仍在飞的写动作的 loading，也不许让它重复提交`
  `AssertionError: expected 'ant-btn css-dev-only-do-not-override-…' to contain 'ant-btn-loading'`
- 修法（最小）：列表读改用独立的 `listLoading`（表格 `loading={listLoading}`），写动作保留 `loading`。两者不再互相清空。
- GREEN：`DataManagement.transform.test.tsx` + `pageClamp` + `staleList` → 16 passed。

## 3. 注入反证（每页一条，还原 SHA 一致）

| 页面 | 注入 | 定向读数 | 还原 SHA256 |
|---|---|---|---|
| `System` | `busyRef.current.delete('create')` → `clear()` | 备份并发用例精确变红（同一 AssertionError） | `367E9D7D2205A889710BD4600E86989AF898ACC309F91F7575206B9E55D3490E`（前后一致） |
| `DataManagement` | `setListLoading(false)` → `setLoading(false)` | 列表/写并发用例精确变红（同一 AssertionError） | `1256C597C4FA0390629809E08E7D568075A0E91456BBCE1AE770800F85FE2CFB`（前后一致） |

## 4. 门禁

| 命令 | 结果 |
|---|---|
| `cd augmentor/web && npx vitest run` | EXIT=0：**534 passed** |
| `npm run typecheck` | EXIT=0 |
| `npm run lint` | EXIT=0 |
| `npm run format:check` | EXIT=0（先对本次改动的 5 个文件跑 `prettier --write`） |
| 定向：System 两文件 / DataManagement 三文件 / 格式化后四文件复跑 | 36 passed / 16 passed / 61 passed |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（失效 0） |

## 5. 未做 / 边界

- `Versions` 的 `rowBusy` 同族未修（没有可证伪编排用例），留待补测试之后统一按 Set 记账。
- 没有改后端、没有改游戏数值/规则。
- 未碰 `.local.keys`，未 git add/commit/push。
