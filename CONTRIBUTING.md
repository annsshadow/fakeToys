# 参与贡献

感谢愿意往这个玩具箱里添玩具的人。本仓是多个互相独立、各自能跑的子项目组成的
monorepo，贡献前请先读根 [README.md](README.md) 了解版图，以及
[AGENTS.md](AGENTS.md) 的工程与保密约束（**后者是硬约束**）。

## 仓库版图与工具链

| 子项目 | 领域 | 主要工具链 | 测试入口 |
| --- | --- | --- | --- |
| `oa4rust/` | Rust OA 后端 + 前端 workspace | Rust/Cargo、Node + pnpm | 后端 `cargo test`；前端 `pnpm test` / `pnpm test:mobile`（见该目录 README） |
| `laiyipao/` | 塔防 H5 游戏 | Go、Node + pnpm | `go test ./...`；H5/admin 见各自 README |
| `augmentor/` | AI 训练数据增强工具 | Python + Node/npm、Vite | `npm test`（web/vitest）、后端 pytest |
| `auto-checkin/` | 自动签到面板 | Node + npm、Playwright | 见该目录 README |
| `llm-lab/` | AI/LLM 教学实验 | Python（numpy/pytest，torch 可选） | `cd llm-lab && python -m pytest tests/ -q` |

包管理器口径：前端 workspace 统一用仓库声明的 `pnpm@<version>`（见根
`package.json` 的 `packageManager`），由 corepack 提供；不要用本地全局 pnpm 覆盖。

## 提交前必须过的门禁

1. **全仓廉价静态门禁**（无 `paths` 过滤，所有 PR 必跑）：
   ```bash
   node scripts/check-warnings.mjs
   ```
   对应 CI `.github/workflows/warnings-gate.yml`。新增检查项必须同时加进
   `scripts/check-warnings.mjs` 的 `CHECKS` 与 workflow 的 `--only` 列表，否则本地能跑、
   CI 静默不跑。
2. **改动所属子项目的 CI**：例如改 `llm-lab/` 会额外触发
   `.github/workflows/llm-lab-ci.yml`（ruff + pytest NumPy 必过轨、torch 观察轨）。
3. **文档完整性**：文档里写的路径必须真实存在；新增/移动文件后同步更新引用。
4. **保密自检**：确认没有把密钥、token、口令、真实域名/IP、私钥路径或个人环境信息
   写进代码/文档/测试夹具。判据见 `AGENTS.md` 的「Secrets & Environment Data」，
   仓库有 `secrets_leak_test.go` 之类的守卫会扫描整个工作树。

## 分支与 PR 流程

- 从默认分支切短生命周期分支，一个 PR 尽量只做一件事。
- PR 描述请说明：改了什么、为什么、**如何回滚**；套用
  `.github/PULL_REQUEST_TEMPLATE.md`。
- 所有检查变绿后再请求审阅；CI 是必过门禁，不要用 `paths:` 过滤绕过。
- 合并方式遵循仓库现有习惯；不要在 PR 里夹带凭据或环境真值。

## 代码风格

- 遵循各子项目已有约定，不擅自重排无关代码。
- Python：`llm-lab/pyproject.toml` 的 ruff 配置（E/F/W/I、行宽 100）是底线。
- Rust / Go / TypeScript：以各自 CI 的 clippy / vet / lint 为准。
- 测试要能因业务行为变化而失败；只为凑数的断言没有意义。

遇到不确定的约定，开 issue 讨论，不要默默分叉一套写法。
