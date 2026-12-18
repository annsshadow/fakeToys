# SLSA provenance 最小一步：镜像 build provenance attestation（t359）

- 日期：2026-12-18
- 路线图：round2 P2-2（`docs/work/cross/audits/2026-12-19-001-evolution-roadmap-round2.md`）
- 改动：`.github/workflows/ai-platform-cd.yml` 的 `publish-image` job

## 做了什么

1. `publish-image` 增加 job 级权限：`contents: read`、`packages: write`、`id-token: write`、`attestations: write`（attestation 需要 OIDC 签名与写 attestation 的权限；其余 job 仍用 workflow 级权限）。
2. `Build and push` 加 `id: build`，job 输出新增 `image_digest: ${{ steps.build.outputs.digest }}`。
3. 新增 step `Attest image provenance`：
   - `if: startsWith(github.ref, 'refs/tags/ai-platform-v')`（只在 tag 发布轨跑，dispatch/PR 不消耗 OIDC）；
   - `actions/attest-build-provenance@4d101475d8b20a2381f78447822ac1eab6504dd8 # v4.2.2`（SHA 由 `git ls-remote --tags` 解析；v4.2.2 是轻量 tag，tag ref 即 commit）；
   - `subject-name: ${{ steps.meta.outputs.image_ref }}`、`subject-digest: ${{ steps.build.outputs.digest }}`、`push-to-registry: true`。
   - subject 用 **digest** 而不是 tag：tag 可变，digest 不可变。

`deploy` / `release-notes` 的行为未改；没有引入任何 secret 真值；门禁契约无需变更（没有新增 job，`python scripts/ci-workflow-gate.py` 仍是 12 workflow）。

## 为什么这达不到 SLSA v1 Build L3

- 按 GitHub 官方文档口径（[Using artifact attestations and reusable workflows to achieve SLSA v1 Build Level 3](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/increase-security-rating)），L3 需要 **reusable workflow** 约束构建定义 + artifact attestations；本仓库是单个可编辑 workflow，构建定义不是由受信任的调用方固定的。
- L3 还要求 provenance 对租户伪造「强抵抗」、签名密钥不可被构建租户访问。GitHub 托管 runner + attestation 只能到 L2 的量级（参考 [SLSA Level 3 on GitHub Actions](https://www.conceptualise.de/en/blog/slsa-level-3-github-actions)）。
- 镜像是用 `docker/build-push-action` 构建的，没有 hermetic 构建与可复现性保证。

本步只是「有签名 provenance 且 subject 绑定 digest」的最小可验证一步。

## 验证与未验证

- 已跑：`python scripts/ci-workflow-gate.py` → exit 0（12 workflow）；`--self-test` → exit 0；`python scripts/ci-yaml-check.py` → exit 0；YAML 解析 OK。
- `actionlint`：本机未安装，未跑。
- **无法在本机验证 attestation**：本机没有可用的 GHCR 镜像、无 `gh` 登录态；应使用的验证命令是
  `gh attestation verify oci://ghcr.io/<owner>/ai-data-platform@sha256:<digest> --repo <owner>/<repo>`
  与 `docker buildx imagetools inspect ghcr.io/<owner>/ai-data-platform:<tag>`（需在 CI/有网环境跑）。
- 未在 GitHub Actions 实跑。
