# CI 工作流门禁簇重审：t233 / t282 / t294 / t297 / t309 对当前字节（t458）

- 日期：2026-12-19
- 性质：**只读重审**。不转述旧 verdict，逐项在当前字节上重新取证。
- 旧结论（来自团队任务记录）：五笔都是 `review` 的 **pass、无 findings**，被 Delivery 判为「绑定的文件 sha 已变」而失效。

## 1. 旧 review 的主题与当前字节判定

| 旧单 | 原主题（摘要） | 当前字节判定 | 当前证据（file:line / 实跑） |
|---|---|---|---|
| t233 (r1) | `ci-workflow-gate.py` 自测注入按 gate 自身 argv 契约构造 + contract↔workflow 漂移检测 | **仍成立** | `gate_argv_re`/`gate_argv_names`（`scripts/ci-workflow-gate.py:135`）、`arg_value` 未登记变量 fail-loud（`:236`）、`gate_literal_env` 读 run 内联 + step `env:`（`:149`）、`GATE_CLASSIFICATION_FIELDS`（`:179`）。`node --test scripts/tests/supplychain-contract.test.mjs` → pass 14 / fail 0 |
| t282 (r2) | 孤儿判据（CHECKS id 必须被 `--only` 覆盖或登记理由） | **仍成立** | `orphan_check`（`:440`）、`UNWIRED_CHECKS`；实跑输出 `orphan gate OK: 20 CHECKS ids (12 由 --only 覆盖，8 登记为不在 check-warnings 接线)` |
| t294 (r3) | 门禁四件：`ci-workflow-gate.py` / 契约 / warnings-gate paths / `.gitignore` 例外 | **仍成立** | `warnings-gate.yml:146` 的 `--only license,docs-integrity,script-paths,admin-config-drift`；`.gitignore:62-75` 的 scripts 例外仍在；`ci-yaml-check.py` exit 0 |
| t297 (r4) | 同上四件的当前字节（收口 t294 F1） | **仍成立** | `CHECK_INPUT_ROOTS`（`:640`）、`check_paths_coverage`（`:718`）→ 实跑 `check paths OK: 12 个 check 的输入根已被 gated job 的 paths 过滤器覆盖`；`orphan_test_check`（`:550`）→ `orphan test OK: 5 个测试文件（1 登记为不接线）` |
| t309 (r5) | `ci-workflow-gate.py` 的 t303 结构断言 + captain F1 收口 | **仍成立** | `SELF_TEST_ARMS`（`:1299`）、`self_evidence_coverage`（`:1341`）、结构夹具在 `--self-test` 里执行 |

## 2. 当前字节上的**新缺陷**（阻断：gate 红）

```
$ python scripts/ci-workflow-gate.py
orphan gate OK: 20 CHECKS ids (12 由 --only 覆盖，8 登记为不在 check-warnings 接线)
orphan test OK: 5 个测试文件（1 登记为不接线）
check paths OK: 12 个 check 的输入根已被 gated job 的 paths 过滤器覆盖
::error::laiyipao-e2e-live.yml: 期望恰好 1 个聚合 gate，实际 0 个
GATE=1
$ python scripts/ci-workflow-gate.py --self-test   # 同因 SELFTEST=1
$ python scripts/ci-yaml-check.py                   # YAML=0
```

- 根因：t433 新增的 `.github/workflows/laiyipao-e2e-live.yml`（dispatch + 每日定时，不进 PR required gate）没有聚合 gate 步骤；而 `ci-workflow-gate.py` 对**所有** workflow 都要求恰好一个 `if: always()` 聚合 gate。
- 这不是五笔旧 review 的 finding 回归，而是后来新增 workflow 与判据的冲突。
- **未修**：两种修法都超出本单列出的文件范围且属语义决定：
  1. 给 `laiyipao-e2e-live.yml` 加一个 gate job（与该 workflow 的 owner 相关）；
  2. 或让 `ci-workflow-gate.py` 对「无 pull_request/push 的 dispatch/定时 workflow」豁免 gate 要求（判据语义变更，需拍板）。
- 建议：由 workflow owner 先决定 laiyipao-e2e-live 是否需要聚合 gate；若不需要，再改判据并配注入自证。

## 3. 结论

- 五笔旧 review 的主题在当前字节上**依然满足**（逐项证据见 §1），但它们的 verdict 不能直接当作当前 sha 的证明。
- 当前 CI 工作流门禁**不是全绿**：被 `laiyipao-e2e-live.yml` 缺 gate 卡住（§2）。本单零代码改动。
