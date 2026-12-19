# augmentor/web 逐页面行为审计：并发忙态被先完成者清空（T484）

- 日期：2026-12-19
- 范围：`augmentor/web/src`（React）。只看源码 + 既有测试，不启浏览器。
- 性质：行为级审计；只修有可证伪证据的一处，其余列待办。
- 改动面：`augmentor/web/src/pages/Quality.tsx`、`augmentor/web/src/pages/Quality.test.tsx`。

## 1. 页面矩阵（11 条路由）

| 页面 | 数据加载 | 空态 | 错误态 | 提交成功/失败反馈 | 危险操作确认 | 并发/busy 防重 |
|---|---|---|---|---|---|---|
| `Dashboard` | 四路加载 + 逐路 catch | tag 列表（空即不显示，无需空态文案） | 逐路 `message.error` | 无提交 | 无 | 无写动作 |
| `DataManagement` | 列表/详情/分页 | 有 | 有 | 有（含超时「可能已落盘」） | 删除 Popconfirm + Modal.confirm | 单 `loading` 多处共用（§4 待办）；演示按钮已在 t476 修 |
| `Augmentation` | 文件/断点/报告/进度轮询 | 有 | 有 | 有 | 断点删除 Modal.confirm | 有（`running`/各 loading） |
| `Quality` | 文件列表 + 单动作 | 有 | 有 | 有 | 无破坏性动作 | **本轮修**：busy 单字符串 → 每动作集合（§2） |
| `Security` | 模式/脱敏/泄漏/审计 | 有 | 有 | 有 | 无 | 结果带旧响应防护 |
| `Export` | 格式/列表/预览/批量 | 有 | 有 | 有 | 无破坏性动作 | t401 已拆忙态 + 序号防旧响应 |
| `Analysis` | 12 个分析动作 | 有 | 有 | 有 | 无 | 单 `loading` 多处共用（§4 待办） |
| `Multimodal` | 格式/处理/扫描 | 有 | 有 | 有 | 无 | 两动作两只 loading |
| `Versions` | 列表/详情/数据/历史/对比 | 有 | 有 | 有 | 回滚/删除 Popconfirm | 行级 busy + 对比序号 |
| `Settings` | 配置/模型 | 有 | 有 | 保存成功/失败 toast | 无 | `saving` 防重 |
| `System` | 状态/向量/备份/依赖/血缘/监控/自测/迁移/流式/清缓存 | 有 | 有 | 有 | 备份删除/恢复/清理/迁移均 Popconfirm | 多个独立 loading + 一个共用 `busy` 字符串 |

## 2. 四类缺陷形状扫描结果

| 形状 | 做法 | 结果 |
|---|---|---|
| 假成功（toast success 但无请求） | 函数体内有 `message.success` 但无 `await` 的全部列出并逐条读 | 0：13 处 success 都有真实请求或明确是本地提示（如表单校验通过） |
| 静默失败（catch 吞异常无提示） | 解析每个 catch 块，看是否含 message/setError/throw | 4 处，全部有注释或属取消分支：`ExportDialog.tsx:85`（关闭后返回）、`Augmentation.tsx:156`（文件列表刷新失败不打扰）、`:167`（进度点名 404 的预期分支）、`Versions.tsx:138`（辅助信息，失败不打扰）⇒ **0 处未说明** |
| 无防重 | 找出 async 按钮 handler 但按钮缺 `loading`/`disabled` | t476 修了 DataManagement 演示按钮之后，本扫描 **0 处**；但「多动作共用一只忙态」是另一形，见 §3 |
| 加载态残留 | 切数据集/文件时是否重置旧结果 | 各页都有重置或重新取数（`DataManagement`/`Analysis`/`Security`/`Export` 另有专门的 staleResult 测试） |
| 空态/错误态缺失 | 模板里有 `.map(` 但无空态判据；有 await 但无错误出口 | 0（Dashboard 的 tag 列表空即不渲染，语义上不需要空态文案） |

## 3. 实证缺陷与修复（1 处）

### Quality 页：多动作共用一只 `busy`，先完成者清掉仍在飞动作的忙态

- **机制**：`busy` 是单个字符串，`run()` 的 `finally` 无条件 `setBusy(null)`。两只动作 A、B
  同时在飞时：A 先回 ⇒ busy 被清空 ⇒ B 的按钮（`loading={busy === 'dedup'}`）提前退出 loading、
  可再次点击 ⇒ B 重复提交。十个动作共用这一格。
- **RED 原文**（新用例在旧实现上）：

```
× 两只动作并发时，先回的那只不许清掉另一只的忙态，也不许被重复提交
AssertionError: expected 'ant-btn css-dev-only-do-not-override-…' to contain 'ant-btn-loading'
Expected: "ant-btn-loading"
```

- **修法（最小）**：忙态改成**按动作记账**。`busyRef`（`Set<string>`）是并发下的权威（同步读改写），
  `busyActions` 只用于渲染；`run()` 入口 `if (busyRef.current.has(action)) return`，finally 只
  `delete(action)` 自己那一格；十处 `loading={busy === 'x'}` 改成 `busyActions.has('x')`。
- **GREEN**：`Quality.test.tsx` + `Quality.healthgate.test.tsx` → **24 passed**。
- **注入反证**：把 finally 里的 `busyRef.current.delete(action)` 改成 `busyRef.current.clear()`
  （即旧的「整格清空」语义）⇒ 同一支用例精确变红（同上 AssertionError）；还原后文件 SHA256
  前后一致：`68E5E22047133987F74F0731CCFDE6B7AE8A04E6663C2E8646B85795BC8FD533`，24 passed。

## 4. 待办（不臆造，不做）

- `DataManagement` / `Analysis` / `System` / `Settings` 仍有多只按钮共用一只 loading/busy：
  与 §3 同一缺陷家族，但目前没有像 Quality 这样能精确编排「两只动作同时在飞」的组件测试；
  要改应先补同形的可证伪用例，再统一改成按动作记账（结构性小改动）。
- 展示型表格的下标 rowKey 不算行为缺陷，未动。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `cd augmentor/web && npx vitest run` | EXIT=0：**531 passed** |
| `cd augmentor/web && npm run typecheck` | EXIT=0 |
| `cd augmentor/web && npm run lint` | EXIT=0 |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（失效 0） |

## 6. 未做 / 边界

- 只改了 Quality 的忙态记账与它的测试；没有批量重构其它页面（§4 待办）。
- 没有改后端、没有改样式/文案。
- 未碰 `.local.keys`，未 git add/commit/push。
