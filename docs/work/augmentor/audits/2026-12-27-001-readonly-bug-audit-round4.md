# augmentor 第四轮只读 bug 审计（Round 4）

只读审计，未修改任何源码。编号 AU4-*。

## AU4-01（低-中）augmentor/augmentor/audit.py:143-145：ready 判定只匹配两个前缀，重复/空字段率发现永远不阻断就绪

- **严重级别**：低-中（审计判定失真，影响 CLI 退出码与报告渲染）
- **文件**：augmentor/augmentor/audit.py:101,110-113,127-130,143-145；影响 augmentor/augmentor/cli/commands/security.py:76（verdict_exit）与 augmentor/augmentor/report_md.py:103
- **现象**：audit() 用 `report.ready = not any(f.startswith(("检测到","与参考集存在")) for f in report.findings)` 判定就绪，但 findings 的三类前缀分别为：PII "检测到 …"、重复 "存在 …"、空字段率 "空字段率 …"、泄漏 "与参考集存在 …"。其中重复与空字段率的 findings 因前缀不匹配，永远不会把 ready 置 False；因此高重复/过半空字段的数据集仍被判为就绪。
- **期望行为**：PII/重复/空字段率/泄漏任一存在时 ready=False，判定与 findings 一致。
- **根因**：ready 判定的前缀白名单只覆盖了 PII 与泄漏两类，漏掉了重复（"存在 …"）与空字段率（"空字段率 …"）；以本地化文案前缀做语义判定，脆弱且与 findings 生成文案耦合。
- **解决方案参考**：改为按 `pii_matches / duplicate_count / empty_field_rate / leak_count` 显式组合判定（例如 `ready = not (report.pii_matches or report.duplicate_count or report.empty_field_rate > 0.5 or report.leak_count)`），与 findings 生成解耦；或给 AuditFinding 增加 severity/blocks_ready 字段。
- **回归建议**：补 test_audit.py 用例，构造高重复（duplicate_count>0）与高空字段率（>0.5）数据集，断言 report.ready is False，并断言 security CLI 退出码非 0。