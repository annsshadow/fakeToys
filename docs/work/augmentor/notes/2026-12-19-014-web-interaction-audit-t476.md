# augmentor/web 交互级审计：逐页面逐控件（T476）

- 日期：2026-12-19
- 范围：`augmentor/web/src`（React 前端），不启浏览器；只用静态读源码 + 既有测试。
- 机检手段：仓外脚本解析 JSX 标签（花括号配对，不靠正则猜 `>`），把每个控件的 handler 解析到函数体，再做传递一层本地函数后的分类。
- 边界：只改 `augmentor/web/`；未碰后端、真值、`.local.keys`；未 git 操作。

## 1. 页面矩阵（11 页 + 5 组件）

| 页面 / 组件 | 主要交互控件（本轮枚举到的） |
|---|---|
| `Dashboard.tsx` | 无按钮；数据加载 + `VersionTimeline` 回滚 |
| `DataManagement.tsx` | 上传、演示数据、四种格式导出、转换/合并/分割/采样/聚合/RAG/翻译、编辑 Modal、删除 Popconfirm、分页/检索/选择器 |
| `Augmentation.tsx` | 开始增强、刷新断点、查看报告、删除断点、进度轮询、文件选择 |
| `Quality.tsx` | 质量评估/去重/报告/基准/清洗/标注/离群/画像/健康闸 |
| `Security.tsx` | 审计、泄漏检测、脱敏、模式列表 |
| `Export.tsx` | 格式/预览、单集导出 Dialog、批量导出 Form |
| `Analysis.tsx` | 12 个分析动作按钮 + 文件选择 |
| `Multimodal.tsx` | 单条处理 Form、目录扫描 Form |
| `Versions.tsx` | 建版 Modal、对比 Modal、详情/数据/历史、回滚/删除 Popconfirm |
| `Settings` | 读取/保存/校验配置、模型列表 |
| `System.tsx` | 综合状态、向量库、备份 CRUD/恢复/校验/清理、依赖诊断、血缘、监控、自测、迁移、流式、清响应缓存 |
| 组件 | `AugmentForm` 提交、`DataList` 选择/预览、`ExportDialog` 导出、`VersionTimeline` 回滚、`QualityChart` 纯展示 |

## 2. 逐维核对结果

对 129 个控件（Button / Select / Switch / Pagination / Checkbox）加 Modal / Popconfirm / Form / Input.Search / Tabs / Table 的提交面逐个分类：

| 维度 | 判据 | 结果 |
|---|---|---|
| 真触发 | Button 的 handler 最终是否调用服务层或改状态（含传递一层本地函数） | 无死按钮。被标 `DEAD?` 的全部是 `htmlType="submit"`（Multimodal 处理/扫描、Export 批量导出）、`Upload` 的 `beforeUpload`（DataManagement 上传）或 Popconfirm 的 `onConfirm`（行内删除）—— 动作挂在父控件上 |
| 404 路由 | 前端 82 个 API 调用 vs 后端 82 条路由（方法+路径，参数归一） | **0 缺失**。唯一对不上的是 `/health`，它定义在 `api/main.py` 而不是 routes 文件 |
| 禁用/忙态 | async handler 的按钮是否有 `loading` 或 `disabled` | 仅 1 处缺（§3）；其余全部有 |
| 失败可见 | 含写调用的 handler 是否有 catch 且提示 | 全部有 catch（Modal/Popconfirm/Form 面同样） |
| 二次确认 | danger 按钮是否 Popconfirm / Modal.confirm | 全部有（handler 内或父控件） |
| 成功后刷新 | 写 handler 之后是否重新取数/失效缓存 | 13 处 `message.success` 逐条读过：均为「结果存 state」「后台任务轮询」或「纯本地提示」，没有需要失效列表的遗漏 |
| 筛选/分页生效 | Select/Switch/Checkbox 是否 onChange；分页是否切片 | 无缺 handler 的控件；被标 `NO_HANDLER` 的 Select 全是 `Form.Item` 受控或 `Select.Option` 误识别 |

## 3. 实证缺陷与修复（1 处）

### DataManagement「加载演示数据」按钮无忙态、无入口守卫

- **机制**：`handleLoadDemo`（`DataManagement.tsx:286`）做两次写：`getDemoData()` 取演示数据，再 `handleUpload(file, 'json')` 上传。但按钮（`:727`）既没有 `loading` 属性，handler 也没有 `if (loading) return` 守卫 ⇒ 连点两下会发两份上传。
- **RED 原文**（新用例在旧代码上）：

```
× 加载演示数据：请求未回时按钮已忙，连点只发一次
AssertionError: expected "vi.fn()" to be called 1 times, but got 2 times
```

- **修法**（最小）：`handleLoadDemo` 入口加 `if (loading) return`，按钮绑 `loading={loading}`（与同页其它写按钮共用同一只忙态）。
- **GREEN**：`DataManagement.upload.test.tsx` → **5 passed**。

## 4. 观察项（未修，附理由）

- **多只按钮共用一只 `loading`**（`DataManagement` 9 处绑定 / `Analysis` 12 处 / `System` 8 处 / `Settings` 3 处）：同一动作不会重复提交（按钮自身 loading），但两只**不同**动作交叉时，先完成的那只会把另一只的 loading 清掉、另一只按钮提前可点。要修得把忙态改成按动作令牌（结构性改动），而当前没有可证伪的 RTL 复现（要精确编排两次并发操作），按「不要为改而改」记在这里。
- 展示型表格仍用下标 rowKey（无行内状态），不构成交互缺陷。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `cd augmentor/web && npm test` | EXIT=0：43 files / **530 tests passed** |
| `cd augmentor/web && npm run typecheck` | EXIT=0 |
| `cd augmentor/web && npm run lint` | EXIT=0 |
| `cd augmentor/web && npm run format:check` | EXIT=0（途中发现 `full-schemas.ts` 未格式化，prettier 修复后全绿） |
| python 侧 | 未改动，未跑 |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（失效 0） |

## 6. 未做 / 边界

- 没有启浏览器（任务要求），也没有做纯样式/文案微调（不算缺陷）。
- 没有改共享忙态的结构（见 §4），只修了唯一一个「完全没有忙态」的写按钮。
- 未碰 `.local.keys`，未 git add/commit/push。
