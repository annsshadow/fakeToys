# augmentor/web 版本管理与聚合真实点击补证（t150）

- 日期：2026-12-17
- 环境：既有 uvicorn `127.0.0.1:8000` + Vite `127.0.0.1:3000`（真实 Chrome headless，Playwright 1.65.2）
- 脚本：`oa4rust/backend/target/ui-check/t150-deep.cjs`、`t150b-agg.cjs`
- 范围：只改 `augmentor/web/`，未 git。

## 一、版本管理：创建 → 对比 → 回滚确认

| 步骤 | 读数 | 结论 |
| --- | --- | --- |
| 创建版本 | `POST /api/versions/create?filename=aug_probe.json` **200**，提示「创建版本成功」，随后 `GET /api/versions` 刷新 | 可用；列表行数保持 10 是因为后端版本封顶（`prune_versions` 保留上限），不是没创建 |
| 版本对比 | `POST /api/versions/diff` **200**，结果卡渲染计数与逐条摘要（新增/移除/修改各分组） | 可用 |
| 回滚确认 | Popconfirm 文案「确定回滚到此版本？ 取 消 确 定」→ 确定 → `POST /api/versions/{id}/rollback` **200**，随后 `GET /api/versions` 刷新，「当前版本」标迁到被回滚版本 | 可用，文案/loading/刷新均符合业务逻辑 |

页面 `pageerror` 0。

**清理时观察（非缺陷）**：回滚后该探针版本成了当前版本，删除按钮按设计禁用，所以脚本里「删掉探针版本」这一步超时。这是产品语义正确的表现，不是脚本该绕过的缺陷。

## 二、聚合动作

| 步骤 | 读数 | 结论 |
| --- | --- | --- |
| 未勾来源 | 聚合按钮 **disabled** | 本轮补的可读禁用态 |
| 勾两份来源 | 按钮 enabled | 可用 |
| 点击聚合 | `POST /api/dataset/aggregate` **200** | 可用 |
| 回执 | 「落盘 3 条，去重删掉 0 条 ⇒ …\\data\\t150_agg.json；冲突 0 处（明细收窄 0 条）／各源读入：aug_probe 3 条 / augmented_output 0 条」 | 结果可见且真实 |
| 落盘 | `data/t150_agg.json` 存在，**3 条** | 真实产物 |

页面 `pageerror` 0。

## 三、本轮修复

**聚合按钮的禁用提示**（`DataManagement.tsx`）：未勾来源时按钮本来就已 disabled，但 `FileGuard`
的提示固定是「先选择文件」，在「已选文件、未勾来源」这一档**什么都不提示**。给 `FileGuard`
加 `hint` 参数，聚合处按真实原因给提示：

- 未选文件 ⇒ 「先选择文件」；
- 已选文件但未勾来源 ⇒ 「先勾选至少一个来源」。

可证伪用例（`DataManagement.fileguard.test.tsx` 新增一条）：未勾来源时 disabled 且 hover 出
「先勾选至少一个来源」；勾一份后 enabled；取消勾选又 disabled。把该处调用点局部回退到旧写法后
实测 **1 failed**，恢复后 **1 passed**。

## 四、仍无法验证 / 未做

- **真模型链路**：本会话没有可用的真实模型后端，增强/翻译等真实生成无法验证；此前一轮用本地确定性假模型走过增强产物，但那不是真实模型质量。
- **删除探针版本**：它现在是当前版本，需先回滚到别的版本再删；为避免搬动当前版本指针，本轮未做。
- **9 处 index rowKey**（antd 弃用警告）：属弃用告警而非可用性缺陷，未动。
- 另注：captain 的并发提交 `4c2828f1b` 已把本轮 `DataManagement.tsx` 的改动一并带入 HEAD，因此本轮改用「局部回退」而不是「对 HEAD 对照」取证伪。
