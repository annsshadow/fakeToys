# 增强质量闸在语义模型缺失时的判定偏差（2026-12-17）

范围：`augmentor/augmentor/quality.py` 的 `QualityScorer`、`model_manager.py` 的降级路径，以及
`pipeline.py:_filter_by_score`。只读审计 + 本机最小复现，**未改产品判据、未改代码**。
缘起：t148 用真实 UI 点击走增强流程时发现「开启质量检查后所有变体都被过滤、产出 0 条」。

## 一、根因（有证据的因果链）

1. 本机 `import sentence_transformers` 失败（`ModuleNotFoundError`）。`model_manager.get_sentence_model()`
   在 `except ImportError` / `except Exception` 两支都把 `_sentence_model` 置为字符串 `"fallback"`
   （`model_manager.py:56-70`）；`QualityScorer._load_models()` 里 `_cross_encoder` 同样置 `"fallback"`
   （`quality.py:113-119`）。
2. 降级后三个维度全部退到字符 n-gram Jaccard：
   - semantic：`_calculate_semantic_similarity` 见 `self._model == "fallback"` 走 `_ngram_similarity`
     （`quality.py:144-145`）；
   - relevance：`_calculate_relevance` 见 `self._cross_encoder == "fallback"` 走 `_ngram_similarity`
     （`quality.py:163-165`）；
   - diversity：fallback 分支同样是 n-gram（`quality.py:187-214`）。
3. 分数量纲与阈值不匹配。`score()` 用固定权重 `[0.3, 0.4, 0.3]`（`quality.py:92`）与默认阈值
   `0.6`（`quality.py:69`）比较（`quality.py:309-320`）。中文问答的语义相似度与「生成问题 vs 原回答」
   相关性在字符 bigram Jaccard 下天然只有 0.0~0.25，relevance 维度（权重最高 0.4）几乎恒为 0。

本机最小复现（`oa4rust/backend/target/quality-probe.py`，强制两个模型为 `"fallback"`）：4 条合法中文
问答变体的 relevance=0.000~0.105、semantic=0.188~0.250、diversity=1.0、total=0.357~0.404，
`passed=False` 全数被 `pipeline.py:290` 过滤。对照：把同一批文本喂给真实 cross-encoder 时，
relevance 是 `(score+1)/2` 归一到 `[0,1]`（`quality.py:167-169`），量纲才与 0.6 阈值相称。

## 二、这不是单纯的「模型没装」

即便装了 sentence-transformers，若只装它而没装 cross-encoder 依赖，`_cross_encoder` 仍会落 fallback
（`quality.py:113-119` 的 `except ImportError`），relevance 维度照样失真。也就是说，判定偏差在
「部分依赖可用」的真实部署里也会出现，不止本机这一个环境。

## 三、为什么不现在改判据（保留两种修法供拍板）

`QualityScore` 已有 `semantic_evaluated` 字段与 `effective_weights(include_semantic)` 机制
（`quality.py:53-56, 257-277`）：语义维度不可用时跳过、权重在剩余维度重归一化。这说明「维度不可测时
跳过而非拿失真值硬比」是本模块已有的正确口径。但 relevance 没有对应的 `relevance_evaluated`
机制——fallback 时它拿一个量纲错误的数硬比 0.6。

- **修法 A（改判据，有前例但牵动面大）**：给 relevance 加与 semantic 对称的 evaluated 标志与权重
  重归一化，cross-encoder 缺失时跳过该维度。与现有 `effective_weights` 同构、可证伪，但会改变所有
  质量评分的分数口径，牵动已收口的 A125/A124/A327 等审计，且本机无真模型无法验证真模型路径不受影响。
- **修法 B（产品口径，风险低）**：不在算法层动判据，而在增强 API 回执里诚实暴露「质量检查因语义模型
  不可用而退化为 n-gram，N 条变体被过滤」，让用户在 UI 看到原因（如提示安装依赖或关掉质量开关）。
  符合 fail-loud 原则，不改变任何既有分数语义。

两者都需要产品拍板，且修法 A 的正确性依赖真 cross-encoder 环境验证。本审计只负责把根因与选项固定下来。

## 四、当前结论

- 增强功能本身正常（t148 关掉质量检查后真实落盘 15 条变体，pageerror 0）。
- 「开质量检查 0 产出」是判定偏差，不是增强逻辑故障；根因是语义依赖缺失导致 n-gram 近似量纲与阈值不匹配。
- 本轮按用户「前端可用性 100%」的明确指令，只推进确定性的前端可用性修复（t149/t150）；此判据问题
  留档，待有真模型环境时按修法 A/B 拍板。

## 五、复现步骤（可复核）

```bash
cd augmentor
python -c "import sentence_transformers"   # 本机 ModuleNotFoundError
python oa4rust/backend/target/quality-probe.py   # 4 条变体 total≈0.36~0.40，全 passed=False
```
