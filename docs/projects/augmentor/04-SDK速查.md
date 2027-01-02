# 04 · SDK 速查

> **现量复核**：依据 `augmentor/augmentor/__init__.py:24`（`__version__ = 3.0.0`）、`augmentor/augmentor/pipeline.py`、`augmentor/augmentor/quality.py`、`augmentor/augmentor/health_score.py`。端点契约以 [03-API文档.md](03-API文档.md) 为唯一权威；本册只讲 Python 侧调用。

## 1. 导入与版本

```python
import augmentor
print(augmentor.__version__)  # 3.0.0
```

3.0 起类名收敛为：`PipelineQualityReport` / `DatasetQualityReport` / `DataValidationResult` / `ConfigValidationResult`。旧名 `augmentor.QualityReport` 与 `augmentor.ValidationResult` 已移除（见 `augmentor/augmentor/__init__.py:6-22`）。

## 2. 常用对象一览

| 对象 | 模块 | 用途 |
|------|------|------|
| `AugmentorPipeline` | `augmentor.pipeline` | 组装增强 / 质量 / 版本 / 导出能力，是 SDK 的主入口 |
| `AppConfig` | `augmentor.config` | 配置对象（`load_config()` 的返回类型）；模型类型取 `baidu / openai / ollama / claude / gemini` 五类 |
| `QualityScorer` | `augmentor.quality` | 质量打分，产出 `QualityScore`；数据集级报告 `DatasetQualityReport` 由 `augmentor.quality_report.QualityReporter` 产出 |
| `DatasetHealthScore` | `augmentor.health_score` | 数据集健康度评分，配合 `QualityGate` 形成门禁 |
| `MemoryMonitor` | `augmentor.memory_monitor` | 采样进程内存与阈值告警 |
| `StreamProcessor` | `augmentor.streaming` | 分块处理大文件，内存与文件大小无关 |
| `ContextAugmentor` | `augmentor.context` | 基于上下文的批量增强 |

## 3. 最小示例

```python
from augmentor import load_config
from augmentor.pipeline import AugmentorPipeline

config = load_config()                    # 读默认 config.yaml
pipeline = AugmentorPipeline(config)
report = pipeline.analyze_dataset("data/train.json")  # 路径是 data_roots 内的示例占位，需替换为实际存在的 JSON 文件
print(sorted(report))  # ['coverage_analysis', 'dedup_report', 'statistics'] —— 返回 dict，不是带 summary() 的对象
```

REST 侧暴露 83 个操作 / 78 个路径（含内联 `GET /api/health`），前端有 83 个调用形状；完整清单见 [03-API文档.md](03-API文档.md)。命令行共 37 个子命令分 9 组，见 [07-CLI.md](07-CLI.md)。

常用 Python 方法锚点：`augment_dataset` / `augment_async`（数据集增强与异步启动）、`score` / `batch_score`（单条与批量质量评分）、`take_snapshot`（内存快照）、`process`（管道处理）——签名以 `augmentor/augmentor/pipeline.py`、`augmentor/augmentor/quality.py`、`augmentor/augmentor/memory_monitor.py`、`augmentor/augmentor/streaming.py` 的现行定义为准。

## 4. 约定

- 所有文件路径必须是服务端白名单根目录下的路径，不接受 URL。
- 结构化结果按接口而定：`QualityScore` 等是 dataclass（例如 `scorer.score(...).total_score`）；而 `AugmentorPipeline.analyze_dataset()` / `augment_dataset()` 返回普通 `dict`，没有 `.summary()` 方法。`analyze_dataset` 的键为 `coverage_analysis` / `statistics` / `dedup_report`；`augment_dataset` 的报告含 `task_id` / `input_file` / `output_file` / `input_count` / `output_count` / `errors` 等，字段以源码返回为准。
- 更完整的端到端示例见 [09-使用示例.md](09-使用示例.md)。
