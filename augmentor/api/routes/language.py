# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""多语言 API 路由（L217）

这两条端点是 `augmentor/multilingual.py` 那一族能力第一次接到产品入口：在那之前
`MultilingualSupport` 在产品侧一个实例都没建过，`config.multilingual.*` 四只键
（`enabled` / `default_target_lang` / `supported_langs` / `translate_batch_size`）
全部只写不读。

**鉴权分档是判断，不是照抄**：`language-profile` 属**只读分析类**——纯正则语言检测，
不打模型、不落盘，与 `/api/dataset/stats` 同档，因此不挂 `verify_api_key`。
`translate` 反过来：它逐条调用 `model_backend.generate`，是一条按 token 计费的路径，
与 `/api/augment/start` 同一档 ⇒ 挂鉴权。判据取自「这条请求会不会替调用方花钱/改状态」，
而不是「HTTP 动词是什么」（本仓有 POST 只读的先例，见 `test_api_security` 的白名单）。

**`multilingual.enabled` 住在这里**：出厂 `false`，所以翻译路径默认关闭；`false` 时
先出声再读文件，这样关掉闸的部署不会被一条请求拖着去做白名单解析与整份读盘。
只读画像不受这只闸影响——检测不需要模型，把它一起关掉只会让配置更难核对。

**判据住在 SDK 层**：目标语言是否在清单内由 `MultilingualSupport.batch_translate` 顶部的
`DataValidationError` 判（→ 400），批尺寸下界由 `MultilingualConfig.__post_init__`
的 `require_count` 判，`augmentor/language.py` 和这里都不重复校验。
"""

import json
from typing import Any, Dict, List, Optional

from fastapi import APIRouter, Depends, HTTPException
from pydantic import BaseModel

from ..deps import (
    get_pipeline,
    mutate_json_file,
    read_json_file,
    resolve_data_path,
    run_in_thread,
    to_http_error,
    verify_api_key,
    write_json_file_locked,
)

router = APIRouter(tags=["dataset"])


class LanguageProfileRequest(BaseModel):
    """语言画像请求

    `text_key` 是参与检测的字段名，默认与增强产物同一口径（`instruction`）。
    """
    input_file: str
    text_key: str = "instruction"


class LanguageProfileResponse(BaseModel):
    """语言画像结果

    `supported_langs` / `default_target_lang` 是**本次生效值**（取自
    `config.multilingual.*`）；`outside_supported` 列出落在清单之外的检测标签，
    其中 `mixed` 是检测标签而不是语言码，出现它不构成错误。
    """
    total_items: int
    distribution: Dict[str, int]
    ratios: Dict[str, float]
    outside_supported: List[str]
    supported_langs: List[str]
    default_target_lang: str


class TranslateRequest(BaseModel):
    """批量翻译请求

    `target_lang` 省略时才落到 `multilingual.default_target_lang`（权威序：
    请求参数 > 配置键 > 内置默认）。取值是否在清单内由 SDK 层判。

    `output_file` 是 A283 的落盘口（L236）：省略时行为与从前逐格相同——整份译文只在
    响应体里，刷新页面就没了；给了就把译文原子写进白名单数据根，响应回一个可核对的
    绝对落点。这条路径逐条调模型、按 token 计费，所以「花了钱要不要留下东西」的开关
    住在这里，不给只读端点也加写口。
    """
    input_file: str
    target_lang: Optional[str] = None
    text_key: str = "instruction"
    keep_original: bool = True
    output_file: Optional[str] = None


def _merge_inplace_translation(
    current: List[Dict[str, Any]],
    snapshot: List[Dict[str, Any]],
    translated: List[Dict[str, Any]],
) -> None:
    """`mutate_json_file` 的 transform：锁内重读后就地合并译文（t419）

    翻译在锁外进行，期间别的请求可能已经持锁改过同一份文件。若拿旧快照整份覆盖，
    那些改动就丢了（两边还都回 200）。这里按**原始条目内容**对齐：只有当前条目与
    快照里的原条目逐字段相同（期间没人动它）才换成对应译文；被并发改过的保留当前
    值，被删的不复活，并发新增的条目原样不动。

    `mutate_json_file` 的 transform 约定是**就地修改**（返回值被忽略），所以结果写回
    同一个列表对象。

    Args:
        current: `path_lock` 内重读的盘上内容
        snapshot: 发起翻译时读到的旧快照
        translated: 翻译结果（与快照同序、同长）
    """

    def key(item: Dict[str, Any]) -> str:
        return json.dumps(item, sort_keys=True, ensure_ascii=False)

    by_source = {key(item): out for item, out in zip(snapshot, translated)}
    current[:] = [by_source.get(key(item), item) for item in current]


class TokenUsage(BaseModel):
    """C19 单次调用的 token / 费用账本读数（估算口径，estimated 恒 True）。

    价格不臆造：`AUGMENTOR_TOKEN_COST_PER_1K_USD` 未配置时费用为 0，但 token 与调用次数
    照实记账；estimated 字段让调用方一眼看出这不是模型分词器的精确值。
    """
    calls: int
    prompt_tokens: int
    completion_tokens: int
    total_tokens: int
    estimated: bool
    estimated_cost_usd: float


class TranslateResponse(BaseModel):
    """批量翻译结果

    `batches` 与 `batch_size` 一起才看得出分批确实发生：25 条 / 批宽 10 是 3 批，
    没分批的话飞行中的翻译任务数就是整份清单的长度。

    后四只是失败回执面（L221 / A270）：逐条翻译异常过去被吞成「回退原文」，端点回 200 时
    调用方读不出产物里混着原文。`failed_indices` 是全量下标（可直接指回 `input_file`），
    `errors` 是前 20 条样本、`errors_truncated` 说明样本是否收窄——计数与下标不随样本收窄。
    `skipped` / `skipped_indices` 是未调用模型的条目（源文本为空/缺失，或已是目标
    语言）：`failed=0` 不等于每条都翻了，实际经模型翻译的条数为
    `total - failed - skipped`。

    `output_file` 只在请求给了落盘口时才非空，值是**已 resolve 的绝对路径**（与
    `convert` / `aggregate` 同形）：调用方拿它去核对盘上那一份，而不是把响应体里的
    `items` 当唯一副本。请求没给时为 `None`——用「键在不在」区分不了「没落盘」与
    「落了盘但没回显」，所以两态都要在契约里可读。

    `token_usage` 是本次请求的账本增量（C19）：逐条翻译无论成败都计 prompt token，
    成功才计 completion token；费用是估算，未配置单价时为 0 而不是编一个价格。
    """
    total: int
    batches: int
    batch_size: int
    target_lang: str
    supported_langs: List[str]
    items: List[Dict[str, Any]]
    output_file: Optional[str] = None
    failed: int
    failed_indices: List[int]
    skipped: int = 0
    skipped_indices: List[int] = []
    errors: List[Dict[str, Any]]
    errors_truncated: bool
    token_usage: TokenUsage


@router.post(
    "/api/dataset/language-profile",
    response_model=LanguageProfileResponse,
    summary="语言分布画像",
)
async def language_profile_endpoint(request: LanguageProfileRequest):
    """按 `config.multilingual.*` 的生效值统计数据集语言分布（不打模型、不落盘）"""
    try:
        from augmentor.language import language_profile

        p = get_pipeline()
        multilingual = p.config.multilingual
        path = resolve_data_path(request.input_file)
        items = await read_json_file(path)
        return await run_in_thread(
            language_profile,
            items,
            supported_langs=multilingual.supported_langs,
            default_target_lang=multilingual.default_target_lang,
            text_key=request.text_key,
        )
    except HTTPException:
        # 白名单越界（403）等已由 deps 出声，不能被 to_http_error 降级成 500
        raise
    except Exception as e:
        raise to_http_error(e) from e


@router.post(
    "/api/dataset/translate",
    response_model=TranslateResponse,
    summary="批量翻译数据集",
)
async def translate_endpoint(request: TranslateRequest,
                             _auth: None = Depends(verify_api_key)):
    """按 `multilingual.translate_batch_size` 分批翻译；`enabled` 为 false 时直接拒

    部分失败仍走 200：整批失败（后端缺失）由 SDK 的 `ModelNotConfiguredError` 落 400，
    而「7 条里 1 条没翻成」既不是客户端错误也不是服务端故障，重发整份只会重复花钱。
    它的诚实读数在响应体里（`failed` / `failed_indices`），不在状态码里。

    给了 `output_file` 时多两步，顺序是量过的：**落点先解析、再动模型**——越界落点
    403 出声时一条模型调用都还没发出，花钱路径上的参数错误不该先花一笔才知道。
    """
    try:
        from augmentor.language import translate_dataset
        from api.token_ledger import delta, get_ledger, metered_backend, snapshot

        p = get_pipeline()
        multilingual = p.config.multilingual
        if not multilingual.enabled:
            raise HTTPException(
                status_code=400,
                detail="multilingual.enabled 为 false，翻译路径未启用",
            )
        path = resolve_data_path(request.input_file)
        output_path = (
            resolve_data_path(request.output_file, for_write=True)
            if request.output_file else None
        )
        items = await read_json_file(path)

        def run():
            ledger = get_ledger()
            before = snapshot()
            backend = p.model_backend
            if backend is not None:
                backend = metered_backend(backend, ledger)
            result = translate_dataset(
                items,
                backend=backend,
                supported_langs=multilingual.supported_langs,
                default_target_lang=multilingual.default_target_lang,
                batch_size=multilingual.translate_batch_size,
                target_lang=request.target_lang,
                text_key=request.text_key,
                keep_original=request.keep_original,
            )
            result["token_usage"] = delta(before, snapshot())
            return result

        result = await run_in_thread(run)
        if output_path is not None:
            if output_path == path:
                # 就地（output_file == input_file）：读在锁外、写也必须在锁内，
                # 且不能拿旧快照整份覆盖并发写（t419，t390 round6 审计 §3）。
                await mutate_json_file(
                    path,
                    lambda current: _merge_inplace_translation(
                        current, items, result["items"]),
                )
            else:
                # 非就地：落点同样可能是别人正在改的文件，写必须持锁。
                await write_json_file_locked(output_path, result["items"])
            result["output_file"] = str(output_path)
        return result
    except HTTPException:
        raise
    except Exception as e:
        raise to_http_error(e) from e
