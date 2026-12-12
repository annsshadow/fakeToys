---
title: "浏览器真机 E2E 复验与环境无关部署方法"
date: 2026-12-11
category: best-practices
module: general
problem_type: best_practice
component: deployment_and_verification
severity: medium
applies_when:
  - "需要在真实浏览器里复验前端构建产物，而不只是跑单元测试"
  - "要在不接触生产环境真值的前提下验证部署形态"
  - "需要把移动视口（如 390x844）的页面行为固化成证据"
related_components:
  - "headless Chrome / CDP"
  - "本地静态服务器 + mock API"
  - "产物晋升与环境注入配置"
tags: [browser-e2e, headless-chrome, cdp, mock-backend, artifact-promotion, runtime-config]
---

# 浏览器真机 E2E 复验与环境无关部署方法

## Problem

单元测试通过不代表页面能跑：路由前缀、SPA 回退、运行时配置、视口与主题都可能让真实页面白屏或请求错误地址。另一方面，做复验时很容易把真实域名、端口、账号写进脚本或文档，造成环境信息泄露。

## Guidance

### 构建一次，产物晋升

- 同一份构建产物在环境间晋升（artifact promotion），不在每个环境重新构建。
- 配置在**运行时注入**（如 `window.__CONFIG__`、环境变量或部署时生成的配置文件），绝不把域名、IP、端口、口令打进产物或仓库。
- 仓库里只放占位符与「从哪读配置」的说明；真值由部署环境注入。
- 回滚 = 换回上一份产物 + 健康检查，而不是重新构建。

### 本地复验拓扑

1. 用本地静态服务器托管 `dist`，并挂在与生产一致的 base path 下。
2. mock API 返回真实形状的 JSON（字段名、信封结构、空列表、错误分支都要覆盖）。
3. SPA 回退：base path 根必须返回 index.html，否则浏览器打开的其实是 API JSON（表现为「页面没渲染」）。
4. 用页面内探针把结果（DOM 文本、计算样式、请求列表）POST 回本地 `/probe`，落盘成证据文件。

### Headless Chrome 的两种用法

- 快速 DOM 断言：`--headless=new --disable-gpu --dump-dom --virtual-time-budget=<ms>` 直接拿渲染后的 DOM。
- 交互/网络捕获：通过 CDP（Node 内置 WebSocket 即可，无需额外浏览器驱动依赖）发送导航、点击、求值命令。
- 可见窗口复验移动视口：`--app --window-size=390,844`，配合截图与可访问性树读取真实布局。

### 常见坑

- 带 `--user-data-dir` 指向已存在会话时，Chrome 只打印 "Opening in existing browser session." 而不渲染；去掉该参数或换新目录。
- 命令接 `| tail` 会吞掉退出码，必须 `set -o pipefail`。
- 主题/导航栏等样式可能在运行时才写入内联样式：断言要用浏览器计算样式，而不是原始 HTML。
- 登录态页面优先使用用户自己的浏览器与登录态，不复制、不导出 cookie。

### 部署验证清单（不含真值）

- 健康检查端点返回预期状态；
- 产物指纹（如 index.html 哈希）与发布记录一致；
- 核心路由 smoke（首页、列表、详情、登录跳转）；
- 配置读取失败时要显式报错，而不是静默回退到错误地址；
- 证据留档：命令、退出码、用例计数、截图路径、DOM 快照。

## Why This Matters

浏览器复验能抓住单元测试看不到的集成缺陷（base path、回退、运行时配置、主题），而运行时注入 + 产物晋升让同一份构建在任意环境可复现、可回滚，同时保证仓库里永远没有环境真值。

## When to Apply

- 前端/H5 交付前需要真机或真实浏览器证据；
- 部署流程需要跨环境一致性与可回滚；
- 需要在不接触生产的前提下复现线上形态。
