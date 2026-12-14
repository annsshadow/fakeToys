# 安全策略

## 报告漏洞

如果你发现本仓库的安全问题，**请不要开公开 issue**。

优先使用本仓库在 GitHub 上启用的**私有漏洞报告**（Security Advisories →
「Report a vulnerability」）渠道，详情页见：
`<YOUR_REPO_URL>/security/advisories/new`（由维护者填入真实仓库地址；本文件不内联真值）。

若私有报告不可用，可联系维护者：`SECURITY_CONTACT`（占位符，由部署/维护方填入真实
联系方式；提交到仓库前替换）。请提供：受影响的子项目与文件、问题类型、复现步骤、
已知影响范围。维护者确认后会先评估与修复，再决定是否公开。

## 支持范围

本仓是实验性 monorepo，没有商业 SLA。安全修复主要针对默认分支的最新代码；
各子项目独立的既有安全约定见其文档，例如
`oa4rust/backend/docs/security/rustsec-audit.md`（Rust 依赖审计）。

## 仓库内的保密硬约束

本仓库推送到公开远端（GitHub 可见），以下内容**一律不入库**：

- 密钥、token、口令、私钥、证书、API key、签名盐值；
- 带口令的连接串、`Authorization` / `Cookie` 头；
- 真实服务器地址（域名 / IP / 主机名 / SSH 端口 / 非回环端口映射）；
- 个人与环境信息（姓名、邮箱、手机号、真实用户目录、本机绝对路径）。

配置一律走环境变量，仓库里只保留 `.env.example` 之类的模板和 `${VAR_NAME}` /
`<YOUR_*>` 占位符；真值由部署环境注入。具体判据与正确姿势见
[AGENTS.md](AGENTS.md) 的「Secrets & Environment Data」。
