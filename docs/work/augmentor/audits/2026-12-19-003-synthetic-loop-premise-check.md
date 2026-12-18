# 核实 round3 第 2 项「合成数据闭环」前提（只读）

- 日期：2026-12-18
- 任务：t378（只读；不改产品代码/测试）
- 背景：round3 清单第 2 项来自 t353 的**线上对标**，而 t353 的取证限制是「本环境 `web_fetch` 被 SSRF 拦，只读到搜索摘要」。也就是说「augmentor 没有去污染/验证器」这句话是**摘要级推断**，不是对本仓代码的读证。
- 对照仓库：`augmentor/augmentor/`（产品码）、`augmentor/api/`（HTTP 面）、`augmentor/web/src/`（UI 面）、`augmentor/augmentor/cli/commands/`（CLI 面）。

## 1. 取证表（问题①：四个能力是否真实可用、入口与调用方）

| 能力 | 入口（真实实现） | 关键实现证据 | 调用方（产品面） |
|---|---|---|---|
| 去重 | `Deduplicator.deduplicate_and_filter`（`augmentor/dedup.py:819`）、`Deduplicator.deduplicate`（`:771`） | `deduplicate_and_filter` 不是空壳：它取 `deduplicate(...).kept_indices` 再过滤（`:831-832`）；相似度与候选剪枝在 `_InvertedNgrams`（`:50`）那一套里 | 增强流水线 `augmentor/pipeline.py:799`（同步）、`:1116`（异步）；审计 `augmentor/audit.py:104-105`；分析报告 `pipeline.py:986` |
| 泄漏检测 | `detect_leakage`（`augmentor/leakage.py:467`）、`LeakageDetector.detect`（`:372`） | 精确签名匹配 + 字符三元组 Jaccard 近似，倒排/稠密两条路线按代价账选路（模块 docstring `leakage.py:1-19`） | `/api/leakage/check`（`api/routes/leakage.py:52`）；`DatasetAuditor.audit`（`augmentor/audit.py:134`，仅当给了 reference）；CLI `check-leakage`（`augmentor/cli/commands/security.py:34`） |
| 质量评分 | `QualityScorer.score`（`augmentor/quality.py:279`）、`filter_by_quality` | 语义相似度 + 相关性（CrossEncoder 可选）+ 多样性，n-gram 降级且有 `degradation()` 出口（`:548`） | 增强流水线：并行支 `pipeline.py:327`/`:378`（`_filter_by_score` → `score` `:288`），串行支 `pipeline.py:912`（`filter_by_quality`） |
| 就绪审计 | `audit_dataset`（`augmentor/audit.py:154`）、`DatasetAuditor.audit`（`:78`） | 聚合四维：PII 匹配、集内重复、空字段率、可选参考集泄漏（`:97-140`）；不是恒真桩 | `/api/audit`（`api/routes/audit.py:28`，`:38` 调 `auditor.audit`）；CLI `audit`（`augmentor/cli/commands/security.py:63`） |

四者都有真实实现与产品调用方，没有一个是「只有名字的空壳」。

## 2. 取证表（问题②：增强流水线里哪些是自动的）

| 环节 | 增强时自动跑？ | 证据 |
|---|---|---|
| 质量闸 | **是**（`use_quality_check=None` 时读 `config.quality.enabled`，出厂 `true`） | `augmentor/pipeline.py:327`（并行同步）、`:378`（并行异步）、`:912`（串行）；`augmentor/config.yaml:131-133`；API 旋钮 `api/routes/augment.py:158`、`:197` |
| 去重 | **是**（`use_dedup=None` 时读 `config.dedup.enabled`，出厂 `true`） | `pipeline.py:799`、`:1116`；`config.yaml:142-144`；`api/routes/augment.py:159`、`:198` |
| 泄漏检测 | **否**（流水线没有 import leakage；`pipeline.py` 全文无 leak 调用） | 泄漏需要**两份**数据：`LeakageRequest.train_file` + `test_file`（`api/routes/leakage.py:17-20`） |
| 就绪审计 | **否**（流水线没有 import audit） | 审计是独立端点/命令：`api/routes/audit.py:17-21`（`input_file` + 可选 `reference_file`） |

**确切边界**：增强流水线自动做「质量过滤 + 去重」；泄漏检测与就绪审计是**显式工具**，需要调用方再给一份参考集。UI 面两者都在 Security 页，且都有各自的参考文件输入：`web/src/pages/Security.tsx:158`（`auditDataset(file, referenceFile || undefined)`）与 `:292`（`checkLeakage(trainFile, testFile, fuzzyThreshold)`）。

## 3. 取证表（问题③：未自动串联是缺口还是分层设计）

| 判据 | 读数 |
|---|---|
| 未串联的环节需要什么输入？ | 泄漏检测的定义是「训练集 vs 测试集」的交叉污染，必须有两份集合（`leakage.py:467` 形参就是 `train_items, test_items`）；审计的泄漏维同理（`audit.py:134` 只在 `reference is not None` 时跑）。增强请求只有一份输入文件（`api/routes/augment.py:148-159`），没有参考集字段。 |
| 在单份输入上「自动跑」会发生什么？ | 只能拿输入自己当参考 ⇒ 恒报自身重复，等价于 dedup，不构成去污染；要真做就必须给增强流程加第二份输入，这是**产品面新增**而不是接线。 |
| 已有出口吗？ | 有：`/api/leakage/check`、`/api/audit`、CLI `check-leakage` / `audit`、Security 页两个工具。 |
| 增强产物有没有验证器？ | 有：质量闸（三维 + 降级可观测）就是生成后的验证器；去重是第二道。 |

**判定：(A) 闭环已存在 / 分层合理。** round3 第 2 项的前提「augmentor 无去污染/验证器」**不成立**，不实施，从候选清单划掉。

理由（不是凑数）：
1. 「验证器」在增强链路里是自动的（质量闸 + 去重），不是没有。
2. 「去污染」在语义上必须有两份集合；把单输入增强自动接上泄漏检测，只会得到「自己与自己泄漏」的假读数。真正缺的（如果要）是**产品决定**：增强请求要不要接受一份可选的 reference 并在报告里附泄漏读数。那是新功能，不是缺陷修复。
3. t353 的那句结论建立在搜索摘要上，本轮是对本仓代码的直接读证，后者优先。

## 4. 边界与未做

- 只读：没有改任何产品代码或测试文件。
- 没有跑 pytest（本任务不要求；取证全是静态读 + 既有调用点）。
- 未 git add/commit/push。
- 未读/未碰 `.local.keys`。

## 5. 验证

```
node scripts/check-docs-integrity.mjs
```

（本文件落在 `docs/work/augmentor/audits/`，属于既有文档树；命令结果见任务回执。）
