## 改了什么 / 为什么

<!-- 一句话说清意图；关联 issue 用 Closes #123 -->

## 涉及的子项目

- [ ] `oa4rust`
- [ ] `laiyipao`
- [ ] `augmentor`
- [ ] `auto-checkin`
- [ ] `llm-lab`
- [ ] 工程平台 / CI / 文档

## 门禁自查

- [ ] 全仓静态门禁：`node scripts/check-warnings.mjs` 通过
- [ ] 改动子项目的 CI 通过（如 `llm-lab` 的 ruff + pytest）
- [ ] 文档中的路径引用已同步更新（新增/移动文件时）
- [ ] 无密钥 / token / 真值 / 个人信息入库（见 `AGENTS.md`）
- [ ] 新检查项同时接入 `check-warnings.mjs` 的 `CHECKS` 与 workflow 的 `--only`（如适用）

## 如何回滚

<!-- 说明 revert 哪个提交、是否涉及数据迁移 / 远端配置 -->

## 备注

<!-- 风险、未覆盖场景、需要 reviewer 特别关注的地方 -->
