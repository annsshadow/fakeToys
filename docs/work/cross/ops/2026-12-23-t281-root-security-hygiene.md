# t281 根级安全卫生收口（.gitignore / gitleaks / 客户端钩子评估）

- 日期：2026-12-23
- 任务：t281（attempt 827cbe8c-e4a3-4716-965b-3f157c617318）
- 依据：t273 审查结论 L1（.gitignore 缺口）/ L2（gitleaks 盲区）/ L3（无客户端钩子）。

## 改动

1. `e6b9f8256` chore(gitignore)：
   - 根 `.gitignore` 新增：`id_rsa` / `id_dsa` / `id_ecdsa` / `id_ed25519`（无扩展名 SSH 私钥）、`*.crt` / `*.cer` / `*.jks`、`.netrc`、`.npmrc`（以 `!oa4rust/.npmrc` 放行已跟踪的非秘密 pnpm 配置，避免「被忽略却入库」的漂移态）、`.pypirc`、`credentials.json`、`service-account*.json`。
   - 新增 `.gitleaks-report.json` 忽略，并 `git rm --cached .gitleaks-report.json`（原内容为空报告 `[]`；工作树文件保留）。
2. `d9d721ab6` ci(supplychain)：
   - 两处 gitleaks 步骤名由「never red on baseline findings」改为如实说明：基线为空数组，任何 finding 都会让 job 失败。
   - 在 `secrets-baseline` job 上方补盲区说明：`detect --no-git` 只扫工作树，历史提交里的泄露发现不了；需要时手动/按需跑全历史扫描（命令示例写在 workflow 注释里，报告不入库）；不在 PR 门禁里加历史扫描的理由（耗时 + 会重新命中已复核的历史误报）。

## 评估

- **augmentor 是否需要自己的 .gitignore：不需要。** 本仓库是单仓库，根规则对全部子项目生效；augmentor 没有独立的秘密文件载体（`augmentor/docker/.env.example` 是干净模板），再写一份只会产生多份口径。oa4rust 也只有 `vendor/.gitignore`（忽略本机工具链二进制）。
- **.githooks/pre-commit：建议暂不引入。**
  - 利：本地拦截（如 `gitleaks protect --staged` 或轻量正则），比 CI 早；秘密一旦进入历史，清理要改写历史（成本高，参见 `.gitleaksignore` 与 `oa4rust/backend/crates/signature/src/lib.rs` 的历史条目）。
  - 弊：钩子不随 clone 生效，启用需用户执行 `git config core.hooksPath .githooks`（属于用户 git 配置，本任务不改）；误报会阻塞所有提交；多 agent/多会话共享工作树下行为难统一；`--no-verify` 逃生口使保护不完整。
  - 若将来引入：由用户显式开启；钩子只扫暂存区、快速失败，并在失败信息里给出「复核后手工放行」的办法。

## 验证

- `git check-ignore -v --no-index`：`id_rsa`、`sub/id_ed25519`、`certs/server.crt`、`keystore.jks`、`.netrc`、`credentials.json`、`service-account-prod.json`、`.npmrc`、`.pypirc` 全部命中新规则；`oa4rust/.npmrc` 命中 `!oa4rust/.npmrc`（放行）。
- `git ls-files .gitleaks-report.json` 为空（已取消跟踪）。
- 只改配置/注释，未运行测试；YAML 仅注释变化，未动结构。

## 结果

完成 ① .gitignore 补类 ② gitleaks 报告取消跟踪 + 注释如实化 + 历史盲区说明 ③ 钩子评估文档。两个分组提交 + 本文档。

## 遗留风险

- 历史提交仍未做全量扫描（按需手动运行）。
- `.gitleaksignore` 按 `文件:规则:行号` 指纹，行号漂移会重新报出（有意保守）。
- 真值泄露守卫仍只有 laiyipao 一份（t273 M1/M2/M3 不在本任务范围）。
