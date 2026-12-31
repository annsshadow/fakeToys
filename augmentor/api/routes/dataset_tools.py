# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""数据集工具 API 路由

补齐 CLI 里与「数据集本身的读 / 写 / 变换」相关的独有能力：统计、验证、
格式转换、合并、采样、分割、搜索、对比、特征检测、聚合、自动配置推荐、
RAG 格式转换。此前这些能力只能通过命令行使用。

末尾两条（`impact` / `evaluate`）连 CLI 也没有：`ImpactEvaluator` 与
`ModelEvaluator` 在 3.0 之前只在 `augmentor/__init__.py` 里导出，任何入口都够不到，
属于「库里有、路上没有」。

**分组约定**（与 CLI 的语义一致，不是随手定的）：

* **只读分析类**（stats / validate / search / compare / features / auto-config /
  impact / evaluate）把完整结果直接返回——结果本身就是调用方要的东西；
* **写盘变换类**（convert / merge / sample / split / aggregate / rag）
  必须给输出路径，响应只回传「写到哪、写了多少」。产物规模与输入同量级，
  塞进 HTTP 响应既慢又容易被客户端或网关截断。
  这 6 条**挂 `verify_api_key`**（与 `/api/data/export` 同一策略）：它们会往
  白名单内的路径写文件，属于写操作；只读分析类不挂，保持零配置可用。

所有路径都经 `deps.resolve_data_path` / `deps.resolve_data_dir` 做白名单校验，
与其它路由一致；越界返回 403，参数非法返回 400。

**异步约定**：这些路由是 `async def`，所以读文件一律 `await read_json_file(path)`
（`read_items` 的异步外壳），重活一律 `await run_in_thread(...)`。直接在函数体里
调同步版本 = 让整个服务在那几十毫秒内无法响应任何其他请求，见 A4 / A13。
"""

import json, asyncio  # L336/A345 请求级超时
from pathlib import Path
from typing import Any, Dict, List, Optional

from fastapi import APIRouter, Depends, HTTPException
from pydantic import BaseModel, Field

from ..deps import (
    read_items,
    read_json_file,
    resolve_data_dir,
    resolve_data_path,
    run_in_thread,
    run_in_thread_locked,
    to_http_error,
    verify_api_key,
)

router = APIRouter(tags=["dataset"])

# ============ 枚举白名单 ============
#
# 这些取值与 CLI 的 `choices=` 一一对应（parser.py）。在这里显式校验是为了把
# 未知值转成 4xx：SDK 层虽已各自收口（搜索面 L175 封闭清单、预设面 L189 未知
# 预设抛 `DataValidationError`，均不再静默降级），但让坏值在调用前出声、且按
# 既有约定用 400（pydantic 的 `choices` 会给 422），见
# tests/integration/test_api.py（`/api/quality/outliers` 的未知 method 也是 400）。
# L175/L189: 清单权威住 SDK 层，本路由的 400 判据共引同一份（A77）
from augmentor.search_enhanced import SEARCH_METHODS

#: 请求侧「列表长度」那一维的上限（A402）：`inputs` / `datasets` 的长度此前
#: **一处约束都没有** —— 一次请求可以点名任意多个输入文件，而每一只都要读进
#: 内存（合并/聚合的产物与输入同阶）⇒ 请求体很小、内存占用很大。
#:
#: **超出即 400 拒**（不是截断）：截断会静默改变语义 ——「我送了 200 个，你只
#: 处理了 100 个」而客户端毫不知情。数字是**出厂默认**，请求面**不接受覆盖**
#: （客户端自己抬高上限就等于绕过这一道闸）。
MAX_MERGE_INPUTS = 100
MAX_AGGREGATE_DATASETS = 100; SEARCH_TIMEOUT_SECONDS = 5.0  # L336/A345 请求级超时（秒）
from augmentor.validation import DatasetValidator, require_item_field, require_item_text  # L335/A358
VALIDATION_PRESETS = tuple(DatasetValidator.PRESET_RULES)


# ============ 请求模型 ============

class DatasetFileRequest(BaseModel):
    """只针对一个数据集文件的请求"""
    input_file: str


class StatsRequest(BaseModel):
    """统计请求"""
    input_file: str
    fields: Optional[List[str]] = None


class ValidateRequest(BaseModel):
    """数据集验证请求

    `preset` 默认 `basic`，与 CLI 的 `--preset` 默认值一致。
    （此前这里写的是 `"default"` —— 那个名字**根本不存在**于
    `DatasetValidator.PRESET_RULES`，于是默认请求也会静默回退到 basic。）
    """
    input_file: str
    preset: str = "basic"


class ConvertRequest(BaseModel):
    """格式转换请求"""
    input_file: str
    output_file: str
    # 写 Excel 给 `excel` / `xlsx`，且 `output_file` 必须以 `.xlsx` 结尾；两者不匹配
    # 是 400 而不是「落一份名字与内容不符的文件」（`converter._reject_unwritable_output`）。
    target_format: str = "jsonl"
    # alpaca/sharegpt/chatml 等容器格式落盘也是 `.json`，扩展名推不出来，
    # 只能由请求方显式声明；为 None 时沿用「按扩展名推断」。
    source_format: Optional[str] = None


class MergeRequest(BaseModel):
    """合并请求；L334/A290：四档旋钮全接，不再只转发一档"""
    inputs: List[str]; output_file: str
    deduplicate: bool = True
    dedup_threshold: float = 0.9; preserve_order: bool = True; max_items: Optional[int] = Field(default=None, ge=0)


class SampleRequest(BaseModel):
    """采样请求

    `size` 与 `ratio` 二选一；都给时以 `size` 为准（`SampleConfig` 的既有语义）。
    `stratify_key` 只在 `method="stratified"` 时生效，是分组字段名；空值由库层判据
    拦下（400），不静默退化成随机采样。
    """
    input_file: str
    output_file: str
    method: str = "random"
    size: Optional[int] = None
    ratio: Optional[float] = None
    seed: Optional[int] = None
    stratify_key: str = "instruction"


class SplitRequest(BaseModel):
    """分割请求

    三个比例之和必须为 1（±0.01 含端点）；判据只住 `validation.require_ratio_list` 一处
    （A324 / L256）。`stratify=True` 时走分层支路（委托 `DataSplitter`），`stratify_key` 是分组
    字段，空值报 400；两条支路对同一个 `ratios` 给出同一句判决，不再各有自己的容差（§3.16）。
    **L337/A289 起两支的 `shuffle` 口径统一**：`seed` 一律决定谁进哪一段（不再空转），
    `shuffle` 只管三段内部的顺序 —— True 沿用打乱后的次序，False 把每段按 `items` 的
    原始相对顺序回排；成员与条数在两档下都不变。可复现性一律交给 `seed`。改前默认支
    `shuffle=False` 会连同成员一起变成输入的前 50%/25%/25%，本轮按题 5 代拍收口。
    """
    input_file: str
    output_dir: str
    train_ratio: float = 0.8
    val_ratio: float = 0.1
    test_ratio: float = 0.1
    seed: Optional[int] = None
    stratify: bool = False
    stratify_key: str = "instruction"
    shuffle: bool = True


class SearchRequest(BaseModel):
    """搜索请求

    `fields` 为 None 时搜索全部字段；`method` 支持
    exact / contains / ngram / fuzzy / regex。
    `fuzzy_threshold` / `ngram_n` 分别是 fuzzy 与 ngram 的松紧旋钮，越界由 SDK
    的判据拦下（`ValueError` → 400）。`limit` / `offset` 同样由 SDK 那一处判据
    拦下（负数以前会经切片换成反向窗口），所以这里不加 `ge=` 约束——一处判据，
    不在路由里重复校验。`limit=0` 是合法请求：`total_matches` 照给，条目为空。
    `filters` 是检索**之后**按字段值收窄的清单，每项形如
    `{"field": ..., "operator": ..., "value": ...}`，算子取 eq / ne / contains /
    gt / lt / gte / lte / in / not_in；算子不存在或值的形状不合该算子的要求同样由
    SDK 那一处判据拦下（400），不在路由里重复校验。
    """
    input_file: str
    query: str
    fields: Optional[List[str]] = None
    method: str = "contains"
    limit: int = 100
    offset: int = 0
    fuzzy_threshold: float = 0.6
    ngram_n: int = 2
    filters: Optional[List[Dict[str, Any]]] = None


class CompareRequest(BaseModel):
    """数据集对比请求

    展示名缺省取文件名 stem。
    """
    dataset_a: str
    dataset_b: str
    name_a: Optional[str] = None
    name_b: Optional[str] = None
    key_fields: Optional[List[str]] = None


class AggregateRequest(BaseModel):
    """聚合请求；L334/A293：三只 SDK 旋钮全接，weighted 可复现

    `datasets` 是「来源名 → 数据集文件」的映射；`strategy` 支持
    union / intersection / weighted / consistent。
    """
    datasets: Dict[str, str]; output_file: str
    strategy: str = "union"; target_size: Optional[int] = None
    key_fields: Optional[List[str]] = None; value_fields: Optional[List[str]] = None
    random_state: Optional[int] = None


class RagRequest(BaseModel):
    """RAG 格式转换请求

    `format` 省略时读 `config.rag.default_format`（L214，A138② 该键在此获得正牌
    读者）；请求参数优先。
    """
    input_file: str
    output_file: str
    format: Optional[str] = None


class ImpactRequest(BaseModel):
    """增强前后影响评估请求

    `text_field` 是「算多样性/重复率时看哪个字段」，默认 `instruction`，与 SDK 的
    `ImpactEvaluator` 默认值一致。`min_scale_gain` 抬高 `beneficial` 的门槛
    （规模增益低于它就判 False），默认 0.0 即 SDK 口径「规模不许缩水」。
    """
    before_file: str
    after_file: str
    text_field: str = "instruction"
    min_scale_gain: float = 0.0


class EvaluateRequest(BaseModel):
    """生成文本指标评估请求

    两侧字段名省略时读 `config.evaluation.generated_field` / `.reference_field`
    （出厂均 `output`，与旧硬编码默认同值 ⇒ 零漂移；L220 接线，权威序
    请求参数 > 配置键 > 内置默认）。用同一份文件的两个字段做对照时，把
    `generated_file` 与 `reference_file` 传成同一路径即可。
    `metrics` 留空 ⇒ 取 `config.evaluation.metrics`（出厂值与 SDK 内置默认同值 ⇒ 零漂移；L219 接线）。
    """
    generated_file: str
    reference_file: str
    generated_field: Optional[str] = None
    reference_field: Optional[str] = None
    metrics: Optional[List[str]] = None
    include_details: bool = True


# ============ 响应模型 ============

class StatisticsResponse(BaseModel):
    """数据集统计（与 `DatasetStatistics.to_dict()` 的键一一对应）

    `summary` 是**渲染好的多行文本**而非结构化数据，`field_statistics` 才是
    逐字段的结构化结果——两者是「给人看」与「给程序用」的两份表达。
    """
    dataset_name: str
    total_items: int
    summary: str
    field_statistics: Dict[str, Any]
    content_statistics: Dict[str, Any]
    quality_metrics: Dict[str, float]


class ValidationResponse(BaseModel):
    """数据集验证结果（与 `ValidationResult.to_dict()` 的键一一对应）"""
    is_valid: bool
    total_items: int
    valid_items: int
    error_count: int
    warning_count: int
    issues: List[Dict[str, Any]]


class ConvertResponse(BaseModel):
    """格式转换结果（与 `converter.convert_file()` 的返回键一一对应）"""
    input_file: str
    output_file: str
    source_format: str
    target_format: str
    input_count: int
    output_count: int


class MergeResponse(BaseModel):
    """合并结果（L334/A290：与 merge_files() 六键一一对应）"""
    input_files: int
    output_file: str; total_input: int
    total_output: int
    removed_duplicates: int
    truncated_by_max_items: int


class SampleResponse(BaseModel):
    """采样结果（与 `DatasetOperations.sample_file()` 的返回键一一对应）"""
    input_file: str
    output_file: str
    input_count: int
    output_count: int; stratify_group_count: int = 0  # L336/A296


class SplitPart(BaseModel):
    """分割产物的一支"""
    file: str
    count: int


class SplitResponse(BaseModel):
    """分割结果（与 `DatasetOperations.split_file()` 的返回键一一对应）"""
    input_file: str
    output_dir: str
    splits: Dict[str, SplitPart]


class SearchResponse(BaseModel):
    """搜索结果（与 `SearchResult.to_dict()` 的键一一对应）

    `fuzzy_threshold` / `ngram_n` 只在**本次方法真的消费它**时非空：`method` 不是
    `fuzzy` / `ngram` 时为 `null`。`applied_filters` / `matches_before_filters`
    同理，只在**本次真的过滤了**时非空，用来把「被过滤到 0 条」与「检索本来就没命中」
    分开（前者 `matches_before_filters > 0` 而 `total_matches == 0`）。
    四键都必须声明在这里——FastAPI 会按模型字段过滤返回值，模型少写一键，
    该键就从响应里**静默消失**且不报错。`query` 回显自 L335/A385 起是安全化后的查询词。
    """
    query: str
    method: str
    total_matches: int
    query_time_ms: float
    items: List[Dict[str, Any]]
    highlights: List[Dict[str, Any]]
    fuzzy_threshold: Optional[float] = None
    ngram_n: Optional[int] = None
    applied_filters: Optional[List[Dict[str, Any]]] = None
    matches_before_filters: Optional[int] = None


class CompareResponse(BaseModel):
    """数据集对比结果：两种互补的结论

    `quality_comparison` 来自 `comparison.DatasetComparator`（质量 / 通过率 /
    长度 / 词汇量与获胜方），`overlap_comparison` 来自
    `compare_enhanced.compare_datasets_enhanced`（重叠度 / 字段级差异 /
    改进建议）。任一单独返回都会丢一半结论，因此两者都在。
    """
    quality_comparison: Dict[str, Any]
    overlap_comparison: Dict[str, Any]


class FieldFeature(BaseModel):
    """单个字段的特征（与 `FeatureInfo.to_dict()` 的键一一对应）"""
    name: str
    feature_type: str
    coverage: float
    unique_ratio: float
    description: str


class FeaturesResponse(BaseModel):
    """特征检测结果（与 `FeatureDetector.detect()` 的返回键一一对应）"""
    total_items: int
    field_features: List[FieldFeature]
    sparse_fields: List[str]
    intent_distribution: Dict[str, int]


class AggregateResponse(BaseModel):
    """聚合结果（L334/A293：冲突只回条数与截断读数，明细截断到 20 条）"""
    output_file: str; aggregated_count: int
    source_counts: Dict[str, int]; removed_duplicates: int
    conflicts: List[Dict[str, Any]]
    conflict_count: int
    conflicts_truncated: int


class AutoConfigResponse(BaseModel):
    """自动配置推荐（与 `AutoConfigRecommendation.to_dict()` 的键一一对应）"""
    quality_threshold: float
    dedup_threshold: float
    recommended_sample_size: int
    reasoning: List[str]
    source_stats: Dict[str, Any]


class RagResponse(BaseModel):
    """RAG 格式转换结果：产物路径与条数"""
    output_file: str
    format: str
    input_count: int
    record_count: int


class ImpactResponse(BaseModel):
    """增强前后对比（与 `AugmentationImpact.to_dict()` 的键一一对应）

    `beneficial` 是这条路由替调用方做的判定：`AugmentationImpact` 本身只给数字，
    「这次增强到底划不划算」取决于 `ImpactEvaluator.is_beneficial` 的口径。
    """
    before: Dict[str, Any]
    after: Dict[str, Any]
    gains: Dict[str, float]
    beneficial: bool


class EvaluateResponse(BaseModel):
    """批量指标结果（与 `EvaluationResult.to_dict()` 的键一一对应）

    两侧条数在门口就校验过相等，所以只回 `sample_count` 一个数。
    `details` 在 `include_details=false` 时是空数组，`sample_count` 仍是真实条数。
    """
    metrics: Dict[str, float]
    sample_count: int
    details: List[Dict[str, Any]]


def _dump(items: Any, path: Path) -> None:
    """写入 JSON 数据集文件（L166 收原子写——本 helper 是写盘变换类的落盘口，
    产物落白名单数据根、list_data_files 按扫描目录在写窗口内就能列到，
    读者拿半份）"""
    atomic_write_json(path, items)


# ============ 只读分析 ============

@router.post("/api/dataset/stats", response_model=StatisticsResponse, summary="数据集统计")
async def dataset_stats(request: StatsRequest):
    """逐字段统计（填充率 / 长度 / 唯一值）与整体质量指标"""
    try:
        from augmentor.statistics import calculate_statistics

        path = resolve_data_path(request.input_file)
        items = await read_json_file(path)
        stats = await run_in_thread(
            calculate_statistics, items, Path(path).stem, request.fields
        )
        return stats.to_dict()
    except HTTPException:
        raise
    except Exception as e:
        raise to_http_error(e) from e


@router.post("/api/dataset/validate", response_model=ValidationResponse, summary="数据集验证")
async def dataset_validate(request: ValidateRequest):
    """按预设规则验证数据集，返回全部问题清单"""
    if request.preset not in VALIDATION_PRESETS:
        raise HTTPException(
            status_code=400,
            detail=(
                f"未知的验证预设: {request.preset}"
                f"（可选 {' / '.join(VALIDATION_PRESETS)}）"
            ),
        )
    try:
        from augmentor.validation import DatasetValidator

        path = resolve_data_path(request.input_file)
        result = await run_in_thread(
            lambda: DatasetValidator(preset=request.preset).validate_file(str(path))
        )
        return result.to_dict()
    except HTTPException:
        raise
    except Exception as e:
        raise to_http_error(e) from e


@router.post("/api/dataset/search", response_model=SearchResponse, summary="数据集搜索")
async def dataset_search(request: SearchRequest):
    """按 exact / contains / ngram / fuzzy / regex 搜索数据集条目"""
    if request.method not in SEARCH_METHODS:
        raise HTTPException(
            status_code=400,
            detail=(
                f"未知的搜索方法: {request.method}"
                f"（可选 {' / '.join(SEARCH_METHODS)}）"
            ),
        )
    try:
        from augmentor.search_enhanced import search_dataset

        path = resolve_data_path(request.input_file)
        items = await read_json_file(path)
        result = await asyncio.wait_for(run_in_thread(  # L336/A345
            search_dataset,
            items,
            request.query,
            request.fields,
            request.method,
            request.limit,
            request.offset,
            fuzzy_threshold=request.fuzzy_threshold,
            ngram_n=request.ngram_n,
            filters=request.filters,
        ), timeout=SEARCH_TIMEOUT_SECONDS)
        return result.to_dict()
    except HTTPException: raise
    except asyncio.TimeoutError as e:
        raise HTTPException(status_code=504, detail="搜索超时，请收窄模式或缩小数据集") from e  # L336/A345
    except Exception as e: raise to_http_error(e) from e


@router.post("/api/dataset/compare", response_model=CompareResponse, summary="数据集对比")
async def dataset_compare(request: CompareRequest):
    """同时给出质量向与重叠度两种互补的对比结论"""
    try:
        from augmentor.comparison import DatasetComparator
        from augmentor.compare_enhanced import compare_datasets_enhanced

        path_a = resolve_data_path(request.dataset_a)
        path_b = resolve_data_path(request.dataset_b)
        items_a = await read_json_file(path_a)
        items_b = await read_json_file(path_b)

        name_a = request.name_a or Path(path_a).stem
        name_b = request.name_b or Path(path_b).stem

        def run():
            quality = DatasetComparator().compare(items_a, items_b, name_a, name_b)
            overlap = compare_datasets_enhanced(
                items_a, items_b, name_a, name_b, request.key_fields
            )
            return {
                "quality_comparison": quality.to_dict(),
                "overlap_comparison": overlap.to_dict(),
            }

        return await run_in_thread(run)
    except HTTPException:
        raise
    except Exception as e:
        raise to_http_error(e) from e


@router.post("/api/dataset/features", response_model=FeaturesResponse, summary="字段特征检测")
async def dataset_features(request: DatasetFileRequest):
    """检测字段覆盖度、稀疏字段与意图分布"""
    try:
        from augmentor.feature_detect import FeatureDetector

        path = resolve_data_path(request.input_file)
        items = await read_json_file(path)
        return await run_in_thread(lambda: FeatureDetector().detect(items))
    except HTTPException:
        raise
    except Exception as e:
        raise to_http_error(e) from e


@router.post(
    "/api/dataset/auto-config",
    response_model=AutoConfigResponse,
    summary="自动配置推荐",
)
async def dataset_auto_config(request: DatasetFileRequest):
    """基于数据集画像推荐质量阈值、去重阈值与采样量"""
    try:
        from augmentor.auto_config import AutoConfig
        from augmentor.profiling import DataProfiler

        path = resolve_data_path(request.input_file)
        items = await read_json_file(path)

        def run():
            profile = DataProfiler().profile(items)
            recommendation = AutoConfig().recommend(profile, len(items))
            return recommendation.to_dict()

        return await run_in_thread(run)
    except HTTPException:
        raise
    except Exception as e:
        raise to_http_error(e) from e


def _require_any_field(items: List[dict], field_name: str, label: str) -> None:
    """字段名整体拼错时立刻报错，而不是让统计悄悄退化成「全空」

    `ImpactEvaluator.measure()` 用 `item.get(field, "")` 取文本：字段名写错时每条都
    取到空串，于是「唯一指令数 = 1、重复率 = 100%」——一份**根本没被读过**的数据集会
    被报告成「多样性极差」。静默降级比报错危险，所以在门口拦下。
    """
    # 判据只有一份（L238 / A321）：本函数是 `validation.require_item_field` 的一层 HTTP 外衣，
    # 与健康门禁、批量翻译共引它——抄两份正是 A321 那次假判决的形状。空串这一档的措辞因此
    # 从「没有任何一条含字段 ''」改成「不能是空字符串」：同一个 400，但后者说的是真凶。
    from augmentor.exceptions import DataValidationError
    try:
        require_item_field("text_field", items, field_name, label)
    except DataValidationError as e:
        raise HTTPException(status_code=400, detail=str(e)) from e


def _as_column(items: List[dict], field_name: str, label: str) -> List[str]:
    """按字段取出一列文本；缺字段的那一条带下标报 400

    与 `_require_any_field` 管「整体拼错」不同，这里管**逐条**：评估会把两侧按索引
    配对，静默补空串等于凭空造一条 0 分样本，指标被稀释却看不出来源。
    """
    values: List[str] = []; require_item_text(items, field_name, label=label)  # L335/A358 在场非字符串即拒
    for index, item in enumerate(items):
        if field_name not in item:
            raise HTTPException(
                status_code=400,
                detail=(
                    f"{label} 第 {index} 条没有字段 '{field_name}'"
                    f"（该条实际字段: {', '.join(sorted(item)) or '（无）'}）"
                ),
            )
        values.append(item[field_name])  # L335/A358：判据已保证是 str
    return values


@router.post(
    "/api/dataset/impact",
    response_model=ImpactResponse,
    summary="增强前后影响评估",
)
async def dataset_impact(request: ImpactRequest):
    """量化「增强前 → 增强后」的规模 / 多样性 / 去重 / 长度分布四项增益

    只读分析类，结果本身就是产物，所以整体直接返回。两条口径说明：

    * `before_file` 为空 → **400**：四项增益的分母都是基线，空基线会算出「增益 0.0」，
      那会被读成「这次增强毫无效果」，而实际是「没有可比的东西」；
    * `after_file` 允许为空：那是一次把数据清光的增强，规模增益 -1.0、`beneficial`
      判 False，这是有意义的结论而不是错误。
    """
    try:
        from augmentor.impact import ImpactEvaluator

        before = await read_json_file(resolve_data_path(request.before_file))
        after = await read_json_file(resolve_data_path(request.after_file))
        if not before:
            raise HTTPException(
                status_code=400, detail="基线数据集为空，四项增益没有定义（分母为 0）"
            )
        _require_any_field(before, request.text_field, "基线数据集")
        _require_any_field(after, request.text_field, "增强后数据集")

        def run():
            evaluator = ImpactEvaluator(text_field=request.text_field)
            impact = evaluator.evaluate(before, after)
            return {
                "before": impact.before,
                "after": impact.after,
                "gains": impact.gains,
                "beneficial": evaluator.is_beneficial(
                    impact, min_scale_gain=request.min_scale_gain
                ),
            }

        return await run_in_thread(run)
    except HTTPException:
        raise
    except Exception as e:
        raise to_http_error(e) from e


@router.post(
    "/api/dataset/evaluate",
    response_model=EvaluateResponse,
    summary="生成文本指标评估",
)
async def dataset_evaluate(request: EvaluateRequest):
    """把生成侧与参考侧按索引逐条配对，算 BLEU / ROUGE-L / 相似度均值

    指标白名单由 `augmentor.evaluation.METRIC_FUNCTIONS` **反推**，不在这里再抄一份
    枚举——F-04 那族缺陷的教训是：手抄的枚举会成为第二事实来源并与实现漂移。

    指标清单的权威序是 **请求参数 > `config.evaluation.metrics` > SDK 内置默认**
    （L219，A138 ② 档）。出厂配置值与 SDK 回落值同为 `bleu / rouge_l / similarity`，
    所以按出厂配置部署的读数一字未变；改配置才看得见这只键生效。

    空清单在这里**出声**而不是往下传：SDK 的 `ModelEvaluator.__init__` 写的是
    `self.metrics = metrics or [内置三只]`，空列表是假值，传下去会被**静默补成三只**——
    配置说「一个指标都不算」而响应里三个指标齐全，是这张表里最容易被读错的一格。

    两侧字段名的权威序同为 **请求参数 > `config.evaluation.generated_field` /
    `.reference_field` > 内置默认**（L220，A274）。这两个请求字段在接线前把默认写死成
    `"output"`，与出厂配置同值，于是配置那两键**没有任何可达的消费点**——改成 `Optional`
    之后省略才落到配置档。空串与省略不可区分（pydantic 层就是 falsy），同样落回配置；
    配置侧的空串由 `require_string` 在加载期拒，取不存在的字段名由 `_as_column` 逐条
    带下标报 400，都不静默补空。
    """
    try:
        from augmentor.evaluation import METRIC_FUNCTIONS, ModelEvaluator

        from ..deps import get_pipeline

        evaluation_config = get_pipeline().config.evaluation
        metrics = request.metrics or evaluation_config.metrics
        if not metrics:
            raise HTTPException(
                status_code=400,
                detail=(
                    "评估指标清单为空（请求 `metrics` 与 `config.evaluation.metrics` 都没值）；"
                    "空清单交给 SDK 会被 `or` 回落成内置三只，等于配置说「不算」而响应算了三项"
                ),
            )

        unknown = [m for m in metrics if m not in METRIC_FUNCTIONS]
        if unknown:
            raise HTTPException(
                status_code=400,
                detail=(
                    f"未知的评估指标: {', '.join(unknown)}"
                    f"（可选 {' / '.join(sorted(METRIC_FUNCTIONS))}）"
                ),
            )

        generated_path = resolve_data_path(request.generated_file)
        reference_path = resolve_data_path(request.reference_file)
        generated_items = await read_json_file(generated_path)
        # 用同一份文件的两个字段做对照是常见用法（`output` vs `reference_output`），
        # 这时不必再读一遍盘。
        reference_items = (
            generated_items
            if reference_path == generated_path
            else await read_json_file(reference_path)
        )

        if not generated_items or not reference_items:
            raise HTTPException(
                status_code=400,
                detail=(
                    f"参与评估的数据集为空（生成侧 {len(generated_items)} 条、"
                    f"参考侧 {len(reference_items)} 条）；空集合上「各项指标 0.0」"
                    "会被误读成模型差，实际是没数据"
                ),
            )

        # L220（A274）：字段名两侧都走权威序 请求 > 配置 > 内置默认。
        # 请求侧默认改成 None 之前，`or` 永远落不到配置那一档（旧默认是硬值 `"output"`，
        # 与出厂配置同值），那只配置键因此没有任何可达的消费点。
        generated_field = request.generated_field or evaluation_config.generated_field
        reference_field = request.reference_field or evaluation_config.reference_field
        generated = _as_column(generated_items, generated_field, "生成侧")
        references = _as_column(reference_items, reference_field, "参考侧")
        if len(generated) != len(references):
            raise HTTPException(
                status_code=400,
                detail=(
                    f"生成侧 {len(generated)} 条、参考侧 {len(references)} 条，"
                    "无法按索引逐条配对"
                ),
            )

        def run():
            result = ModelEvaluator(metrics=metrics).evaluate_batch(
                generated, references
            )
            payload = result.to_dict()
            if not request.include_details:
                payload["details"] = []
            return payload

        return await run_in_thread(run)
    except HTTPException:
        raise
    except Exception as e:
        raise to_http_error(e) from e


# ============ 写盘变换 ============

@router.post("/api/dataset/convert", response_model=ConvertResponse,
             summary="格式转换", dependencies=[Depends(verify_api_key)])
async def dataset_convert(request: ConvertRequest):
    """把数据集转换为另一种格式并落盘"""
    try:
        from augmentor.converter import convert_file

        input_path = resolve_data_path(request.input_file)
        output_path = resolve_data_path(request.output_file, for_write=True)
        if output_path == input_path:
            # t427：输入与输出是同一个文件时，「读 → 转换 → 整份写回」必须整段持锁，
            # 否则并发的 update / delete 会被旧快照覆盖（与 t419 的 translate 同因）。
            return await run_in_thread_locked(
                input_path, convert_file, str(input_path), str(output_path),
                request.target_format, source_format=request.source_format,
            )
        return await run_in_thread(
            convert_file, str(input_path), str(output_path), request.target_format,
            source_format=request.source_format
        )
    except HTTPException:
        raise
    except Exception as e:
        raise to_http_error(e) from e


@router.post("/api/dataset/merge", response_model=MergeResponse, summary="合并数据集",
             dependencies=[Depends(verify_api_key)])
async def dataset_merge(request: MergeRequest):
    """把多个数据集合并为一份，可选去重"""
    try:
        from augmentor.dataset_ops import DatasetOperations, MergeConfig

        if not request.inputs:
            raise HTTPException(status_code=400, detail="inputs 不能为空")
        if len(request.inputs) > MAX_MERGE_INPUTS:
            raise HTTPException(
                status_code=400,
                detail=f"inputs 最多 {MAX_MERGE_INPUTS} 个，当前 {len(request.inputs)} 个",
            )

        input_paths = [str(resolve_data_path(name)) for name in request.inputs]
        output_path = resolve_data_path(request.output_file, for_write=True)

        def run():
            ops = DatasetOperations()
            return ops.merge_files(
                input_paths,
                str(output_path),
                MergeConfig(deduplicate=request.deduplicate, dedup_threshold=request.dedup_threshold, preserve_order=request.preserve_order, max_items=request.max_items),  # L334/A290
            )

        if output_path in {Path(p) for p in input_paths}:
            # t427：输出就是某个输入 ⇒ 读与写落在同一文件，整段持锁（理由见 convert）。
            return await run_in_thread_locked(output_path, run)
        return await run_in_thread(run)
    except HTTPException:
        raise
    except Exception as e:
        raise to_http_error(e) from e


@router.post("/api/dataset/sample", response_model=SampleResponse, summary="数据集采样",
             dependencies=[Depends(verify_api_key)])
async def dataset_sample(request: SampleRequest):
    """按数量或比例采样并落盘

    `method="stratified"` 时按 `stratify_key` 分组配额抽样；响应只回「写到哪、写了多少」
    （写盘变换类端点的成文约定，见 `docs/projects/augmentor/03-API文档.md` 的 dataset 分组说明）。
    """
    try:
        from augmentor.dataset_ops import DatasetOperations, SampleConfig

        input_path = resolve_data_path(request.input_file)
        output_path = resolve_data_path(request.output_file, for_write=True)

        def run():
            ops = DatasetOperations()
            return ops.sample_file(
                str(input_path),
                str(output_path),
                SampleConfig(
                    method=request.method,
                    size=request.size,
                    ratio=request.ratio,
                    seed=request.seed,
                    stratify_key=request.stratify_key,
                ),
            )

        if output_path == input_path:
            # t427：就地采样 ⇒ 读与写落在同一文件，整段持锁（理由见 convert）。
            return await run_in_thread_locked(input_path, run)
        return await run_in_thread(run)
    except HTTPException:
        raise
    except Exception as e:
        raise to_http_error(e) from e


@router.post("/api/dataset/split", response_model=SplitResponse, summary="分割数据集",
             dependencies=[Depends(verify_api_key)])
async def dataset_split(request: SplitRequest):
    """按比例把数据集切成 train / val / test 三份

    `stratify=True` 走分层支路（`SplitConfig` 的这两个字段自 3.0 就在，L41 才接上算法）。
    响应**不回传** `stratify_distribution`：真实语料（6,902 条）按 `instruction` 分层时它是
    6,531 个键、紧凑 JSON 404,362 字节，是四计数响应的 5,119 倍，也违反本组「写盘变换类只回
    写到哪、写了多少」的约定。要看分布请落盘后自行统计，或读 `DataSplitter` 的 SDK 返回值。
    """
    try:
        from augmentor.dataset_ops import DatasetOperations, SplitConfig

        input_path = resolve_data_path(request.input_file)
        output_dir = resolve_data_dir(request.output_dir)

        def run():
            ops = DatasetOperations()
            return ops.split_file(
                str(input_path),
                str(output_dir),
                SplitConfig(
                    ratios=(request.train_ratio, request.val_ratio, request.test_ratio),
                    seed=request.seed,
                    shuffle=request.shuffle,
                    stratify=request.stratify,
                    stratify_key=request.stratify_key,
                ),
            )

        split_outputs = {output_dir / f"{prefix}.json" for prefix in ("train", "val", "test")}
        if input_path in split_outputs:
            # t427：输入就是某个分片产物 ⇒ 读与写落在同一文件，整段持锁（理由见 convert）。
            return await run_in_thread_locked(input_path, run)
        return await run_in_thread(run)
    except HTTPException:
        raise
    except Exception as e:
        raise to_http_error(e) from e


@router.post("/api/dataset/aggregate", response_model=AggregateResponse,
             summary="多源聚合", dependencies=[Depends(verify_api_key)])
async def dataset_aggregate(request: AggregateRequest):
    """按 union / intersection / weighted / consistent 策略聚合多个数据源"""
    try:
        from augmentor.aggregator import DataAggregator

        if not request.datasets:
            raise HTTPException(status_code=400, detail="datasets 不能为空")
        if len(request.datasets) > MAX_AGGREGATE_DATASETS:
            raise HTTPException(
                status_code=400,
                detail=f"datasets 最多 {MAX_AGGREGATE_DATASETS} 个，"
                       f"当前 {len(request.datasets)} 个",
            )

        # 逐个 await 而不是循环里同步 read：保持原有的「按 datasets 顺序解析、
        # 第一个坏文件先报错」语义，同时不再占着事件循环。
        source_paths = {
            name: resolve_data_path(source) for name, source in request.datasets.items()
        }
        output_path = resolve_data_path(request.output_file, for_write=True)

        def run(datasets: Dict[str, list]):
            agg = DataAggregator(key_fields=request.key_fields, value_fields=request.value_fields, random_state=request.random_state)  # L334/A293
            result = agg.aggregate(datasets, request.strategy, target_size=request.target_size)
            _dump(result.aggregated, output_path)
            receipt = result.to_dict(); shown = receipt["conflicts"][:20]  # L334/A293：一份权威、明细截断
            return {
                "output_file": str(output_path),
                "aggregated_count": receipt["total_count"],
                "source_counts": receipt["source_counts"],
                "removed_duplicates": receipt["removed_duplicates"],
                "conflicts": shown, "conflict_count": receipt["conflict_count"], "conflicts_truncated": len(receipt["conflicts"]) - len(shown),
            }

        if output_path in source_paths.values():
            # t427：输出就是某个输入 ⇒ 读也必须进同一把锁，否则旧快照覆盖并发改动。
            return await run_in_thread_locked(
                output_path,
                lambda: run(
                    {name: read_items(p) for name, p in source_paths.items()}
                ),
            )

        datasets: Dict[str, list] = {}
        for name, path in source_paths.items():
            datasets[name] = await read_json_file(path)
        return await run_in_thread(run, datasets)
    except HTTPException:
        raise
    except Exception as e:
        raise to_http_error(e) from e


@router.post("/api/dataset/rag", response_model=RagResponse, summary="转换为 RAG 格式",
             dependencies=[Depends(verify_api_key)])
async def dataset_rag(request: RagRequest):
    """把数据集转换为 RAG 检索记录（langchain / llama_index 等）并落盘"""
    try:
        from augmentor.rag import DEFAULT_RAG_FORMAT, RAGFormatter

        input_path = resolve_data_path(request.input_file)
        output_path = resolve_data_path(request.output_file, for_write=True)

        def run(items):
            from ..deps import get_pipeline

            rag_config = get_pipeline().config.rag
            # L214（A138② default_format 接线）：请求参数 > config.rag.default_format >
            # 出厂默认（`augmentor.rag.DEFAULT_RAG_FORMAT`）。L318 把第三档兜底从硬写的
            # `"langchain"` 换成与出厂默认同源的那一只常量（原先那一档写的是**另一个
            # 格式名** ⇒ 真兜到它时产物是 langchain 形状，而配置与文档都说 llamaindex）。
            # `enabled` 不在这道判：端点是调用方点名要的独立能力，拿配置里的 false 拒绝
            # 一次显式调用属于改契约而不是消费配置（实测：13 支既有测试当场红）。
            fmt = request.format or rag_config.default_format or DEFAULT_RAG_FORMAT
            records = RAGFormatter(
                chunk_size=rag_config.chunk_size,
                chunk_overlap=rag_config.chunk_overlap,
            ).format(items, fmt)
            _dump(records, output_path)
            return {
                "output_file": str(output_path),
                "format": fmt,
                "input_count": len(items),
                "record_count": len(records),
            }

        if output_path == input_path:
            # t427：就地转换 ⇒ 读与写落在同一文件，整段持锁（理由见 convert）。
            return await run_in_thread_locked(
                input_path, lambda: run(read_items(input_path)))
        items = await read_json_file(input_path)
        return await run_in_thread(run, items)
    except HTTPException:
        raise
    except Exception as e:
        raise to_http_error(e) from e
from augmentor.atomic_write import atomic_write_json

