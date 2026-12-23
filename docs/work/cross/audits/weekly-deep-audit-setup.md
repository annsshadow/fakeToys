# 每周全仓深度审计（第二层）

## 目的

`repository-audit.yml` 负责确定性仓库盘点；本工作流增加只读 AI 代码审查，关注跨文件的业务正确性、状态一致性、错误处理、并发/资源生命周期、性能风险和测试缺口。它不替代现有项目 CI、安全工作流、依赖扫描、SBOM 或 OpenSSF Scorecard。

## 触发与结果

- 自动：每周一 05:00 UTC，即台湾时间 13:00（安排在每周仓库盘点之后）。
- 手动：GitHub → Actions → Weekly deep repository audit → Run workflow。
- 模型：OpenAI Codex，`gpt-6.2-sol`，high reasoning effort。
- 权限：GitHub token 仅 `contents: read`；Codex 使用只读权限配置和 `drop-sudo`。不自动创建 Issue、评论、PR 或提交。
- 产物：Job Summary + `weekly-deep-audit-report` Artifact，保留 90 天。
- 审计对象：整个 fakeToys 仓库，包括 oa4rust、laiyipao、augmentor、llm-lab、auto-checkin 和跨项目脚本/契约。

## 首次启用：配置 API 凭据

此工作流使用 OpenAI Responses API。需要在仓库设置中添加：

1. 打开仓库 **Settings → Secrets and variables → Actions → New repository secret**。
2. Name 填写 `OPENAI_API_KEY`，Secret 填写有 Responses API 权限的 API key。
3. 不要将 API key 写入仓库文件、工作流变量、Issue 或聊天记录。

可选：若使用支持 OpenAI Responses API 的自定义兼容网关，可在 **Settings → Secrets and variables → Actions → Variables** 中设置 `CODEX_RESPONSES_API_ENDPOINT`，值必须是完整的 Responses API 请求 URL（通常以 `/v1/responses` 结尾）；同时仍需配置 `OPENAI_API_KEY`。普通 Chat Completions 兼容接口不满足 Codex Action 的接口要求。不要假设任意 Magpie 路由都兼容 Responses API，启用前必须确认。

API 调用按所选模型和服务商计费；这与 GitHub Actions runner 分钟是两类费用。ChatGPT 订阅登录不能替代 API key。

## 失败语义

未配置 `OPENAI_API_KEY` 时，工作流会显式失败，不会生成“审计成功”的假绿状态。API 鉴权、模型不可用、报告缺失或报告格式不完整也会使运行失败。检查失败 run 的日志后再调整配置，不要通过吞掉错误让工作流变绿。

## 报告边界

仓库是公开仓库，所有报告都可能被公开访问。Agent 被明确限定为只读、不运行构建/测试/部署、不披露安全敏感内容。凭据泄露和可利用安全缺陷不在公开报告中披露，必须按 `SECURITY.md` 使用私有安全报告流程。报告不应包含密钥、token、口令、Cookie、Authorization、真实服务器地址或本机环境信息。

当前版本每次运行生成独立报告，不自动创建问题单或维护跨期问题状态；历史报告可在 Actions 的 Artifact 中查看（每份保留 90 天）。后续如需问题跟踪，应单独设计第三层。
