---
title: 关于本站
description: 文档站技术栈、内容边界与维护约定。
type: docs
weight: 90
---

# 关于本站

本站由 **Hugo + [OINK](https://oink.pgsty.com/)** 主题构建，托管在 GitHub Pages，源码在 annsshadow/fakeToys 仓库的 docs/ 下。

## 技术栈

- Hugo 0.172（Extended），OINK v1.9.0 作为 Hugo Module 引入，构建时无需 Node.js。
- 配置见 docs/site/hugo.yaml，主题模块依赖见 docs/site/go.mod。
- 首页由 data/home/zh.yaml 驱动；页面用 OINK 的原生 Markdown 组件写提示块、卡片与表格。

## 内容边界

- 发布五个项目：laiyipao、llm-lab、oa4rust、augmentor、photomosaic，文档源文件仍在 docs/ 下各项目目录中。
- 不发布源码目录、审计原始数据、密钥文件或任何环境真值。
- 文中 laiyipao/server/...、oa4rust/backend/... 等路径均相对源码仓库根目录，本站只包含文档。

## 本地预览

```bash
cd docs
hugo server
```

构建产物输出到 docs/public/，已加入 .gitignore。
