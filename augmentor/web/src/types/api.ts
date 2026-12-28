// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 后端 API 的响应类型
 *
 * ## 这些类型从哪来
 *
 * 全部来自对后端**真实响应**的探测，而不是读 `api/routes/*.py` 里的
 * `return {...}` 手抄。区别很重要：
 *
 * - 有些字段来自 `to_dict()`（在 `augmentor/` 下，不在路由里），只看路由会漏；
 * - 同一个端点可能返回不同形态：`/api/augment/progress` 在没有进行中的任务时
 *   只返回 `{status: 'no_checkpoint'}`，有任务时才返回完整进度；
 * - 手抄容易把「有时缺失」的字段写成必填，而那正是 TS 里最该标 `?` 的地方。
 *
 * 探测方式：用 `fastapi.testclient.TestClient` 打全部 36 个端点，把 JSON 渲染成
 * TS 风格的类型描述。`get_progress` 的完整形态、`ImageInfo` / `AudioInfo` 这类
 * 只在真有媒体文件时才出现的结构，另从源码读齐。
 *
 * ## 已知局限（不要误读成保证）
 *
 * 这是**编译期声明**，不是运行时校验。`axios` 的 `response.data` 是 `any`，
 * 赋给这些接口不会报错，因此后端若改了响应形态，`tsc` 不会发现。
 *
 * 本层解决的是「页面层不再到处写 `any`、字段名写错能在编译期发现」，
 * **不是**「前后端契约有机器保证」。要后者得引入运行时 schema 校验
 * （如 zod），不在本次改动范围内。
 */

// ============ 通用 ============

/**
 * 数据集单条记录
 *
 * `/api/data/load` 与 `/api/versions/{id}/data` 都是**原样透传**文件里的 JSON，
 * 后端不校验字段，所以这三个字段是「本项目数据集的约定」，不是后端保证。
 */
export interface DataItem {
  instruction: string
  input: string
  output: string
}

/** 写操作（更新 / 删除 / 回滚）的统一成功响应 */
export interface MutationResponse {
  success: boolean
}

/** 字符串 → 数值的分布统计（问题类型、语言、意图、情感…） */
export type CountDistribution = Record<string, number>

// ============ 数据管理 ============

/** `GET /api/data/list` 里的单个文件 */
export interface DataFileInfo {
  name: string
  path: string
  size: number
}

export interface DataFileListResponse {
  files: DataFileInfo[]
}

/** `GET /api/data/load/{filename}` */
export interface DataPageResponse {
  total: number
  page: number
  page_size: number
  items: DataItem[]
  /** 与 `items` 同长同序：每条在**盘上文件**里的 0 基下标，写端点的权威坐标 */
  indices: number[]
}

/** `POST /api/data/upload` */
export interface UploadResponse {
  success: boolean
  path: string
  count: number
}

/** `POST /api/data/export`（按目录批量导出多种格式） */
export interface DatasetExportResponse {
  success: boolean
  /** 格式名 → 落盘路径 */
  files: Record<string, string>
}

// ============ 数据增强 ============

/**
 * `POST /api/augment/start`
 *
 * `task_id` 是**这次运行**的任务身份（A408）：它按服务端**解析后**的输入路径
 * 取 md5 前 12 位 ⇒ 客户端自己算不出来（它只知道送的文件名），要问「我这次
 * 任务的进度」就得由服务端递回来。
 */
export interface StartAugmentResponse {
  success: boolean
  message: string
  task_id: string
}

/** 没有进行中的任务时的进度响应 */
export interface NoCheckpointProgress {
  status: string
}

/**
 * 有进行中的任务时的进度详情
 *
 * 两个已知的「声明比实际宽松/严格」之处：
 *
 * 1. 后端在**这个分支里不返回 `status`**（见 `checkpoint.py: get_progress`），
 *    所以收窄只能靠 `'task_id' in result`，不能靠读 `status`。
 * 2. 路由上开了 `response_model_exclude_none=True`，所以某个任务字段**恰为
 *    `null` 时该键会被整个省略**——即「键永远存在」并不成立。页面里对
 *    `avg_quality_score` 用 `> 0` 判断、对 `progress` 用 `|| 0` 兜底，
 *    正好也是这个原因（`undefined > 0` 为 false，不会渲染 NaN）。
 */
export interface AugmentProgressDetail {
  task_id: string
  total_items: number
  processed_items: number
  failed_items: number
  /** 0 ~ 1 */
  progress: number
  /** 已格式化，如 `"42.0%"` */
  progress_percent: string
  /** 已格式化，如 `"0:01:23"` */
  elapsed_time: string
  remaining_time: string
  /** ISO 8601 */
  start_time: string
  last_update: string
  /**
   * 路由开了 `response_model_exclude_none=True`，无样本时后端回 None、该键整个省略
   * ⇒ 必须按可选读（t128；页面用 `?? 0` 兜底）。
   */
  avg_quality_score?: number
}

/**
 * `GET /api/augment/progress`
 *
 * 两种形态互斥：无任务时只有 `status`，有任务时只有下面那一组字段。
 */
export type AugmentProgress = NoCheckpointProgress | AugmentProgressDetail

/** `GET /api/augment/checkpoints`（`list_checkpoints()` 返回的是任务 ID 列表） */
export interface CheckpointListResponse {
  checkpoints: string[]
}

/**
 * `GET /api/augment/report/{task_id}` → `AugmentReportResponse`
 *
 * 失败明细在 `errors`（条目下标 / 异常类型 / 预览），`progress` 与
 * `memory_monitor` 是运行期诊断。键集与契约**逐格相等**（`l237` 那把尺子
 * 逐只对账），所以这三格的可选性照抄契约的 `Optional[...]`。
 */
export interface AugmentReport {
  task_id: string
  input_file: string
  output_file: string
  input_count: number
  output_count: number
  quality_check: boolean
  dedup: boolean
  parallel: boolean
  vector_index?: unknown
  errors: Record<string, unknown>[]
  progress?: Record<string, unknown>
  memory_monitor: Record<string, unknown>
  /**
   * 质量闸的可观测出口（T199）
   *
   * `quality_check` 只说「开没开」，不说「开着的时候丢了多少、这次的分数是不是
   * n-gram 近似」。四格由服务端补齐；`quality_scoring_mode` 是
   * `disabled` / `ngram_approximation` / `partial_ngram` / `model` 之一。
   */
  quality_filtered_count: number
  quality_degraded: boolean
  quality_degraded_dimensions: string[]
  quality_scoring_mode: string
}

/**
 * `MessageResponse` —— 带人类可读说明的操作结果
 *
 * 契约面（`api/schemas.py` 的 `MessageResponse`）的两格**都必填**；
 * `DELETE /api/augment/checkpoints/{task_id}` 用的就是它。
 */
export interface MessageResponse {
  success: boolean
  message: string
}

// ============ 数据分析 ============

/** 长度分布。`short` / `medium` / `long` 是**比例**（0~1），不是条数。 */
export interface LengthDistribution {
  short: number
  medium: number
  long: number
  avg_length: number
}

/** 复杂度分布，同为比例 */
export interface ComplexityDistribution {
  simple: number
  medium: number
  complex: number
  avg_complexity: number
}

export interface TopicDistribution {
  unique_words: number
  /** 词 → 出现次数（这里是**计数**，不是比例） */
  top_words: CountDistribution
  coverage_score: number
}

export interface CoverageAnalysis {
  total_items: number
  /** 问题类型 → **比例**（0~1） */
  question_type_distribution: CountDistribution
  length_distribution: LengthDistribution
  topic_distribution: TopicDistribution
  complexity_distribution: ComplexityDistribution
}

export interface DatasetStatistics {
  total_items: number
  avg_length: number
  min_length: number
  max_length: number
  unique_words: number
  /** 词 → 出现次数 */
  top_words: CountDistribution
}

/** 去重统计。`analyze` 的 `dedup_report` 与质量报告的 `dedup_summary` 是同一结构。 */
export interface DedupSummary {
  original_count: number
  deduplicated_count: number
  removed_count: number
  removal_rate: number
  duplicate_groups_count: number
  avg_group_size: number
  threshold: number
}

/** `GET /api/analyze/{filename}` */
export interface AnalyzeResponse {
  coverage_analysis: CoverageAnalysis
  statistics: DatasetStatistics
  dedup_report: DedupSummary
}

/** `POST /api/visualize/{filename}`（图表名 → 图片落盘路径；matplotlib 缺失时为空对象） */
export interface VisualizeResponse {
  charts: Record<string, string>
}

// ============ 版本管理 ============

export interface VersionInfo {
  version_id: string
  /**
   * 创建时未指定标签就是 null（后端 `VersionInfo.label: Optional[str]`，且该模型
   * **不**启用 exclude_none ⇒ 键恒在、值可为 null，t128）。
   */
  label: string | null
  description: string
  created_at: string
  item_count: number
  /**
   * 是否是当前版本。后端新版本才有这个字段：过渡期旧后端不带它，
   * 前端此时回退到操作历史推导（Versions.tsx）。
   */
  current?: boolean
  /** t108：血缘父指针（建版时的 current 版本；第一版为 null） */
  parent_version?: string | null
}

/** `GET /api/versions/{id}` 比列表多一个 `metadata` */
export interface VersionDetail extends VersionInfo {
  metadata: Record<string, unknown>
}

export interface VersionListResponse {
  versions: VersionInfo[]
}

/** `POST /api/versions/create` */
export interface CreateVersionResponse {
  success: boolean
  version_id: string
}

export interface VersionDataResponse {
  items: DataItem[]
  /**
   * 第 52 轮起分页三格随响应一起回（`total` 恒为全量条数）。
   *
   * 契约里这三格都带默认值（`total=0` / `page=1` / `page_size=0`）⇒ **恒在**；
   * 但前端 zod 面把它们写成可选（旧客户端那一档形状）⇒ 这里跟着 zod 面，
   * 否则「类型说必有、校验说可无」就又是一处两套口径。
   */
  total?: number
  page?: number
  page_size?: number
  /** t108：实际生效的分页大小（0 = 全量；请求超 1000 时这里回显 1000） */
  effective_page_size?: number
}

/** `POST /api/versions/diff` */
export interface VersionDiffItem {
  /** 差异条目的身份键（数据集里 instruction 即自然主键） */
  instruction: string
  /** 该条目的输出摘录 */
  output: string
}

export interface VersionDiffResponse {
  version1: string
  version2: string
  added_count: number
  removed_count: number
  modified_count: number
  /**
   * 逐条摘要：每类最多 100 条（后端 DIFF_PREVIEW_LIMIT），计数字段仍是全量。
   * 旧后端不返回这些字段，因此可选。
   */
  added_items?: VersionDiffItem[]
  removed_items?: VersionDiffItem[]
  modified_items?: VersionDiffItem[]
}

export interface VersionHistoryEntry {
  action: string
  version_id: string
  /** ISO 8601 */
  timestamp: string
  /** 附加信息随 `action` 而变：创建时是 `{label, item_count}`，回滚时是 `{}` */
  detail: Record<string, unknown>
}

export interface VersionHistoryResponse {
  history: VersionHistoryEntry[]
}

// ============ 质量评估 ============

/** `POST /api/quality/evaluate` */
export interface QualityEvaluationResponse {
  total_samples: number
  passed_samples: number
  filtered_samples: number
  pass_rate: number
  avg_score: number
  threshold: number
  semantic_evaluated: boolean
  effective_weights: number[]
}

/** `POST /api/quality/dedup` */
export interface DedupResponse {
  original_count: number
  deduplicated_count: number
  removed_count: number
  duplicate_groups: number
  kept_indices: number[]
}

/** 单个指标的均值 / 最小 / 最大 */
export interface MetricStats {
  mean: number
  min: number
  max: number
}

/**
 * 质量报告的图表数据
 *
 * `score_histogram` 是**桶名 → 条数**的字典（`report.py: _build_charts`），
 * 不是 `{labels, values}`；`metric_radar` 才是 `{labels, values}`。
 * 这两者形态不同，混用会直接抛 `TypeError`。
 */
export interface QualityReportCharts {
  /** 桶名（如 `"0.6-0.8"`）→ 落入该桶的样本数 */
  score_histogram: CountDistribution
  metric_radar: {
    labels: string[]
    values: number[]
  }
}

/** `POST /api/quality/report` */
export interface QualityReportResponse {
  total_samples: number
  passed_samples: number
  filtered_samples: number
  pass_rate: number
  /** 桶名 → 条数 */
  score_distribution: CountDistribution
  /** 目前后端恒为空对象 */
  filter_statistics: Record<string, unknown>
  /** 指标名 → 统计量 */
  metric_summary: Record<string, MetricStats>
  dedup_summary: DedupSummary
  improvement_suggestions: string[]
  charts: QualityReportCharts
}

/** `POST /api/quality/clean` */
export interface CleanResponse {
  original_count: number
  cleaned_count: number
  dropped_count: number
  changed_count: number
  /** 语言代码 → 条数 */
  language_distribution: CountDistribution
  issues: {
    noise_removed: number
    format_normalized: number
    dropped: number
  }
}

/** `POST /api/quality/annotate` */
export interface AnnotateResponse {
  total_items: number
  entity_count: number
  avg_entities_per_item: number
  intent_distribution: CountDistribution
  sentiment_distribution: CountDistribution
  /** 标注取的是哪个字段 */
  text_key: string
}

/** `POST /api/quality/benchmark` */
export interface BenchmarkResponse {
  sample_count: number
  /** 指标名 → 数值（保留的指标子集） */
  metrics: CountDistribution
  /** 全量指标 */
  all_metrics: CountDistribution
  threshold: number
  /** ISO 8601 */
  timestamp: string
}

// ============ 导出 ============

export interface ExportFormatsResponse {
  formats: string[]
}

/**
 * `POST /api/export/preview`
 *
 * `converted_data` 的字段随目标格式而变（alpaca 与 sharegpt 的键不同），
 * 所以只能是开放对象——这也正是页面用 `Object.keys(converted_data[0])`
 * 动态生成表格列的原因。
 */
export interface ExportPreviewResponse {
  format: string
  original_data: DataItem[]
  converted_data: Record<string, unknown>[]
  format_info: {
    format: string
    total_items: number
    preview_items: number
    fields: string[]
    required_fields: string[]
  }
  warnings: string[]
}

/** `POST /api/export/batch` */
export interface BatchExportResponse {
  success: boolean
  /** 数据集名 → (格式名 → 落盘路径) */
  results: Record<string, Record<string, string>>
}

// ============ 多模态 ============

/** `ImageInfo.to_dict()`（`augmentor/data/image.py`） */
export interface ImageInfo {
  path: string
  format: string
  width: number
  height: number
  mode: string
  size_bytes: number
  valid: boolean
  error: string
  metadata: Record<string, unknown>
}

/** `AudioInfo.to_dict()`（`augmentor/data/audio.py`） */
export interface AudioInfo {
  path: string
  format: string
  /** 秒 */
  duration: number
  sample_rate: number
  channels: number
  size_bytes: number
  valid: boolean
  error: string
  metadata: Record<string, unknown>
}

/** `MultimodalRecord.to_dict()` */
export interface MultimodalRecord {
  text: string
  image: ImageInfo | null
  audio: AudioInfo | null
  modalities: string[]
  valid: boolean
  errors: string[]
}

export interface MultimodalFormatsResponse {
  image_extensions: string[]
  audio_extensions: string[]
}

/** `POST /api/multimodal/scan`（`generate_report()` 的字段 + 逐条记录） */
export interface MultimodalScanResponse {
  total_records: number
  valid_records: number
  invalid_records: number
  /** 模态名 → 条数 */
  modality_counts: CountDistribution
  error_count: number
  errors: string[]
  /** A401：被吃掉的东西的条数（同名同模态互相覆盖 + 子目录整只跳过） */
  warning_count: number
  /** A401：逐条点名（哪一只被哪一只覆盖、哪个子目录没扫） */
  warnings: string[]
  /** A402：`errors` 那一格硬截 20 ⇒ 这一旗说「被截了没有」 */
  errors_truncated: boolean
  /** A402：逐条记录那一维被截了没有（`total_records` 仍是真数） */
  records_truncated: boolean
  records: MultimodalRecord[]
}

// ============ 配置与健康检查 ============

export interface AppConfig {
  default_model: string
  augmentation: {
    variants_per_seed: number
    num_threads: number
  }
  quality: {
    enabled: boolean
    threshold: number
  }
  dedup: {
    enabled: boolean
    threshold: number
  }
  export: {
    default_format: string
    formats: string[]
  }
  vector: {
    enabled: boolean
    backend: string
    dimension: number
    storage_dir: string
    collection: string
  }
  rag: {
    enabled: boolean
    default_format: string
    chunk_size: number
    chunk_overlap: number
  }
  multimodal: {
    enabled: boolean
    image_extensions: string[]
    audio_extensions: string[]
  }
  /** 只读节：不在 `POST /api/config` 的写入清单里（`WRITABLE_SECTIONS` 七节），改了要重启 */
  versioning: {
    enabled: boolean
  }
  visualization: {
    enabled: boolean
  }
  /**
   * 只读节（L327 / A272）：同样不在写入清单里 —— 改它要改 `config.yaml` 并重启。
   * 四只键从 L217 起就有正牌读者（语言画像与翻译两条端点在运行时消费它们），
   * 所以整节可见；**可见 ≠ 可改**。
   */
  multilingual: {
    enabled: boolean
    default_target_lang: string
    supported_langs: string[]
    translate_batch_size: number
  }
  /**
   * 只读节（t128）：不在写入清单里；`max_upload_bytes` 供上传前 `file.size` 预检。
   * 其余 web 键（数据白名单等部署细节）后端不回显。
   */
  web: {
    max_upload_bytes: number
  }
}

/** `POST /api/config` */
export interface UpdateConfigResponse {
  success: boolean
  message: string
  /**
   * 请求里**没有写进配置**的键清单；`success` 恒为 true，落没落盘要看这一格与文案主干。
   * 形状两种：`section.key`（节内未知子键）与 `section`（整节不在写入清单里或节名拼错）。
   */
  ignored_keys?: string[]
}

export interface ModelsResponse {
  models: string[]
  default: string
}

/** `GET /api/health` */
export interface HealthResponse {
  status: string
  version: string
}

// ============ 服务状态（`GET /api/status`）============

/**
 * 可选依赖诊断（`DiagnosticsReport.to_dict()`）
 *
 * `all_required_present` 与 `available_count` 在后端是**计算属性**而非字段，
 * 但它们出现在响应里，因此这里照实声明。
 */
export interface DependencyDiagnostics {
  installed: Record<string, boolean>
  missing: string[]
  degraded_features: string[]
  all_required_present: boolean
  available_count: number
}

/**
 * 磁盘响应缓存的只读读数（`GET /api/status` 的 `response_cache`）
 *
 * 与后端 `api/routes/status.py` 的 `ResponseCacheStats` 同形：它是
 * `DiskCache.stats` 的安全子集，**不含缓存目录**（服务端部署路径不回显）。
 * `hit_rate` 是 0–1 的比例，展示面自己乘 100。
 */
export interface ResponseCacheStats {
  entries: number
  total_size_bytes: number
  max_bytes: number | null
  hits: number
  misses: number
  hit_rate: number
}

/**
 * `GET /api/status`
 *
 * 与 `/api/health` 的区别：health 只报存活（给容器探针用，刻意不含可能失败的
 * 字段），status 会真的去构造管道并检查依赖，因此可能比 health 慢或失败。
 */
export interface StatusResponse {
  /**
   * `ok`：一切正常；`degraded`：管道不可用，HTTP 同时是 503（响应体键集不变，
   * t108 / t128）。后端是 `Literal["ok", "degraded"]`，这里保持同值域。
   */
  status: 'ok' | 'degraded'
  version: string
  model_default: string
  model_available: boolean
  /**
   * 管道缺失（或没有模型后端）时两键为 `null`，与「后端在、重试过 0 次」不是一回事，
   * 渲染面不能把 `null` 折成 `0`。
   */
  model_retry_count: number | null
  model_retry_wait_seconds: number | null
  model_generate_seconds: number | null
  /**
   * 磁盘响应缓存的命中读数；没有模型后端或没启用缓存时是 `null`
   * （旧后端可能整个键都不发 ⇒ 渲染面按 `== null` 判，且不能折成 0）。
   */
  response_cache: ResponseCacheStats | null
  dependencies: DependencyDiagnostics
  /**
   * 模型后端分类（t108）：`unconfigured` / `unreachable` / `timeout`；健康时为 `null`。
   * 旧后端不发这个键 ⇒ 可缺席。
   */
  model_state?: string | null
}

/** `POST /api/cache/response/clear` 的回执：清空磁盘响应缓存 */
export interface ClearResponseCacheResponse {
  success: boolean
  /** 清空**之前**的条目数（清空后恒为 0） */
  cleared: number
  message: string
}

// ============ 隐私脱敏 ============

/** `GET /api/privacy/patterns`：可用的 PII 模式名 */
export interface PiiPatternsResponse {
  default: string[]
  extra: string[]
}

/**
 * 脱敏报告（`SanitizeReport.to_dict()`）
 *
 * `matches` 是「模式名 → 命中次数」，`total_matches` 是它的总和（后端计算属性）。
 */
export interface SanitizeReport {
  total_items: number
  touched_items: number
  matches: CountDistribution
  total_matches: number
}

/** `POST /api/privacy/sanitize`：脱敏后的数据 + 报告 */
export interface SanitizeResponse {
  items: DataItem[]
  report: SanitizeReport
}

// ============ 泄漏检测 ============

/**
 * `POST /api/leakage/check`
 *
 * `total_leaks` / `leak_rate` / `is_clean` 是 `LeakageReport` 上的计算属性，
 * 必须声明——它们确实在响应里。
 */
export interface LeakageResponse {
  train_size: number
  test_size: number
  exact_leaks: number
  fuzzy_leaks: number
  total_leaks: number
  leak_rate: number
  is_clean: boolean
  leaked_examples: Record<string, unknown>[]
}

// ============ 数据集就绪审计 ============

/**
 * `POST /api/audit`
 *
 * 后端直接拿 `AuditReport`（dataclass）当 response_model，因此这里的字段
 * 与它的 `to_dict()` 完全一致。
 */
export interface AuditResponse {
  total_items: number
  pii_matches: number
  duplicate_count: number
  duplicate_rate: number
  empty_field_rate: number
  leak_count: number
  leak_rate: number
  findings: string[]
  ready: boolean
}

// ============ 离群点与画像 ============

/** 单条离群样本（`{index, value, item}`） */
export interface OutlierEntry {
  index: number
  value: number
  item: DataItem
}

/** `POST /api/quality/outliers` */
export interface OutliersResponse {
  total_items: number
  outlier_count: number
  outlier_rate: number
  method: string
  threshold: number
  field: string
  outliers: OutlierEntry[]
}

/** 长度分布统计（单位：字符数） */
export interface LengthStats {
  min: number
  max: number
  avg: number
  median: number
}

/** 单个高频关键词（`DataProfiler._top_keywords()`） */
export interface KeywordCount {
  keyword: string
  count: number
}

/**
 * `POST /api/quality/profiling`
 *
 * 两个容易写错的点（`augmentor/profiling.py`）：
 * - `field_completeness` 是**字段名 → 非空率（0~1）**的扁平字典，
 *   不是「字段名 → 字段画像对象」。`_field_completeness()` 返回 `Dict[str, float]`。
 * - `length_stats` 在空数据集上是 `{}`（`profile()` 的早退分支），
 *   所以这里用 `Partial` —— 四个字段要么全在，要么全不在。
 */
export interface ProfilingResponse {
  total_items: number
  /** 字段名 → 非空率（0~1） */
  field_completeness: Record<string, number>
  length_stats: Partial<LengthStats>
  duplicate_rate: number
  language_distribution: CountDistribution
  /** 按频次降序 */
  top_keywords: KeywordCount[]
}

/**
 * `POST /api/dataset/language-profile`
 *
 * `supported_langs` / `default_target_lang` 是**本次生效值**（取自
 * `config.multilingual.*`），不是常量 —— 换配置就换值，所以渲染时要显出来而不是
 * 在前端写死一张语言表。`outside_supported` 里出现 `mixed` 不是错误：它是检测标签
 * 而不是语言码（`api/routes/language.py` 的模型注释）。
 */
export interface LanguageProfileResponse {
  total_items: number
  /** 检测标签 → 条数 */
  distribution: Record<string, number>
  /** 检测标签 → 占比（0~1） */
  ratios: Record<string, number>
  outside_supported: string[]
  supported_langs: string[]
  default_target_lang: string
}

/**
 * `POST /api/dataset/translate`
 *
 * 这是**按 token 计费**的那条路径，所以响应里有两组必须一起读的键：
 *
 * * 失败回执四键（`failed` / `failed_indices` / `errors` / `errors_truncated`）——
 *   `items` 单独读不出失败：没翻成的条目**回退原文**，形状与成功时一模一样。
 *   `failed_indices` 是全数据集下标（跨批已折算），可直接指回 `input_file`；
 *   `errors` 只有前 20 条样本，`errors_truncated` 说明样本是否被收窄，而计数与下标不随之收窄。
 * * `output_file`（A283①，L236 加的落盘口）——请求没给落点时是 `null`，给了就是
 *   **已 resolve 的绝对路径**。落盘那份与响应里的 `items` 逐格同形，因此**失败条目同样
 *   以原文躺在产物里**：产物本身不诚实，诚实读数只在回执四键上。
 */
export interface TranslateErrorSample {
  index: number
  error: string
}

/** C19：单次翻译请求的 token / 费用账本读数（估算口径，不是模型分词器精确值）。 */
export interface TokenUsage {
  calls: number
  prompt_tokens: number
  completion_tokens: number
  total_tokens: number
  estimated: boolean
  estimated_cost_usd: number
}

export interface TranslateResponse {
  total: number
  batches: number
  batch_size: number
  target_lang: string
  supported_langs: string[]
  items: Record<string, unknown>[]
  output_file: string | null
  failed: number
  failed_indices: number[]
  skipped: number
  skipped_indices: number[]
  errors: TranslateErrorSample[]
  errors_truncated: boolean
  token_usage: TokenUsage
}

/**
 * `POST /api/dataset/evaluate`
 *
 * `details` 在 `include_details=false` 时是**空数组**，而 `sample_count` 仍是真实条数
 * —— 别看 details 长度判断有没有跑成。契约里那个默认值是 true，是本层显式关掉的
 * （页面不渲逐条明细）。`metrics` 的键集随配置里的 `evaluation.metrics` 变，
 * 所以按字典渲染而不是列死。
 */
export interface EvaluateResponse {
  metrics: Record<string, number>
  sample_count: number
  details: Record<string, unknown>[]
}

/**
 * `GET /api/dataset/vector-status`
 *
 * `enabled` 是「增强结束时自动建库」那只闸的**生效值**，`exists` 是磁盘上究竟有没有
 * 一份可读回的索引。两件事分开看：`enabled=false` 且 `exists=true` 是上一轮建过、
 * 这一轮关了闸；`enabled=true` 且 `exists=false` 是配了还没跑过。
 */
export interface VectorStatusResponse {
  enabled: boolean
  exists: boolean
  count: number
  backend: string
  dimension: number
  collection: string
  storage_dir: string
}

/**
 * `POST /api/dataset/search` 的高亮条目
 *
 * 值固定是三段 `[命中前, 命中文本, 命中后]`（SDK `_generate_highlights` 用切片拼出），
 * 这里写成 `string[]` 而不是元组：页面只按位取用，元组类型会让测试里的夹具
 * 为了迁就类型而少写段数，反而测不出「少一段」这种真实畸形。
 */
export interface SearchHighlightItem {
  /** 命中条目在**整份文件**里的下标，可直接指回 `input_file` */
  index: number
  highlights: Record<string, string[]>
}

/**
 * `POST /api/dataset/search`
 *
 * `highlights` 只在**子串能落进原文**的那几路非空：实测 `method=regex` 时
 * `total_matches=1` 而 `highlights=[]`。所以「命中条数」与「高亮段数」必须分开渲染
 * —— 用高亮为空来表示「没搜到」会把 regex 那一档报成零命中。
 * 后四键只在本次请求真的消费了它时非空（`fuzzy` 才带阈值、`ngram` 才带 n、
 * 传了 `filters` 才带过滤读数），因此全部可空。
 */
export interface SearchResponse {
  query: string
  method: string
  total_matches: number
  query_time_ms: number
  items: Record<string, unknown>[]
  highlights: SearchHighlightItem[]
  fuzzy_threshold: number | null
  ngram_n: number | null
  applied_filters: Record<string, unknown>[] | null
  matches_before_filters: number | null
}

/** 一条验证问题（`ValidationIssue.to_dict()` 的键） */
export interface DatasetValidationIssue {
  field: string
  message: string
  /** 与 SDK `ValidationSeverity` 的三个枚举值一一对应 */
  severity: 'error' | 'warning' | 'info'
  index: number | null
}

/**
 * `POST /api/dataset/validate`
 *
 * `issues` 是 SDK 收窄过的**样本**（`ValidationResult.to_dict()` 取前 100 条），
 * 而 `error_count` / `warning_count` 按全量算 ⇒ 「警告 137 条、表里只有 100 行」
 * 是正常读数，页面不能拿样本行数当总数。
 */
export interface DatasetValidationResponse {
  is_valid: boolean
  total_items: number
  valid_items: number
  error_count: number
  warning_count: number
  issues: DatasetValidationIssue[]
}

/**
 * `POST /api/dataset/auto-config`
 *
 * `reasoning` 是**逐条理由的清单**而不是单串文本（实测：`["重复率 0.00 较低，去重阈值下调至 0.85"]`）。
 * `source_stats` 是观测值原样带回，实测 `quality_pass_rate` 可以为 `null`
 * （那份夹具没有可判质量的字段）⇒ 渲染必须走空值分支，不能假设一定有数。
 */
export interface AutoConfigResponse {
  quality_threshold: number
  dedup_threshold: number
  recommended_sample_size: number
  reasoning: string[]
  source_stats: Record<string, unknown>
}

// ============ 影响评估 / 语义检索（A279 第三批接线，L227） ============

/**
 * `impact` 里 `before` / `after` 两侧的同一份快照
 *
 * 六个键逐字来自 `augmentor/impact.py:24` 的 `AugmentationMetrics.to_dict()`。
 * `extra` 是 SDK 留的开放扩展位（现为空对象），所以不假装知道它有什么。
 */
export interface ImpactSnapshot {
  total_items: number
  unique_instructions: number
  avg_length: number
  length_std: number
  duplicate_rate: number
  extra: Record<string, unknown>
}

/**
 * `POST /api/dataset/impact`
 *
 * `gains` 固定四项（实测：`scale_gain` / `diversity_gain` / `dedup_gain` /
 * `length_spread_gain`），值可正可负，0.0 的含义随项不同——「规模没涨」与「重复率没降」
 * 不是一回事，所以页面按项逐个显示，不合并成一个总分。
 * `beneficial` 是路由替调用方做的判定（口径 `min_scale_gain`），不是四项之一的名字。
 */
export interface ImpactResponse {
  before: ImpactSnapshot
  after: ImpactSnapshot
  gains: Record<string, number>
  beneficial: boolean
}

/** 语义检索的单条命中：`item` 是原条目整份回带，`text` 是参与编码的那个字段的值 */
export interface SemanticSearchHit {
  index: number
  score: number
  text: string
  item: Record<string, unknown>
}

/**
 * `POST /api/dataset/semantic-search`
 *
 * `backend` / `dimension` / `collection` 是**本次生效值**（取自 `config.vector.*`），
 * 契约注释写得明说：`dimension` 一改排名就变，不回显生效值就等于让调用方猜 ⇒ 页面要显示。
 * `total` 实测就是 `results` 的长度（`top_k` 上限收窄后一致），不是「库里总条数」。
 * 空查询实测**照样回条目且 score 全 0**（退化读数），所以页面必须在门口拦住空串。
 */
export interface SemanticSearchResponse {
  query: string
  total: number
  backend: string
  dimension: number
  collection: string
  results: SemanticSearchHit[]
}

// ============ 字段级统计 / 特征普查 / 双集对比（A279 第四批接线，L228） ============

/**
 * `field_statistics` 里单个字段的一行
 *
 * 十二个键逐字取自真实回执（`DatasetStatistics` 的字段级统计）。
 * `top_values` 是 `[值, 次数]` 的**二元组数组**，不是 `{值: 次数}` 的字典——
 * 这一点与 `content_statistics.vocabulary.top_words` 同形，与
 * `GET /api/analyze/{file}` 里那个 `top_words` 对象**不同形**，两者不能共用一个渲染器。
 */
export interface FieldStatisticsEntry {
  field_name: string
  total_count: number
  filled_count: number
  empty_count: number
  fill_rate: number
  avg_length: number
  min_length: number
  max_length: number
  median_length: number
  std_deviation: number
  unique_count: number
  top_values: [string, number][]
}

/**
 * `POST /api/dataset/stats`
 *
 * `field_statistics` / `quality_metrics` 在契约面上是 `additionalProperties` 开放的字典，
 * 键名**来自数据集本身**（实测：`a.json` 回 `instruction` 与 `output`），所以页面按回执的键渲染，
 * 不在 TSX 里写字段名清单。`summary` 是后端已经排好多行的文本，重排它就是二次说谎的机会。
 * 实测坑一：`fields` 里给一个数据集没有的键，端点照样回 **200** 并给这一格填全零（幽灵字段），
 * 所以「可选字段清单」只能来自回执，不能来自猜测。
 * 实测坑二：空数据集（`[]`）回执是 `total_items: 0` 且 **三个字典全空**——
 * `field_statistics`、`quality_metrics` 是 `{}`，`content_statistics` 也是 `{}` 而不是
 * 「有结构但值为零」，两个子键一个都不出现。所以这里把两个子键标成可选，
 * 页面按「键在不在」分档渲染，而不是替端点编一个 0。
 */
export interface StatisticsResponse {
  dataset_name: string
  total_items: number
  summary: string
  field_statistics: Record<string, FieldStatisticsEntry>
  content_statistics: {
    text_length?: { avg: number; min: number; max: number; total: number }
    vocabulary?: {
      total_words: number
      unique_words: number
      top_words: [string, number][]
    }
  }
  quality_metrics: Record<string, number>
}

/** 单个字段的特征行；`description` 实测只有「常规特征」与「稀疏特征」两种措辞 */
export interface FieldFeatureEntry {
  name: string
  feature_type: string
  coverage: number
  unique_ratio: number
  description: string
}

/**
 * `POST /api/dataset/features`
 *
 * 稀疏判据住在 `augmentor/feature_detect.py:59` 的 `min_coverage`（出厂默认 0.1），
 * **这只端点不接受调用方改它**（请求模型只有 `input_file`，实测多送 `text_field` 会被静默忽略），
 * 所以页面只读不装旋钮。`feature_type` 是 `_infer_type` 的五档字面量之一
 * （`numeric` / `text` / `boolean` / `mixed` / `unknown`，实测全空字段落进 `unknown` 且
 * 同时被标成稀疏特征），后端没有对应常数可引，所以渲染时未知值原样显示而不编标签。
 * `intent_distribution` 是**条数**（键只包含真出现过的意图），与「覆盖度分析」那张图的
 * 同一分类器占比是一个数据的两副口径；实测空集与「一句问话都没有」的集都会回 `{}`。
 */
export interface FeaturesResponse {
  total_items: number
  field_features: FieldFeatureEntry[]
  sparse_fields: string[]
  intent_distribution: Record<string, number>
}

/** 质量面的单集分数与两侧差值共用这一格形状 */
export interface QualityScoreFace {
  avg_score: number
  pass_rate: number
  min_score: number
  max_score: number
}

/**
 * `compare` 的质量侧（`DatasetComparator.compare().to_dict()`）
 *
 * `winner` 实测三态：`"a"` / `"b"` / `"tie"`（同一份文件自己比自己就是 `tie`），
 * 页面按三态渲染而不是「有 winner 就行」。
 *
 * **相似度不在这一面**（账本 **A287**，L329 收口）：原先这里有两个键
 * `similarity_to_a` / `similarity_to_b`，而 `augmentor/comparison.py` 里只出现过
 * dataclass 默认值与 `to_dict()` 两处、**全仓没有任何赋值点** ⇒ 它们恒为 `0.0`
 * （两份完全不同的数据也照样 `0.0`）。恒零的数会被读成「A 与 B 毫不相似」，
 * 真相是「这一档从未被计算」⇒ **已从这一面删掉**。
 *
 * 相似度的唯一权威是**重叠面** `overlap_comparison.metrics.similarity_score`
 * （匹配键集合的 Jaccard 相似度）⇒ 要相似度就去那一面取，别在质量面找。
 */
export interface QualityComparisonFace {
  dataset_a_name: string
  dataset_b_name: string
  dataset_a_count: number
  dataset_b_count: number
  quality_a: QualityScoreFace
  quality_b: QualityScoreFace
  quality_diff: QualityScoreFace
  dedup_a: { duplication_rate: number; unique_count: number }
  dedup_b: { duplication_rate: number; unique_count: number }
  length_a: { avg: number; min: number; max: number; std: number }
  length_b: { avg: number; min: number; max: number; std: number }
  vocabulary_a: { unique_chars: number; total_chars: number }
  vocabulary_b: { unique_chars: number; total_chars: number }
  winner: string
  summary: string
}

/**
 * 重叠面的单字段行
 *
 * 明细条目的形状是**固定的三元组** `{instruction, value_a, value_b}`
 * （`augmentor/compare_enhanced.py:289`）：`_compare_fields` 压根不接受 `key_fields`，
 * 逐条配对口径永远是 `instruction`。所以「换匹配键」只动 `metrics` 那一组数，
 * 这张表的行不会跟着变——这一档不写清就会被读成「明细也跟着我选的键走」。
 */
export interface FieldComparisonEntry {
  field_name: string
  in_a_only: number
  in_b_only: number
  in_both: number
  type_mismatches: number
  value_differences: Record<string, unknown>[]
}

/**
 * `compare` 的重叠面（`compare_datasets_enhanced`）
 *
 * `key_fields` 的默认权威**不在请求模型里**（`CompareRequest.key_fields` 默认 `None`），
 * 而在 `augmentor/compare_enhanced.py:126` 的 `key_fields or ["instruction"]`。
 * 实测「同问不同答」的一对数据集（instruction 全同、output 全不同）：默认 ⇒ `common_items 4`、
 * `similarity_score 1.0`，换成 `output` ⇒ `0` 与 `0.0`——这一档真动重叠面的数，但它**只**动
 * `metrics`：同一响应里 `field_comparisons` 连同 `value_differences` 逐字节不变（明细永远按
 * `instruction` 配对，见上一条注）。实测坑：给一个两侧都没有的键 ⇒ `common_items: 1`、
 * `similarity_score: 1.0`（取键时全部塌成同一个空标识）——幽灵匹配键比幽灵字段名更危险，
 * 它把「毫无重叠」谎报成「完全重叠」。所以页面的候选只能来自回执的 `field_comparisons` 键。
 * `size_ratio` 声明是 `float`，但 `compare_enhanced.py:190` 在 B 侧为空时存的是
 * `float('inf')`，Pydantic 序列化到线上是 **`null`**（实测 `size_b: 0` 那一条）——
 * 严格 JSON 面是安全的，但 TS 不能把它当纯 `number`，故这里标 `number | null`（账本 **A288**）。
 */
export interface OverlapComparisonFace {
  dataset_a_name: string
  dataset_b_name: string
  metrics: {
    size_a: number
    size_b: number
    size_diff: number
    size_ratio: number | null
    common_items: number
    unique_a: number
    unique_b: number
    similarity_score: number
    field_overlap: number
  }
  field_comparisons: Record<string, FieldComparisonEntry>
  summary: string
  recommendations: string[]
}

/** `POST /api/dataset/compare`：两个面各自带 `summary`，不是一句话的两半，是两套口径 */
export interface CompareResponse {
  quality_comparison: QualityComparisonFace
  overlap_comparison: OverlapComparisonFace
}

// ============ 写盘型数据集变换（A279 第五批接线，L229） ============

/**
 * `POST /api/dataset/convert`（与 `converter.convert_file()` 的返回键一一对应）
 *
 * 两个「名字」键回的都是**实际生效值**：请求省略 `source_format` 时这里给的是推断结果
 * （实测 `a.json` 回 `json`），不是空串——所以页面显示回执这两格，而不是回显用户的选择。
 * `input_file` / `output_file` 回的是解析后的**绝对路径**（与导出类端点同一口径，
 * `docs/augmentor/API.md` 的 dataset 分组说明里已把「落盘后的绝对路径」当成对外形状写明）。
 * 读写两侧的合法拼法**不是同一份清单**：读边十三项含 `xls`，写边十二项不含
 * （`augmentor/converter.py:58` 明确拒写老 BIFF 容器），所以两个下拉各用各的清单。
 */
export interface ConvertResponse {
  input_file: string
  output_file: string
  source_format: string
  target_format: string
  input_count: number
  output_count: number
}

/**
 * `POST /api/dataset/merge`；`removed_duplicates` 只在 `deduplicate` 为真时非零（实测开去重 5/5、关去重 10/0）。
 * SDK 的 `truncated_by_max_items`（`augmentor/dataset_ops.py:229`）自 L334/A290 起上线：四档全接。
 * 截断与去重删除**分开报**，`max_items` 不再静默改产物条数（账本 **A290** 已修）。
 */
export interface MergeResponse {
  input_files: number
  output_file: string
  total_input: number
  total_output: number
  removed_duplicates: number
  truncated_by_max_items: number
}

/** `POST /api/dataset/split` 的单支产物：落盘绝对路径 + 条数（**0 条也占一格**） */
export interface SplitPart {
  file: string
  count: number
}

/**
 * `POST /api/dataset/split`
 *
 * `splits` 恒有 `train` / `val` / `test` 三键（实测 `0.8/0.1/0.1` 打 6 条时 `test` 是
 * `count: 0` 而**不是缺键**），所以页面按回执的键渲染表格，但不要把「少一段」当成可能形状。
 * `output_dir` 与每支的 `file` 都是解析后的绝对路径。
 */
export interface SplitResponse {
  input_file: string
  output_dir: string
  splits: Record<string, SplitPart>
}

// ============ 采样 / 聚合 / RAG 转换（A279 第六批接线，L230） ============

/**
 * `POST /api/dataset/sample`（与 `DatasetOperations.sample_file()` 的返回键一一对应）
 *
 * `output_count` 可以合法地是 **0**：`size=0`，或 `ratio` 小到 `int()` 归零，实测都是
 * 200 并在盘上留一份内容为 `[]` 的空文件（不是「不落盘」也不是报错）。`input_file` /
 * `output_file` 都是解析后的绝对路径；回执只报「从哪读、写到哪、几条进几条出」，L336/A296 起另带真实组数。
 */
export interface SampleResponse {
  input_file: string
  output_file: string
  input_count: number
  output_count: number
  stratify_group_count: number
}

/**
 * `POST /api/dataset/aggregate` 回执里 `conflicts` 的一项
 *
 * 只有 `strategy="consistent"` 那一档会产出（其余三档实测恒为 `[]`）。四键由
 * `augmentor/aggregator.py` 的 `aggregate_consistent()` 现造，`values` 与 `sources`
 * **等长且逐位对应**（同一个源出现两次就报两次，实测 `sources: ["甲","甲","乙","乙"]`）。
 *
 * `same_source` 点名**分歧发生在同一个来源内部还是跨来源**（A297）：`true` = 同一份文件
 * 里同问不同答（这两条永不落地），`false` = 两个来源对同一个 key 给了不同答案。改前这一
 * 格不区分 ⇒ 一份内部有重复提问的数据集会交出空的产物，而回执只说「冲突 N 处」。
 */
export interface AggregateConflict {
  key: string
  values: string[]
  sources: string[]
  same_source: boolean
}

/**
 * `POST /api/dataset/aggregate`
 *
 * `aggregated_count` 是**落盘条数**，`source_counts` 是各源**读进来**的条数，两者不必
 * 有关系（实测 consistent 单源同问不同答 ⇒ `source_counts {"甲":2}` 而 `aggregated_count 0`：
 * 两条都被判成冲突整份丢掉）。`conflicts` 是**明细整份上线**，与本组「写盘变换类只回写到哪、
 * 写了多少」不一致；L334/A293 起明细截断 20 条并补 conflict_count / conflicts_truncated，回执取自 to_dict()（已修）。
 */
export interface AggregateResponse {
  output_file: string
  aggregated_count: number
  source_counts: Record<string, number>
  removed_duplicates: number
  conflicts: AggregateConflict[]
  conflict_count: number
  conflicts_truncated: number
}

/**
 * `POST /api/dataset/rag`
 *
 * `format` 回的是**生效**的那一档：请求省略（或送空串，两者实测等价）时它给的是
 * `config.rag.default_format`（实测 `llamaindex`），不是空串 ⇒ 页面照抄回执。
 * `record_count` 实测三档都等于 `input_count`（短文本不触发切块），但三档落盘的**键集
 * 各不相同**（langchain 2 键 / llamaindex 6 键 / custom 5 键），所以这一格不能读成
 * 「条数 = 块数」的保证。
 */
export interface RagResponse {
  output_file: string
  format: string
  input_count: number
  record_count: number
}

// ============ 系统 · 数据备份（A279 第七批接线，L231） ============

/**
 * `GET /api/system/backups` 列表里的一项，也是 `POST /api/system/backups` 的整份回执
 * （与 `BackupInfo.to_dict()` 的八键逐字相等）
 *
 * `backup_id` **就是创建时传的 `name`**（省略时才是 `backup_<YYYYmmdd_HHMMSS>`），所以
 * 同名创建两次会覆盖同一份文件，索引里那一行跟着更新成新读数（**A298 已于 L250 收口**；
 * 改前按次追加 ⇒ 列表两行而磁盘只有一份）。`source_path` / `backup_path` 是**服务端的绝对
 * 路径**，页面照抄显示。`timestamp` 是 isoformat，且与 id 里那个秒级时间戳来自**同一次**
 * `datetime.now()`（**A303 已于 L250 收口**，改前是两次调用、跨秒对不上）。`checksum` 是备份
 * 文件的 sha256，恢复前重算比对、对不上就抛（**A299 已于 L243 收口**），所以它不是「历史的
 * 完整性保证」，而是「这一次恢复会不会拦」。
 *
 * `name` 是**调用方自己起的那个名字**（**A335 / L329**）：给了 `name` 就是它，没给就是
 * `null`（那时 `backup_id` 是服务端编的时间戳 id）。从 `backup_id` 看不出「这个 id 是我起的
 * 还是服务端编的」——只能靠 `backup_` 前缀去猜，而那只在**没给名字**时成立 ⇒ 这一格
 * 把那件事说清。存量索引行（L329 之前写下的）没有这一格 ⇒ 读出来是 `null`。
 */
export interface BackupInfo {
  backup_id: string
  timestamp: string
  source_path: string
  backup_path: string
  item_count: number
  file_size: number
  checksum: string
  name: string | null
}

/** `GET /api/system/backups`：空目录实测回 `{"backups": []}`，不是 404 也不是 null */
export interface BackupListResponse {
  backups: BackupInfo[]
}

/**
 * `POST /api/system/backups/{backup_id}/restore`
 *
 * 落点键叫 **`output_path`**，而同族其余五只写盘端点叫 `output_file`（`split` 叫
 * `output_dir`）——这一格是 SDK `restore()` 的返回键原样上线，不是笔误可改的（账本 A277
 * 当年订正的正是「文档把这一族一律写成 `output_path`」）。恢复**覆盖**目标文件（实测把
 * 一份写有别的内容的文件整份换掉），但**校验和不匹配会拦**：库里在覆盖输出路径之前抛
 * `BackupIntegrityError`，端点回 **409**、一个字节都不写（账本 A299，L243 收口）。
 */
export interface RestoreBackupResponse {
  backup_id: string
  output_path: string
  item_count: number
}

/**
 * 一只备份的完整性读数：`GET /api/system/backups/verify` 的列表元素
 *
 * SDK 侧那份返回是「以 `backup_id` 为键的字典」，端点把它摊成列表并把键名写成字段
 * （动态键在 OpenAPI 里落进 `additionalProperties: true` 的自由字典，客户拿不到稳定
 * 字段名，账本 A278）。`checksum_match` 是**重算 sha256 与索引里那一格比**的结果；
 * 文件不在或长度为 0 时 `exists` 与 `checksum_match` 同为 false（实测形状）。
 */
export interface BackupVerifyEntry {
  backup_id: string
  exists: boolean
  checksum_match: boolean
  item_count: number
  timestamp: string
}

/**
 * `GET /api/system/backups/verify`：目录不存在时回 **空列表**（200），不是 404，
 * 也不会把目录建出来；`backup_id` 给一个索引里没有的名字同样回空列表
 */
export interface BackupVerifyResponse {
  results: BackupVerifyEntry[]
}

/** `POST /api/system/backups/cleanup`：`max_backups` 是**保留份数**，0 与负数一律 400 */
export interface BackupCleanupResponse {
  deleted_count: number
  max_backups: number
}

/**
 * 依赖注册表里的一条数据集登记
 *
 * `GET /api/system/dependency/datasets` 的元素，也是 `POST` 同一路径的回执（两侧同为
 * `DatasetInfo.to_dict()`，实测九键逐字相同）。`dataset_id` 是 **`md5(name)[:8]`**——
 * 只由名字决定，所以**同名再登记回 409**（A306 / L332 收口）：索引与磁盘仍各 1 条，
 * 原有 `created_at`、描述与标签都不变。`path` 是服务端 resolve 后的
 * **绝对路径**，页面照抄显示。`item_count` 是登记时真读文件数出来的。
 */
export interface DatasetRegistryEntry {
  dataset_id: string
  name: string
  description: string
  path: string
  item_count: number
  created_at: string
  updated_at: string
  tags: string[]
  metadata: Record<string, unknown>
}

/** `GET /api/system/dependency/datasets`：注册表不存在时实测回 `{"datasets": []}`，不是 404 */
export interface DatasetRegistryListResponse {
  datasets: DatasetRegistryEntry[]
}

/** 依赖图的一个节点，实测三键 `{id, name, item_count}` */
export interface DependencyGraphNode {
  id: string
  name: string
  item_count: number
}

/**
 * 依赖图的一条边，实测三键 `{source, target, type}`
 *
 * `type` 是 `derived` / `merged` / `filtered` 那一族字符串。**L338/A309 起** HTTP 补了
 * POST /system/dependency/edges 建边入口，边不再只能由 SDK 的 add_dependency 建立；
 * 页面也已接上这个入口（System 血缘卡上的建边按钮），所以 `edges` 为空只代表真的没有边。
 */
export interface DependencyGraphEdge {
  source: string
  target: string
  type: string
}

/**
 * `validate_dependencies()` 报出的一条问题
 *
 * `type` 有三档：`missing_source`（源数据集不存在）、`missing_target`（目标数据集不存在）
 * 与 **`cycle`（依赖成环）**。第三档是 **A310 / L311** 加的：改前只有前两档，成环时
 * `issues` 为空 ⇒「issues 为空」会被读成「依赖关系没问题」，而一个环会让下游任何按依赖
 * 顺序重建的流程死循环。环那一档的 `message` 点名环上的**登记 id**（不是登记名）。
 */
export interface DependencyGraphIssue {
  type: string
  dependency: {
    source_dataset: string
    target_dataset: string
    dependency_type: string
    description: string
    created_at: string
  }
  message: string
}

/** `GET /api/system/dependency/graph`：三键恒在，空注册表实测 `{"nodes": [], "edges": [], "issues": []}` */
export interface DependencyGraphResponse {
  nodes: DependencyGraphNode[]
  edges: DependencyGraphEdge[]
  issues: DependencyGraphIssue[]
}

// ============ 系统 · 监控 / 自测 / 迁移 / 流式 / 配置校验（A279 第九批接线，L234） ============

/**
 * `POST /api/system/monitor` 的一条告警（`QualityAlert.to_dict()` 的八键）
 *
 * `message` 是**英文原文**（实测逐字 `completeness below threshold: 0.50 < 0.70`），
 * 服务端没有中文那一份，页面照抄。阈值实测为 completeness 0.7 / diversity 0.4 /
 * consistency 0.7，`alert_type` 只见到 `below`，`severity` 只见到 `critical`。
 */
export interface QualityAlertEntry {
  alert_id: string
  metric_name: string
  current_value: number
  threshold_value: number
  alert_type: string
  severity: string
  message: string
  timestamp: string
}

/**
 * `POST /api/system/monitor` 的回执：质量快照
 *
 * `metrics` 的三个键是 `completeness` / `diversity` / `consistency`，但**不是恒在**：
 * 数据集是空数组时实测回 `metrics: {}`（空对象，不是三个 0），所以页面必须按「键在不在」
 * 渲染，不能直接 `metrics.completeness.toFixed(2)`。`alerts` 为空是「这一份没触阈值」，
 * 不是「监控通过」——它只比三个阈值，别的问题一概不查。
 */
export interface QualitySnapshotResponse {
  snapshot_id: string
  timestamp: string
  metrics: Record<string, number>
  alerts: QualityAlertEntry[]
}

/**
 * `POST /api/system/auto-test` 的一条测试结果（`TestResult.to_dict()` 的六键）
 *
 * 内置 default 套件实测恒为五条，`test_id` 依次是 `format_check`（格式检查）/
 * `field_check`（字段检查）/ `quality_check`（质量检查）/ `diversity_check`（多样性检查）/
 * `duplicate_check`（重复检查）。`message` 里那串明细是**截断过的**（实测最多列 5 条，
 * 形如「发现 12 个缺失字段: ['第 1 条数据缺少字段: instruction', …]」），条数与列表长度
 * 不是一回事，页面不许把列表长度当总数显示。
 */
export interface DatasetTestResult {
  test_id: string
  test_name: string
  passed: boolean
  message: string
  execution_time_ms: number
  timestamp: string
}

/**
 * `POST /api/system/auto-test` 的回执：测试套件结果
 *
 * `total_tests` / `passed_tests` / `failed_tests` / `pass_rate` 在 SDK 上是**计算属性**，
 * 服务端显式列出才有（`TestSuiteResponse` 的 docstring 记着这一格）。`suite` 只认
 * `default`：拼错与**空串**都是 400「未知的测试套件: …」，而 `null` 与省略才走默认 ⇒
 * 服务层把页面「服务端默认」那档的空串丢成 `undefined`，这一处哨兵是躲判决的。
 * `pass_rate` 是 0–1 的小数（实测 0.2 = 1/5），页面自己乘 100 再显示百分号。
 */
export interface TestSuiteResponse {
  name: string
  description: string
  total_tests: number
  passed_tests: number
  failed_tests: number
  pass_rate: number
  results: DatasetTestResult[]
}

/**
 * `POST /api/system/migrate` 的回执：迁移结果（`MigrationResult.to_dict()` 的九键）
 *
 * `source_path` / `target_path` 是**服务端 resolve 后的绝对路径**，页面照抄显示。
 * `rules_applied` 默认是三条全用（`rename_instruction` / `rename_output` /
 * `flatten_conversations`），实测 **`rules: []` 与省略等价**——空数组不是「不迁移」，
 * 所以页面那一档要写成「服务端默认（三条全用）」而不是「不迁移」。
 * `flatten_conversations` 对没有 `conversations` 字段的数据**静默无操作**（实测仍回
 * `migrated_items == total_items`、`errors` 为空），回执看不出「这条规则其实没干成事」。
 * 迁移是**破坏性结构变化**：`instruction` → `question`、`output` → `answer`；
 * `input_file` 与 `output_file` 相同时就地改写，服务端放行（实测 200）。
 */
export interface MigrationResponse {
  migration_id: string
  source_path: string
  target_path: string
  total_items: number
  migrated_items: number
  failed_items: number
  rules_applied: string[]
  errors: Record<string, unknown>[]
  timestamp: string
}

/**
 * `POST /api/system/stream` 的回执：流式处理报告，三键恒在
 *
 * **`processed` 各档实测都等于 `total_input`**（none / quality / dedup / clean 四档全是 5），
 * 它数的是「读进来逐条看过」，不是「被改动过」⇒ 页面不能把它渲染成「已处理 N 条（其余丢弃）」，
 * 真正的取舍只在 `total_output` 上（实测 5→5 / 5→3 / 5→4 / 5→4）。
 * `output_format` 只认 json / jsonl（parquet 是 400）；**与 `output_file` 的扩展名不一致时
 * 以 `output_format` 为准，扩展名不改**（实测 `format=json` 写进 `.jsonl` 文件名里，内容是
 * 一整个 JSON 数组）。同名再写一次是**整份覆盖**且字节相同（实测幂等）。
 */
export interface StreamReportResponse {
  total_input: number
  total_output: number
  processed: number
}

/**
 * `POST /api/system/validate-config` 的一条配置问题（`ValidationError.to_dict()` 的四键）
 *
 * `line` 实测**恒为 null**（合法/非法两份配置、YAML 解析错都一样），所以页面不许按行号
 * 排序、也不许承诺「跳到出错行」。`path` 是配置里的点号路径（如 `models.ernie.type`），
 * YAML 解析失败那一档实测是 `yaml`。
 */
export interface ConfigValidationIssue {
  path: string
  message: string
  severity: string
  line: number | null
}

/**
 * `POST /api/system/validate-config` 的回执
 *
 * **校验不通过也是 HTTP 200**，判决只在 body 的 `is_valid` 上——所以这一支的失败不能靠
 * `catch` 抓，页面必须读 `is_valid` 才敢说「配置没问题」。`summary` 是三个桶的计数
 * （`{errors, warnings, info}`），与三条并列列表的 `length` 实测一致。
 * `path` 省略时校验的是**服务自己**正在用的那份（`AUGMENTOR_CONFIG_PATH`，缺省
 * `config.yaml`）；那份文件不存在时也是 200 + `is_valid: false` + 「文件不存在: …」。
 */
export interface ConfigValidationResponse {
  is_valid: boolean
  summary: Record<string, number>
  errors: ConfigValidationIssue[]
  warnings: ConfigValidationIssue[]
  info: ConfigValidationIssue[]
}

/**
 * `POST /api/quality/health-gate` 的健康度分项（`HealthMetricsResponse` 的四键）
 *
 * 四键恒在、都是 0–1 的小数（实测一份半缺字段的数据集：completeness 0.5 / diversity 1.0 /
 * quality_balance 0.0 / coverage 1.0）。**`level` 完全由加权总分档**（`healthy` ≥ 0.7、
 * `moderate` ≥ 0.4、其余 `poor`），而这四个数**一个都不参与门禁判决**——门禁只看
 * `completeness` / `duplicate_rate` / `pass_rate` 三项（见 `HealthGateReport`）。
 */
export interface HealthGateMetrics {
  completeness: number
  diversity: number
  quality_balance: number
  coverage: number
}

/**
 * `POST /api/quality/health-gate` 的健康度评分（`HealthReportResponse` 的五键）
 *
 * `weights` 是**这一次实际用的**四个权重（省略时实测回 `[0.25, 0.25, 0.25, 0.25]`，
 * 顺序对应 completeness / diversity / quality_balance / coverage）。权重**可以为负、也可以
 * 大于 1**（服务端只校验「4 个元素、之和 ≈ 1.0」）⇒ 实测 `weights=[0,0,0,1]` 时一份
 * completeness 只有 0.5 的数据集照样得 `health_score` 1.0 / `level` "healthy"，而
 * `[2.0,-0.5,-0.25,-0.25]` 把同一份数据压到 0.25 / "poor"（账本 A319）⇒ 页面不许把
 * `level` 渲染成「这批数据能不能用」。
 */
export interface HealthGateReport {
  health_score: number
  level: string
  metrics: HealthGateMetrics
  weights: number[]
  total_samples: number
}

/**
 * `POST /api/quality/health-gate` 的门禁判定（`GateReportResponse` 的六键）
 *
 * `verdict` 实测是小写三档 `passed` / `failed` / `warned`，而 **`passed` 对 `warned` 也是
 * `true`**（只有 `block_on_warning` 打开时 warning 才翻成 `failed`）⇒ 页面上「通过」与
 * 「干净」是两句话。`failed_rules` 是**算出来了、不达标**，`errored_rules` 是**规则压根
 * 算不出来**，两种坏该修的东西不同；后者在这一只端点上实测**恒为空**（三条规则的算子与
 * 指标类型都是固定的浮点比较，走不到求值异常那一支）。`metrics` 是门禁**实际看到**的那份
 * 指标（健康四项 + `duplicate_rate`，给了 `pass_rate` 时再加一格），用它可复核判决怎么来的。
 */
export interface HealthGateVerdict {
  verdict: string
  passed: boolean
  failed_rules: string[]
  warned_rules: string[]
  errored_rules: string[]
  metrics: Record<string, number>
}

/**
 * `POST /api/quality/health-gate` 的回执：三键恒在
 *
 * `skipped_rules` 是这一支**最容易被读漏的一格**：`pass_rate` 省略（或送 `null`）时，
 * 那一条规则被**摘掉**并在这里点名（实测 `["pass_rate"]`），而不是判负——因为
 * `GateRule.evaluate()` 对缺失的指标键返回 `False`，不摘就会把「没算这一项」表达成
 * 「算出来不及格」。所以「三条规则全过」与「只跑了两条」在 `verdict` 上同形，
 * 区别只在这一格 ⇒ 页面必须把它渲出来。
 */
export interface HealthGateResponse {
  health: HealthGateReport
  gate: HealthGateVerdict
  skipped_rules: string[]
}

/** `DELETE /api/system/dependency/datasets/{dataset_id}` 的回执（L338/A309） */
export interface DependencyDeleteResponse {
  deleted: boolean
  dataset_id: string
}

/** `POST /api/system/dependency/edges` 的回执（L338/A309） */
export interface DependencyEdgeResponse {
  edge: Record<string, unknown>
}

/** `DELETE /api/system/dependency/edges` 的回执：`deleted=false` 表示这对之间本来就没有边 */
export interface DependencyEdgeDeleteResponse {
  deleted: boolean
  source_dataset: string
  target_dataset: string
}
