# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""数据导出 API 路由"""

from pathlib import Path
from typing import Any, Dict, List, Optional

from fastapi import APIRouter, Depends, HTTPException
from pydantic import BaseModel
from augmentor.export_enhanced import ExportFormat

from ..deps import (
    raise_internal_error,
    raise_boundary_error,

    get_pipeline,
    load_items,
    resolve_data_path,
    resolve_data_dir,
    run_in_thread,
    verify_api_key,
)

router = APIRouter(tags=["export"])

#: 批量导出的请求侧 `datasets` 数量上限（t393，对齐 A402 的
#: `MAX_MERGE_INPUTS` / `MAX_AGGREGATE_DATASETS`）：请求体只是路径字符串映射、
#: 很小，但每个条目都要 `load_items` 把整份文件读进内存——同一「小请求体大
#: 内存」形态。超出即 400 拒（不是截断，截断会静默改变语义），且校验前置于
#: `load_items` 循环 ⇒ 被拒的请求一格文件都没读。数字为出厂默认，请求面不
#: 接受覆盖（客户端自己抬高上限就等于绕过这一道闸）。
MAX_BATCH_EXPORT_DATASETS = 100

#: 导出请求点名的 `formats` 数量上限 = **受支持格式总数**（t409，同一「列表长度」
#: 家族）。`formats` 是「每个元素都要把整份数据转换一遍」的清单：同一个格式重复
#: N 次就真的转换 N 次。比受支持格式总数还长的清单只可能是重复项或拼错的格式名，
#: 没有额外语义；超出即 400（不截断），与 A402 的 datasets / inputs 同一判据。
#: 上界直接取枚举成员数，不手抄数字（A77 一份权威）。
MAX_EXPORT_FORMATS = len(ExportFormat)


def _require_formats_within_cap(formats: Optional[List[str]]) -> None:
    """请求点名的 formats 不得超过受支持格式总数（出厂上限，请求面不接受覆盖）"""
    if formats is not None and len(formats) > MAX_EXPORT_FORMATS:
        raise HTTPException(
            status_code=400,
            detail=f"formats 最多 {MAX_EXPORT_FORMATS} 个，当前 {len(formats)} 个",
        )


def _validate_export_formats(formats: Optional[List[str]]) -> None:
    """请求点名的 formats 必须是导出器认得的格式名（t362 / F3）。

    不校验时非法名字会一路走到 `ExportFormat(...)` 抛 ValueError，再被
    `raise_boundary_error` 一刀切成 500；同一个错误在预览面已经是 400
    （A280 / L314）。这里在入口给出可行动的 400，错误面与预览面同口径。
    """
    if formats is None:
        return
    supported = [fmt.value for fmt in ExportFormat]
    invalid = [fmt for fmt in formats if fmt not in supported]
    if invalid:
        raise HTTPException(
            status_code=400,
            detail=f"不支持的导出格式: {', '.join(invalid)}。支持: {supported}",
        )


class ExportResponse(BaseModel):
    """单数据集导出结果：格式名到输出文件路径的映射"""
    success: bool
    files: Dict[str, str]


class BatchExportResponse(BaseModel):
    """批量导出结果：数据集名 → (格式名 → 输出文件路径)"""
    success: bool
    results: Dict[str, Dict[str, str]]


class PreviewResponse(BaseModel):
    """格式预览结果（与 `ExportPreview.to_dict()` 的键一一对应）"""
    format: str
    original_data: List[Dict[str, Any]]
    converted_data: List[Dict[str, Any]]
    format_info: Dict[str, Any]
    warnings: List[str]


class ExportFormatsResponse(BaseModel):
    """支持的导出格式"""
    formats: List[str]


class ExportRequest(BaseModel):
    """导出请求"""
    input_file: str
    output_dir: str
    formats: Optional[List[str]] = None


class BatchExportRequest(BaseModel):
    """批量导出请求"""
    datasets: Dict[str, str]
    output_dir: str
    formats: Optional[List[str]] = None


class PreviewRequest(BaseModel):
    """格式预览请求

    `format` 省略时读 `config.export.default_format`（L214）——请求参数优先、
    配置兜底，与其余消费点同一权威序。
    """
    input_file: str
    format: Optional[str] = None
    size: int = 5


@router.post(
    "/api/data/export",
    response_model=ExportResponse,
    summary="导出数据",
)
async def export_data(request: ExportRequest, _auth: None = Depends(verify_api_key)):
    """导出数据"""
    try:
        _require_formats_within_cap(request.formats)
        _validate_export_formats(request.formats)
        # 读写路径都必须落在 web.data_roots 白名单内
        input_path = resolve_data_path(request.input_file)
        output_dir = resolve_data_dir(request.output_dir)

        p = get_pipeline()
        # formats 两级（A138② / L214）：请求点名 > config.export.formats > 导出器
        # 的「全部格式」旧行为。显式空列表是「一个格式都不导」（A343 族，与
        # pipeline 的 is not None 判据一致）；只有不表态才回退配置。
        formats = (
            request.formats
            if request.formats is not None
            else (p.config.export.formats or None)
        )
        results = await run_in_thread(
            p.export_dataset, str(input_path), str(output_dir), formats
        )
        return {"success": True, "files": results}
    except HTTPException:
        raise
    except Exception as e:
        # A280 / L314：域判决（导出落点名越界 / 冒号盘符）⇒ 400 + 那句判决；
        # 其余照旧 500 + 固定文案。
        raise_boundary_error(e)


@router.post(
    "/api/export/batch",
    response_model=BatchExportResponse,
    summary="批量导出多个数据集",
)
async def batch_export(request: BatchExportRequest, _auth: None = Depends(verify_api_key)):
    """批量导出多个数据集"""
    try:
        _require_formats_within_cap(request.formats)
        _validate_export_formats(request.formats)
        # t393：请求侧 datasets 数量上限，对齐 A402 的 merge/aggregate。校验前置于
        # load_items 循环 ⇒ 超限时一格文件都没读（请求体只是路径字符串，读全在下方）。
        if len(request.datasets) > MAX_BATCH_EXPORT_DATASETS:
            raise HTTPException(
                status_code=400,
                detail=f"datasets 最多 {MAX_BATCH_EXPORT_DATASETS} 个，"
                       f"当前 {len(request.datasets)} 个",
            )

        output_dir = resolve_data_dir(request.output_dir)

        def run():
            from augmentor.export import Exporter

            datasets = {}
            for name, path in request.datasets.items():
                datasets[name] = load_items(path)

            p = get_pipeline()
            # formats 与 default_format 都是「请求参数 > config.export」两级（A138② / L214）；
            # 都没有时才落 Exporter 的内置默认。显式空列表不回落（A343 族）。
            formats = (
                request.formats
                if request.formats is not None
                else (p.config.export.formats or None)
            )
            exporter = Exporter(default_format=p.config.export.default_format)
            return exporter.export_batch(
                datasets, str(output_dir), formats
            )

        results = await run_in_thread(run)
        return {"success": True, "results": results}
    except HTTPException:
        raise
    except Exception as e:
        # A280 / L311 的逐文件收窄（导出这一族）：写边抛的 `DataValidationError`
        # 是**请求方的错**（名字被当成路径片段用），落 400 而不是一刀切的 500。
        raise_boundary_error(e)


@router.post(
    "/api/export/preview",
    response_model=PreviewResponse,
    summary="预览导出格式转换结果",
)
async def preview_export(request: PreviewRequest):
    """预览导出格式转换结果"""
    try:
        items = await run_in_thread(load_items, request.input_file)
        # format 省略 ⇒ config.export.default_format（① 档读者在预览面的延伸）⇒
        # Exporter 内置默认；PreviewGenerator 只实现了六族原生格式，配置里若写了
        # 别的合法格式名（csv/openai…），这一脚会得到它自己的 400 而不是静默换格式。
        fmt = request.format or get_pipeline().config.export.default_format

        def run():
            from augmentor.preview import PreviewGenerator

            return PreviewGenerator(
                preview_size=request.size
            ).preview(items, fmt).to_dict()

        return await run_in_thread(run)
    except HTTPException:
        raise
    except Exception as e:
        # A280 / L314：不支持的格式 / 非法预览条数（`preview.py` 的域判决）⇒ 400；
        # 其余照旧 500 + 固定文案。
        raise_boundary_error(e)


@router.get(
    "/api/export/formats",
    response_model=ExportFormatsResponse,
    summary="列出支持的导出格式",
)
async def list_export_formats():
    """列出支持的导出格式

    这是**能力清单**（导出器认得的格式全集），不是策略面：`config.export.formats`
    管的是「调用方没点名时要导哪几族」（见上面两个导出端点），拿它裁剪能力清单
    会把 csv/openai 这些合法格式从客户端视野里抹掉（L214 探针实测：默认配置只列
    五族，而能力全集有 13 族）。
    """
    try:
        from augmentor.export import Exporter

        return {"formats": Exporter().get_supported_formats()}
    except Exception as e:
        raise_internal_error(e)
