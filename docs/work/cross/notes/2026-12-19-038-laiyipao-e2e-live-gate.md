# laiyipao-e2e-live 补聚合 gate（t460）

- 日期：2026-12-19
- 背景：t458 重审发现 `ci-workflow-gate.py` 红于 `laiyipao-e2e-live.yml: 期望恰好 1 个聚合 gate，实际 0 个`。
- captain 拍板：保留严格判据（每个 workflow 恰好一个 `if: always()` 聚合 gate），不给 dispatch/定时-only 工作流开豁免，修工作流。

## 1. 改动

| 文件 | 改动 |
|---|---|
| `.github/workflows/laiyipao-e2e-live.yml` | 新增 `gate` job：`if: always()`、`needs: [e2e-live]`、标准四参 gate body（NEEDS/MATCHED/ALWAYS_ON/GATED）。`failure/cancelled/skipped` 都显式 `sys.exit(1)`，否则 exit 0。只汇总本工作流，**不**并入 `laiyipao-ci.yml` 的 required gate（文件头 3-9 行铁律不变）。未改 e2e-live 的触发/步骤。 |
| `scripts/workflow-gate-contract.yml` | 新增 `laiyipao-e2e-live.yml: {always_on: [e2e-live], gated: []}`（门禁要求每个 workflow 有契约分类）。 |

没有改 `README.md`：workflow 数仍是 13（只加了一个 job）。

## 2. 验证退出码

| 命令 | 退出码 |
|---|---|
| `python scripts/ci-workflow-gate.py` | 0（`workflow gate OK: 13 workflow(s) checked`） |
| `python scripts/ci-workflow-gate.py --self-test` | 0 |
| `python scripts/ci-yaml-check.py` | 0 |

## 3. 注入反证

把 gate body 的 `sys.exit(1)` 删掉（失败判定变坏）：

```
before CB222734EE06FDE84EFE896899B6800CA3EFE9AC52A23553D70E4CEA7F446886
::error::laiyipao-e2e-live.yml: always_on ['e2e-live'] 被跳过时 gate 仍通过（exit 0）…
INJECTED_SELFTEST=1
after  CB222734EE06FDE84EFE896899B6800CA3EFE9AC52A23553D70E4CEA7F446886
sha256_equal=True
RESTORED_SELFTEST=0
```

## 4. 未验证

- 没有在 GitHub 上真跑该 workflow（已 yaml 校验 + gate 结构契约 + 注入自证）。
