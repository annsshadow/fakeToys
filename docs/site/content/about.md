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
- 配置见 `docs/site/hugo.yaml`，主题模块依赖见 `docs/site/go.mod`。
- 首页由 `docs/site/data/home/zh.yaml` 驱动，英文首页由 `docs/site/data/home/en.yaml` 驱动，两份数据同步维护。
- 页面用 OINK 的原生 Markdown 组件写提示块、卡片与表格；项目文档源通过 `module.mounts` 直接挂载，不复制。

## 内容边界

- 发布五个项目，按站点顺序 **PhotoMosaic 排第一**：`photomosaic`、`oa4rust`、`laiyipao`、`augmentor`、`llm-lab`。五个项目目录共 **56 篇项目文档**（含各项目 `README.md` 总览页；按 `docs/projects/` 下实际 Markdown 文件清点，不含索引页）。
- 首页项目卡片、顶部导航、文档索引与栏目排序均以 PhotoMosaic 为首个项目。
- 不发布源码目录、审计原始数据、密钥文件或任何环境真值。
- 文中 `laiyipao/server/...`、`oa4rust/backend/...` 等路径均相对源码仓库根目录，本站只包含文档。

## 本地预览

```bash
cd docs/site
hugo server --noBuildLock
```

构建产物输出到 `docs/site/public/`，已加入 `.gitignore`。
