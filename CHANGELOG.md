# 变更记录

本文件按时间倒序记录跨子项目的显著变更。各子项目内部的细粒度历史以其 git log
为准（`git log` 的 commit scope 已按子项目前缀组织）。

> 说明：本文件为新建的变更记录入口。空缺的历史阶段不追记，以免编造；从启用之日起
> 逐条累加。格式参照 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)。

## [Unreleased]

### Added

- 新增 `llm-lab` 专属 CI（`.github/workflows/llm-lab-ci.yml`）：ruff 静态门禁 +
  pytest NumPy 必过轨 + torch 观察轨；与既有 `warnings-gate` 并存。
- 新增仓库协作治理入口：`CONTRIBUTING.md`、`SECURITY.md`、PR 模板与 issue 模板。

### Changed

- 清理 `llm-lab` 既存的 21 处 ruff 违规（行宽 / 未用 import / import 排序 / 歧义
  变量名），均为行为等价的 lint-only 修正。

## 约定

- 分类：`Added` / `Changed` / `Deprecated` / `Removed` / `Fixed` / `Security`。
- 每个条目尽量指向 PR 或 issue；涉及安全修复归入 `Security`。
- 不在此文件写任何真值（域名 / IP / 凭据 / 个人信息）。
