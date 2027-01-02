# 06 · Web 客户端

> **现量复核**（2027-01-03）：依据 `web/src/App.tsx:20-30,34-90,147-159`（11 个功能页与路由，另有 `NotFound` 兜底页）、`web/package.json` 与 `web/package-lock.json` 解析版本（React 19.3.1 / AntD 6.7.5 / ECharts 6.1.0 / React Router DOM 7.18.8 / Axios 1.23.0 / Zod 4.6.7 / Vite 8.4.6 / Vitest 5.1.2 / TypeScript 5.9.3；Node 要求见下）、`augmentor/tests/unit/test_api_endpoint_consumption_l224.py:605` 附近（83 个服务层调用形状）。端点契约以 [03-API文档.md](03-API文档.md) 为唯一权威。

## 1. 功能页清单（11 个功能页 + NotFound 兜底页）

| 页面 | 职责 |
|------|------|
| DataManagement | 数据列表 / 分页加载 / 上传 / 单条更新删除 |
| Analysis | 统计分析 / 可视化 / 字段特征 / 数据集对比 |
| Versions | 版本列表 / 创建 / 对比 / 历史 / 回滚 / 删除 |
| Settings | 配置读写 / 模型清单 / 多语言与向量参数 |
| Augmentation | 启动增强 / 进度 / 断点 / 报告 |
| Dashboard | 服务状态 / 综合监控 / 依赖诊断 |
| Quality | 评分 / 去重 / 清洗 / 标注 / 基准 / 画像 / 健康门禁 |
| Export | 单导出 / 批量 / 预览 / 格式清单（13 种） |
| Multimodal | 单条处理 / 目录扫描 / 格式清单 |
| Security | PII 脱敏 / 模式清单 / 泄漏检测 / 就绪审计 |
| System | 运维工具 / 备份 / 依赖注册表 / 迁移与流式处理 |

> 上表是 `App.tsx` 懒加载并注册的 11 个功能页；`web/src/pages/` 另有 `NotFound.tsx`（`*` 路由兜底页，不在菜单中）。因此「功能页 11 个、页面组件 12 个」是两个不同口径，见 [02-架构.md](02-架构.md) 的页面口径说明。

## 2. 技术栈

React 19.3.1 + Ant Design 6.7.5 + ECharts 6.1.0 + React Router DOM 7.18.8 + Axios 1.23.0 + Zod 4.6.7 + Vite 8.4.6 + Vitest 5.1.2 + TypeScript 5.9.3（`web/package-lock.json` 当前解析版本）。仅构建/测试 Web UI 时需要 Node.js：Vite 8.4.6 要求 `^20.19.0 || >=22.12.0`，Vitest 5.1.2 要求 `^22.12.0 || ^24.0.0 || >=26.0.0`，合并要求为 **Node 22.12+（或 24.x / ≥26）**；本次复核环境为 Node v24.20.0。构建产物由 `web.static_dir` 提供；本地开发参考 `web/package.json`，不在此复制命令清单。

## 3. 前端与 REST 的关系

- 11 个功能页（另有 NotFound 兜底页）通过服务层 83 个调用形状消费 REST 的 83 个操作 / 78 个路径；调用形状数大于路径数是因为同一路径可承多方法、同一操作可有多种页面内封装。
- 认证头、请求字段、响应结构以 [03-API文档.md](03-API文档.md) 为准；前端不做另一套端点清单。
- 部署期变量（API 地址、key 注入方式）只在 [10-部署指南.md](10-部署指南.md) 的变量表出现一次。
