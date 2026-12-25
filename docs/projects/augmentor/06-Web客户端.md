# 06 · Web 客户端

> **现量复核**：依据 `web/src/App.tsx:20-30,34-90,147-159`（11 页与路由）、`web/package.json`（React 19 / AntD 6 / ECharts 6 / React Router 7 / Axios / Zod / Vite 8 / Vitest 5 / TypeScript 5.9）、`augmentor/tests/unit/test_api_endpoint_consumption_l224.py:605`（83 个前端调用形状）。端点契约以 [03-API文档.md](03-API文档.md) 为唯一权威。

## 1. 页面清单（11 页）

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

## 2. 技术栈

React 19 + Ant Design 6 + ECharts 6 + React Router 7 + Axios + Zod + Vite 8 + Vitest 5 + TypeScript 5.9。构建产物由 `web.static_dir` 提供；本地开发参考 `web/package.json`，不在此复制命令清单。

## 3. 前端与 REST 的关系

- 11 页通过 83 个调用形状消费 REST 的 83 个操作 / 78 个路径；调用形状数大于路径数是因为同一路径可承多方法、同一操作可有多种页面内封装。
- 认证头、请求字段、响应结构以 [03-API文档.md](03-API文档.md) 为准；前端不做另一套端点清单。
- 部署期变量（API 地址、key 注入方式）只在 [10-部署指南.md](10-部署指南.md) 的变量表出现一次。
