# P2-2 SLSA provenance：调研、设计与 verify 侧落地（t643）

- 日期：2026-12-20
- 来源：`docs/work/cross/audits/2026-12-19-001-evolution-roadmap-round2.md` §P2-2
- 关联：`docs/work/oa4rust/notes/2026-12-19-009-slsa-provenance.md`（生成侧的既有设计与 L3 说明）

## 1. 调研（正文不可达，仅 snippet；未当作已核实事实）

| 来源 | snippet 事实 | 对本仓库的适用性 |
|---|---|---|
| [slsa-framework/slsa-github-generator](https://github.com/slsa-framework/slsa-github-generator) | 「This project is no longer actively maintained… we suggest GitHub artifact attestations, a built-in solution for generating SLSA provenance on GitHub.」 | **不引入**该生成器；用 GitHub 原生 attestation |
| [OpenSSF: What Comes After slsa-github-generator and slsa-verifier](https://openssf.org/blog/2026/12/09/the-next-chapter-what-comes-after-slsa-github-generator-and-slsa-verifier/) | 2026-12-09 起的迁移说明（标题级） | 同上，验证侧优先 `gh attestation verify` |
| [GitHub Docs: Artifact attestations](https://docs.github.com/en/actions/concepts/security/artifact-attestations) | attestation 提供「unfalsifiable provenance and integrity guarantees」 | 生成侧已用（ai-platform-cd tag 轨） |
| [actions/attest-build-provenance](https://github.com/actions/attest-build-provenance) | 为 workflow 产物生成签名 build provenance | 已 pin SHA 使用 |
| [SLSA provenance 到决策的实践](https://www.stephane-robert.info/en/docs/devsecops/supply-chain/slsa-provenance/) | SLSA v1.2 分 Build(L0-L3) 与 Source(L1-L4) 两轨 | 本仓库目标只谈 Build 轨 |

## 2. 仓库现状

- `.github/workflows/ai-platform-cd.yml:59-65,119-129`：tag 发布轨已用
  `actions/attest-build-provenance@4d101475…`（v4.2.2）对推送镜像的 **digest** 出 GitHub 原生 build provenance，job 级权限 `id-token: write` + `attestations: write`。
- 缺的是**验证侧**（怎么证明你拿到的镜像就是那次构建的）。
- 本仓库没有 release tarball 产物；`dsh` 插件包由 profile 安装，不在本仓 CI 里构建。

## 3. 设计：发布物 × 级别 × 校验

| 发布物 | 建议 | 级别 | 校验方式 | 成本 / 利弊 |
|---|---|---|---|---|
| **容器镜像**（ai-platform-cd tag 轨） | 已落地生成 | **Build L2**（GitHub 托管构建 + 签名 provenance）；L3 需 reusable workflow 约束构建定义（note 009） | `scripts/verify-provenance.sh --image ghcr.io/<owner>/ai-data-platform@sha256:<digest>` → `gh attestation verify oci://… --repo <owner>/<repo>` | 低。利：可证明构建来源与 digest 绑定；弊：L3 不可得，attestation 依赖仓库身份与 GH 的存储 |
| 构建产物 tarball（若将来有 release 产物） | 暂不生成（本仓无此产物） | L2 | `scripts/verify-provenance.sh --file <path>` | 若加产物，只需在产出的 job 里 `attest-build-provenance` + 上传，成本小 |
| dsh 插件包 | 不在本仓构建，**不适用** | — | — | 由 profile 侧管理 |

## 4. 本轮最小落地（verify 侧）

新增 `scripts/verify-provenance.js`? 不：新增 **`scripts/verify-provenance.sh`**：
- `--image <ref@sha256:…>` / `--file <path>` / `--repo <owner>/<repo>`（或 `GITHUB_REPOSITORY`）/ `--dry-run`；
- 镜像**必须**是 digest 形式（tag 可变，attestation 绑的是 digest）；
- 非 dry-run 时校验 `gh` 存在且已登录，再执行 `gh attestation verify`；
- dry-run 只打印将要执行的命令，便于本地/CI 静态验证。

验证（本机 Windows 的 `bash` 指向不存在的 WSL 发行版，故在既有 Linux 容器里跑 dry-run）：

```
[dry-run] gh attestation verify oci://ghcr.io/example/ai-data-platform@sha256:0123… --repo example/fakeToys      EXIT=0
[dry-run] gh attestation verify dist/oa4rust-release.tar.gz --repo example/fakeToys                              EXIT=0
镜像必须是 digest 形式（tag 可变，attestation 绑的是 digest）：ghcr.io/example/ai-data-platform:latest        EXIT=1
缺少仓库身份：设 GITHUB_REPOSITORY=<owner>/<repo> 或传 --repo                                                  EXIT=1
```

真实 `gh attestation verify` **未跑**：需要已发布的镜像/产物、gh 登录态与网络。

## 5. 为什么不升 L3

L3 要求 provenance 对租户伪造强抵抗、构建定义由受信任方固定（GitHub 口径：reusable workflow + attestations）。这意味着把 `ai-platform-cd.yml` 的构建搬进 reusable workflow 并保护其定义 —— 会动真实发布流程，超出本单边界（任务要求 4）。已记录验证计划：若要做，先在非生产 tag 上演一遍 `gh attestation verify`，再切。

## 6. 门禁

| 命令 | 结果 |
|---|---|
| `bash scripts/verify-provenance.sh --dry-run …`（容器内 4 个用例） | 0 / 0 / 1 / 1（如上） |
| `node scripts/check-docs-integrity.mjs` | 0 |

本轮未改 workflow（生成侧已在），故无需 actionlint；未 git 操作，未碰 `.local.keys`。
