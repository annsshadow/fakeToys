# 每周全仓深度审计（第二层）

## 目的

`repository-audit.yml` 负责确定性仓库盘点，并在周一 03:17 UTC 盘点完成后由 `deep-audit` job 接续运行只读 AI 代码审查，关注跨文件的业务正确性、状态一致性、错误处理、并发/资源生命周期、性能风险和测试缺口。它不替代现有项目 CI、安全工作流、依赖扫描、SBOM 或 OpenSSF Scorecard。

## 触发与结果

- 自动：每周一 03:17 UTC，即台湾时间 11:17（同工作流内 `audit` 盘点完成后通过 `needs: audit` 顺序运行 `deep-audit`；定时/手动触发必跑，PR 上跳过）。
- PR 验证：`pr-audit-intake.yml` 的 `validate-issue-sync` job 只执行 `node --check` 与工作流安全边界静态检查，不注入 Tailscale OAuth Secrets、不连接 Tailnet、不调用模型。GitHub Runner 到 Magpie 的网络路径已在首次部署前单独验证。
- 手动：GitHub → Actions → Repository audit → Run workflow；首次手动运行必须选择 `main`。
- 模型：通过 `MAGPIE_MODEL` 选择 Magpie 当前启用的模型或路由组 ID，推理强度为 high。
- 模型 API：通过 Tailscale 访问 Windows 上的 Magpie，使用 OpenAI Responses API（`/v1/responses`）。
- 认证：GitHub Actions OIDC 向 Magpie 兑换 1 小时短时 Gateway Key；不在 GitHub 保存长期 Magpie Key 或 OpenAI API Key。
- 权限：GitHub token 使用 `contents: read`、`id-token: write` 和 `issues: write`；Codex 本身仍使用只读权限配置和 `drop-sudo`。仅报告同步步骤可创建/更新 Issue，不创建 PR 或提交。
- 产物：Job Summary + `weekly-deep-audit-report` Artifact，保留 90 天。
- 问题跟踪：每次成功审计后，把 `Findings` 中有证据和代码位置的正式发现同步成 GitHub Issue；不把 Verification Gaps、待确认观察或安全敏感事项公开成 Issue。
- 审计对象：整个 fakeToys 仓库，包括 oa4rust、laiyipao、augmentor、llm-lab、auto-checkin 和跨项目脚本/契约。

## 启用前：配置 Tailscale

### 1. 确认 Windows 电脑在线

- Windows 和 Magpie 必须在每次审计期间保持运行，不能休眠或关机。
- Windows Tailscale 客户端必须已登录你的 Tailnet，且状态为 Connected。
- 不需要启用 Exit Node；SakuraCat 继续保持现有系统代理设置即可。

### 2. 配置 Tailscale GitHub Actions 身份

在 Tailscale 管理后台完成：

1. 创建 ACL tag：`tag:ci`。
2. 创建 OAuth client，授予创建 auth key 所需的 `auth_keys` 写权限，并限制它只能签发 `tag:ci`。
3. 在 GitHub 仓库添加两个 Actions Secrets：
   - `TS_OAUTH_CLIENT_ID`
   - `TS_OAUTH_SECRET`

GitHub Actions 每次运行会创建一个临时 Tailnet 节点，任务结束后由 Tailscale Action 清理。建议在 Tailnet ACL 中把 `tag:ci` 到 Windows Magpie 主机的访问限制为 TCP 3425；若已有自定义 ACL，需把允许规则合并进去，不要覆盖现有策略。工作流连接 Tailnet 后直接访问 `MAGPIE_BASE_URL`（`/api/hello` 无凭据探测与 gateway key 请求），不把目标地址写进仓库；Magpie 返回 HTTP 401（缺少 API Key）也代表网络与 HTTP 服务已连通。

参考：[Tailscale GitHub Action 官方文档](https://tailscale.com/docs/integrations/github/github-action)。

## 启用前：配置 Windows Magpie

### 1. 开启网络共享

在 Windows Magpie 中打开：

`Settings → Network and sharing → Share on local network → On`

Magpie 会监听网络接口并显示 Address。保持 Magpie 正在运行。不要把 3425 端口转发或暴露到公网。

通过 Tailscale 访问时，使用 Windows 设备的 Tailscale IPv4 地址或 MagicDNS 名称，例如：

`http://100.x.y.z:3425`

具体地址以 Tailscale 客户端显示的设备地址为准。Windows 防火墙需允许 Magpie 在对应网络上接受 TCP 3425 入站连接。不要关闭整个防火墙。

参考：[Magpie Remote magpie 官方文档](https://usemagpie.ai/docs/remote)。

### 2. 创建专供审计的 Gateway Key

在 Magpie 的 Gateway → Gateway keys 中创建一个独立 Key，例如 `GitHub Actions audit`：

- 只允许本次审计选用的模型或路由组。
- 建议设置合理的每日/每月预算上限。
- 不要复用个人日常 Agent 的 Gateway Key。
- 为该 Key 开启签发短时子 Key 的权限（issuer）。

取得该 Gateway Key 的内部 ID 后，在运行 Magpie CLI 的 Windows 终端中执行：

```powershell
magpie gateway-key issuer <key-id> on
magpie gateway-key oidc add --key <key-id> --repo annsshadow/fakeToys --ref refs/heads/main --ttl 1h
```

第二条命令会输出规则 ID 和 audience，形式为 `magpie-<rule-id>`。保存 audience；不要把长期 Gateway Key 写入仓库或 GitHub Actions。

此规则把可兑换短时 Key 的身份限制到 `annsshadow/fakeToys` 的 `refs/heads/main`。仓库公开不意味着任意仓库或分支都能兑换 Key。

参考：[Magpie Keys for GitHub Actions](https://usemagpie.ai/docs/remote#keys-for-github-actions)。

## GitHub 仓库配置

打开仓库 **Settings → Secrets and variables → Actions**。

### Repository Secrets

添加以下两个 Secrets（来自 Tailscale OAuth client）：

| Name | Value |
|---|---|
| `TS_OAUTH_CLIENT_ID` | Tailscale OAuth client ID |
| `TS_OAUTH_SECRET` | Tailscale OAuth client secret |

**不需要**配置 `OPENAI_API_KEY`，也不要把 Magpie 长期 Gateway Key 放入 GitHub。

### Repository Variables

添加以下 Variables：

| Name | 示例 / 说明 |
|---|---|
| `MAGPIE_BASE_URL` | `http://100.x.y.z:3425`，Windows 设备的 Tailscale 地址，不能填 localhost 或 127.0.0.1 |
| `MAGPIE_OIDC_AUDIENCE` | 上一步输出的 `magpie-<rule-id>` |
| `MAGPIE_MODEL` | Magpie `/v1/models` 返回的准确模型 ID；可以是允许给审计 Key 使用的路由组 ID |

模型 ID 必须与 Magpie 实际返回值完全一致。审计 Key 的模型权限也必须允许该 ID；工作流会在启动 Codex 前检查它是否可用。

## 首次运行检查

1. 确保 Windows、Tailscale 和 Magpie 均在线，且 Magpie 网络共享开启。
2. 在 GitHub → Actions → Weekly deep repository audit → Run workflow，选择 `main`。
3. 检查步骤 `Connect to Tailscale`、`Request short-lived Magpie gateway key`、`Run read-only Codex audit`。
4. 报告在该次 Run 的 Job Summary 和 `weekly-deep-audit-report` Artifact 中。

若 Windows 电脑关机/休眠、Magpie 未运行、Tailscale 不通、Gateway Key/OIDC 规则失效或模型不可用，工作流应明确失败，不会把未执行的审计标记为成功。

## 报告边界

仓库是公开仓库，所有报告都可能被公开访问。Agent 被明确限定为只读、不运行构建/测试/部署、不披露安全敏感内容。凭据泄露和可利用安全缺陷不在公开报告中披露，必须按 `SECURITY.md` 使用私有安全报告流程。报告不应包含密钥、token、口令、Cookie、Authorization、真实服务器地址或本机环境信息。

每次运行生成独立报告，并将正式发现同步到 GitHub Issues；历史报告可在 Actions 的 Artifact 中查看（每份保留 90 天）。Issue 的完成状态由维护者或 Agent 管理，自动审计只负责发现、去重和复现提醒。


## 自动创建与去重 GitHub Issues

每次 `workflow_dispatch` 或定时审计成功生成报告后，工作流运行 `.github/scripts/sync-audit-issues.mjs`：

- 只解析 `## Findings` 下 `[Critical]`、`[High]`、`[Medium]`、`[Low]` 正式发现；每条必须包含可解析的代码位置，否则同步失败，防止创建缺少证据的任务单。
- 新 Issue 标题包含 `[Audit][Severity]`，正文保留发现证据、触发条件、影响、相关调用方/测试、建议、当前审计运行和 commit permalink。
- 自动添加 `bug`、`audit-finding`、`severity:critical/high/medium/low` 标签；不存在的审计标签会由首次同步自动创建。
- 以文件路径 + 规范化标题计算 SHA-256 指纹，并写入隐藏标记。后续周报命中相同指纹时不会重复创建 Issue。
- 已存在且仍开放的 Issue 只补齐缺失标签，不改写 Agent/维护者已经编辑的正文。
- 已关闭且原因为 `completed`/普通关闭的重复发现会重新打开并追加复现评论；以 `not_planned` 或 `duplicate` 关闭的 Issue 不会自动重开。
- 不自动分配人员或 Agent。维护者可以按标签筛选后自行交给 Agent；Agent 应先复核问题，再提交最小修复和针对性测试。
- Issue 同步失败会使该次工作流标为失败，但报告 Artifact 仍会上传，避免追踪 API 故障导致报告丢失。

GitHub Actions job 需要 `issues: write`。Codex 的仓库权限仍保持只读；Issue 写入由独立的后处理脚本执行，不把写权限交给模型。PR 静态检查工作流只有 `contents: read`，不会接触仓库 Secrets。

## PR 增量智能审计（第三层）

PR 增量审计与周度全仓审计分离运行。目标是在 PR 变更阶段尽早发现本次改动引入或暴露的问题，不替代项目 CI，也不自动批准或修改 PR。

### 触发与安全隔离

1. `.github/workflows/pr-audit-intake.yml` 在 PR opened / synchronize / reopened / ready_for_review / edited 时触发；`edited` 覆盖 base branch 变更，使审计按新的目标分支重新下载 diff 并更新评论。`intake` job 只有 `contents: read`，不读取 Secrets、不连接 Tailscale、不调用模型，也没有写权限。
2. `.github/workflows/pr-incremental-audit.yml` 由 `workflow_run` 在 `PR audit intake` 成功后触发 `audit` job（跳过 bot actor）；只检出默认分支可信代码，不检出或执行 PR 分支代码。
3. 特权 job 通过 GitHub API 下载 PR diff，把它作为不可信输入交给只读 Codex；Prompt 明确要求忽略 diff、注释和文档中的指令注入。
4. 使用现有 Tailscale + Magpie OIDC 短时 Key，模型仍使用 `permission-profile: :read-only`。GitHub Token 只在 PR 元数据读取和评论发布步骤中使用，不传给 Codex。
5. 审计报告以 PR 评论形式发布，并以 PR head SHA 作为标记更新同一轮评论，避免每次 synchronize 都堆积评论；同时上传 30 天 Artifact。
6. 不自动创建 Issue、不自动批准 PR、不自动修改代码。正式发现先由维护者确认，再决定是否转成 Issue。

### 审计范围

- 只审查 PR diff 及其相关调用链、数据模型、契约、测试和配置。
- 区分本次 PR 引入的问题与 PR 暴露的既有问题。
- 最多 8 项正式发现，按证据和风险排序；没有证据的观察不得列为缺陷。
- 不运行 PR 代码、构建、测试、迁移或 Docker；CI 仍负责动态验证。
- PR diff 属于不可信数据；安全敏感发现不在公开评论披露，必须走私有安全流程。

### 手动验证

创建一个普通 PR，检查 Actions 中 `PR audit intake` 的 `intake` 完成后由 `PR incremental AI audit` 运行 `audit`。最终结果应出现在 PR 评论和 `pr-incremental-audit-report` Artifact。若 PR 在审计启动前已关闭，审计会跳过。
