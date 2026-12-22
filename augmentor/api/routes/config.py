# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""配置与模型 API 路由"""

import copy
import dataclasses
from typing import Any, Dict, List

from fastapi import APIRouter, Depends, HTTPException
from pydantic import BaseModel, ConfigDict

from augmentor.exceptions import DataValidationError

from ..deps import (
    raise_internal_error,

    config_file_path,
    get_pipeline,
    invalidate_config_caches,
    resolve_within_roots,
    to_http_error,
    verify_api_key,
)
from ..schemas import MessageResponse

router = APIRouter(tags=["config"])


class ConfigResponse(BaseModel):
    """当前生效的配置

    只暴露各分区的**关键项**，不是 `AppConfig` 的完整镜像——密钥等敏感字段
    不会出现在响应里。各分区用 `Dict` 承载，因此新增配置项不需要改这个模型。
    """
    default_model: str
    augmentation: Dict[str, Any]
    quality: Dict[str, Any]
    dedup: Dict[str, Any]
    export: Dict[str, Any]
    vector: Dict[str, Any]
    rag: Dict[str, Any]
    multimodal: Dict[str, Any]
    # L215：新增两只**只读**节。`versioning.enabled` / `visualization.enabled` 从今天起
    # 有正牌读者（管道阶段入口），而这两节不在 `POST /api/config` 的写入清单里，
    # 所以这里的语义是「操作者看得见生效值」，不是「这里可以改它」。
    versioning: Dict[str, Any]
    visualization: Dict[str, Any]
    # L327（A272 收口）：`multilingual` 也成一只**只读**节 —— 它四只键
    # （`enabled` / `default_target_lang` / `supported_langs` / `translate_batch_size`）
    # 从 L217 起就有正牌读者（`api/routes/language.py` 的语言画像与翻译两条端点
    # 在**运行时**消费它们），按 L214 定下的规矩「**有读者 ⇒ 必须可见**」，
    # 它就该在回显面上看得见；而它**不在** `POST /api/config` 的写入清单里
    # （改它要重启、且牵动翻译路径的生效时机）⇒ 这里的语义同样是
    # 「操作者看得见生效值」，**不是**「这里可以改它」。
    multilingual: Dict[str, Any]
    # t128：`web.max_upload_bytes` 给前端做上传前预检（`file.size` 超限就地提示，
    # 不必先把整包发出去再收 413）。只回显这一个键：`data_roots` 这类部署路径
    # 刻意不回显（同 StatusResponse 缓存目录的口径）。
    web: Dict[str, Any]


class ModelsResponse(BaseModel):
    """可用模型清单"""
    models: List[str]
    default: str


class ConfigUpdateRequest(BaseModel):
    """配置更新请求

    `extra="allow"` 不是为了「什么都能写」，是为了**报得出来**（A151，与 A86 同构的
    另一半）。A86 修的是节内未知子键被 `hasattr` 静默丢弃，而**节级**一直漏网：
    pydantic 默认 `extra="ignore"` 先把不认识的顶层键吃掉，路由再只遍历那七节，于是
    `{"web": {"max_upload_bytes": 0}}` 实测回 **200 +「配置已保存」+ `ignored_keys: []`**，
    而内存对象与磁盘文件一字未改 —— 比节内拼错更安静，因为连那份干净清单都是空的。
    写入清单本身不变（改 `web` 节牵动端口/白名单/CORS 的生效时机，属于「要不要给这节
    开重启语义」的独立决定），本轮只把静默改成出声。
    """
    model_config = ConfigDict(extra="allow")

    default_model: str | None = None
    augmentation: dict | None = None
    quality: dict | None = None
    dedup: dict | None = None
    export: dict | None = None
    vector: dict | None = None
    rag: dict | None = None
    multimodal: dict | None = None


class ConfigUpdateResponse(MessageResponse):
    """更新配置的结果

    继承 `MessageResponse` 的 `success`/`message` 两键（语义不变），只多一
    `ignored_keys`：请求里**没有写进配置**的键清单（A86 写路径出声，A151 扩到节级）。
    形状两种：`section.key`（节内未知子键）与 `section`（整节不在写入清单里，
    或节名拼错），程序侧按「有没有点」就能分开消费。

    `message` 有两种主干（A152①）：写过东西是「配置已保存…」，一个键都没写成是
    「本次请求未写入任何配置项，config.yaml 保持不变」。**`success` 两边都是
    `True`** —— 它表示「请求被正常处理」，落没落盘看 `ignored_keys` 与文案主干，
    本端点不借 `success` 表达「你的键我一个字都没写进去」。
    """
    ignored_keys: List[str] = []


# `POST /api/config` 的写入清单。配置里 22 个节名（`ConfigValidator.consumed_section_keys()`
# 的 20 节 + `app` / `models` 两个元节）里只有这 7 节能写；名单之外的 15 节
# （`web` / `logging` / `versioning` …）改了要重启、或牵动生效时机（端口、白名单、
# CORS 装配），本端点不碰；A151 起它们会出现在 `ignored_keys` 里而不是静默消失。
# 这份名单与 `ConfigUpdateRequest` 的七个 dict 字段一一对应，由
# `tests/unit/test_upload_ceiling_l87.py::test_writable_list_matches_the_request_schema`
# 钉住。
WRITABLE_SECTIONS = ["augmentation", "quality", "dedup", "export",
                     "vector", "rag", "multimodal"]


# 写入清单里「值会被当成落点目录直接使用」的键（A341）。
# 由 `tests/unit/test_config_dir_containment_l277.py` 逐节机器核对：本名单必须
# 恰好覆盖 7 个可写节里所有「字符串值 + 目录/路径语义」的键，多写或少写都红。
_DIR_VALUED_KEYS: Dict[str, str] = {"vector": "storage_dir"}


def _reject_escaping_dir_value(section: str, key: str, value: Any) -> None:
    """把目录类配置键交给数据文件那一族的同一把闸（A341 修法 ①）

    为什么判在这里而不是 `VectorConfig.__post_init__`：白名单（`web.data_roots`）
    是 HTTP 面对「客户端传进来的路径」的授权边界，配置层没有它的概念，把闸装进
    配置类会让 CLI 与 SDK 的合法绝对路径一起失去落点。而「配置即权限」这条通路
    与 `resolve_within_roots` 拦的是同一件事——客户端给的路径不能逃出授权目录，
    两条入口口径不一致时，白名单只是把绕行挪到了更隐蔽的一格。

    判在 `apply_section_update` **之前**：坏值不该先在内存对象上留一秒，
    也不该被 `save_config` 写进磁盘。空串与非字符串交给配置层自己的
    `require_string`（那一路已经折成 400），这里只量「落在不在闸内」。

    Raises:
        HTTPException: 400 空值或含 `..` 组件；403 规范化之后落到白名单之外
    """
    if not isinstance(value, str) or not value.strip():
        return
    resolve_within_roots(value, f"{section}.{key}")



@router.get("/api/config", response_model=ConfigResponse, summary="获取配置")
async def get_config():
    """获取配置"""
    try:
        p = get_pipeline()
        return {
            "default_model": p.config.default_model,
            "augmentation": {
                "variants_per_seed": p.config.augmentation.variants_per_seed,
                "num_threads": p.config.augmentation.num_threads
            },
            "quality": {
                "enabled": p.config.quality.enabled,
                "threshold": p.config.quality.threshold
            },
            "dedup": {
                "enabled": p.config.dedup.enabled,
                "threshold": p.config.dedup.threshold
            },
            "export": {
                "default_format": p.config.export.default_format,
                "formats": p.config.export.formats
            },
            # L216：vector 五键从「两只回显、三只连回显都没有」升成**整节可见**——
            # 因为它们从今天起都有了正牌读者（`augmentor/semantic.py` 与管道建库阶段）。
            "vector": {
                "enabled": p.config.vector.enabled,
                "backend": p.config.vector.backend,
                "dimension": p.config.vector.dimension,
                "storage_dir": p.config.vector.storage_dir,
                "collection": p.config.vector.collection
            },
            "rag": {
                "enabled": p.config.rag.enabled,
                "default_format": p.config.rag.default_format,
                # L216：这两键**本来就有读者**（`cli/commands/quality.py` 的 rag 命令把
                # 生效值传给分块器），却从来不在 A138 的分档名单里，因此也没人回显它们。
                # 分区守卫 `test_the_two_tiers_partition_the_writable_sections` 本轮把这两只
                # 漏网的键抓了出来——按 L214 定稿的规矩「有读者 ⇒ 必须可见」补进回显面。
                "chunk_size": p.config.rag.chunk_size,
                "chunk_overlap": p.config.rag.chunk_overlap
            },
            "multimodal": {
                "enabled": p.config.multimodal.enabled,
                # L214：这两键从今天起有正牌读者（/api/multimodal/formats 与 /scan），
                # 回显它们才谈得上「操作者看得见生效值」。
                "image_extensions": p.config.multimodal.image_extensions,
                "audio_extensions": p.config.multimodal.audio_extensions
            },
            # L215：两节整节都不在写入清单里，因此这里各回显**已接上读者的那一只键**。
            # 不把 `visualization.types` 之类零读者的键塞进回显——那正是 A138 的幽灵形状。
            "versioning": {
                "enabled": p.config.versioning.enabled
            },
            "visualization": {
                "enabled": p.config.visualization.enabled
            },
            # L327（A272 收口）：`multilingual` 同样**整节不在写入清单里**，
            # 而它四只键**全部**有正牌读者（`api/routes/language.py` 的语言画像与翻译
            # 两条端点在运行时消费它们）⇒ 按「有读者 ⇒ 必须可见」整节回显。
            # **只读**的含义：改它只能改 `config.yaml` 并重启，
            # `POST /api/config` 送这一节会落进 `ignored_keys`（不静默、也不写入）。
            "multilingual": {
                "enabled": p.config.multilingual.enabled,
                "default_target_lang": p.config.multilingual.default_target_lang,
                "supported_langs": list(p.config.multilingual.supported_langs),
                "translate_batch_size": p.config.multilingual.translate_batch_size
            },
            # t128：只回显上传上限这一只键，给前端做 file.size 预检；
            # 白名单路径（data_roots）等部署细节不回显。
            "web": {
                "max_upload_bytes": p.config.web.max_upload_bytes
            }
        }
    except Exception as e:
        raise_internal_error(e)


def _restore_config(live, snapshot) -> None:
    """失败批次整批回滚：按字段把快照写回 live（对象身份不变）。

    段对象会被快照里的副本替换，所以调用方必须每次经 `p.config.<节>` 现读，
    不能长期持有某一个节对象。
    """
    for field in dataclasses.fields(snapshot):
        setattr(live, field.name, getattr(snapshot, field.name))


@router.post(
    "/api/config",
    response_model=ConfigUpdateResponse,
    summary="更新配置",
)
async def update_config(
    request: ConfigUpdateRequest, _auth: None = Depends(verify_api_key)
):
    """更新配置；只有真的写进了配置对象才持久化到 config.yaml（A152①）"""
    try:
        import dataclasses

        from augmentor.atomic_write import path_lock
        from augmentor.config import apply_section_update, save_config
        from augmentor.config_validator import ConfigValidator

        p = get_pipeline()
        updates = request.model_dump(exclude_none=True)

        # A384（L289）：「改内存 -> 整份落盘」必须在同一把按路径的锁里做完（L273 同族）。
        # 只罩 `save_config` 治不到这一形：A 先快照（还没带上 B 的改动）-> B 改完并写盘 ->
        # A 用旧快照后写 => 盘上整批丢而两边都回 200。罩住「判决 + 改 + 写」整段之后，
        # 最后落盘那一份必然带得上此前所有已提交的改动。
        # 这一把锁只出得了本进程：多 worker 那一档与 A156 / A158 同口径，仍记在账上。
        # 段内没有 `await`（整支端点是同步体），所以线程锁不会跨 `await` 持有。
        with path_lock(config_file_path()):
            # `applied` = 这一次请求是否真的往配置对象里写了东西（A152①）。它决定
            # 要不要落盘，所以口径必须是「写没写」而不是「有没有报错」：`default_model`
            # 是直接赋值（`apply_section_update` 管不到它），节内键则要扣掉被 `hasattr`
            # 丢回去的那些 —— 只提交未知键的请求（`{"augmentation": {"variants_per_item":
            # 3}}`，L88 自己的写面用例就是这个形状）算「没写」。
            # t546：失败批次整批回滚（内存也不许留半截）。旧实现在 p.config 上边改边
            # 校验：后一段被判非法（400）或 save_config 抛错（500）时，前面已改的段
            # 留在运行中的进程里，与盘不一致直到重启。这里先留快照，任何异常都按字段
            # 就地写回（对象身份不变，既有读者持的仍是同一只）。
            snapshot = copy.deepcopy(p.config)
            committed = False
            try:
                applied = False
                if "default_model" in updates:
                    p.config.default_model = updates["default_model"]
                    applied = True

                # `hasattr` 丢弃未知子键（不崩溃）是既有契约；本轮补的是「丢弃要出声」：
                # 拼错/多余的键被静默跳过却仍回 success，用户看不出「写了没生效」，与读路径
                # 的 A76 同族。`ignored_keys` 是给程序消费的干净清单，`message` 附「是否想写
                # X」给人看；判定、状态码与既有 `success`/`message` 的语义都不变，只加一键。
                #
                # 写入一律经 `apply_section_update`（L73 / A117）而不是裸 `setattr`：判据住在
                # 各节的 `__post_init__` 里，裸 `setattr` 不触发它 ⇒ 坏值能挂到运行中的对象上、
                # 还能被下面的 `save_config` 落盘（当次 200、重启即抛）。该函数要么全落、
                # 要么整批回滚，所以本端点不再存在「内存已改、文件未写」的中间态。
                ignored: List[str] = []
                notes: List[str] = []
                for section in WRITABLE_SECTIONS:
                    if section in updates:
                        section_config = getattr(p.config, section)
                        known = [f.name for f in dataclasses.fields(section_config)]
                        # A341：目录类键先过数据白名单，判在写内存对象之前 ⇒ 坏值既不进
                        # 内存也不落盘，回执是 400/403 而不是 200 + `ignored_keys: []`。
                        dir_key = _DIR_VALUED_KEYS.get(section)
                        if dir_key and dir_key in updates[section]:
                            _reject_escaping_dir_value(section, dir_key, updates[section][dir_key])
                        dropped = apply_section_update(section_config, updates[section])
                        for key in dropped:
                            ignored.append(f"{section}.{key}")
                            notes.append(
                                f"{section}.{key}"
                                + ConfigValidator._suggest(key, sorted(known))
                            )
                        # 「一个键都没落」的节不算写入：`apply_section_update` 只把 `hasattr`
                        # 判败的键退回来，所以「提交数 > 退回数」就是「至少 setattr 过一次」。
                        if len(updates[section]) > len(dropped):
                            applied = True

                # A151：节级漏网。`extra="allow"` 把不认识的顶层节留在 `model_extra` 里，
                # 于是这里能分清两种「没写进去」：配置里**有**这一节但本端点不写（`web` /
                # `logging` 那 15 节，改了要重启或牵动生效时机），以及节名压根拼错。
                # 从前前者被 pydantic 直接吃掉、连 `ignored_keys` 都是空的，实测
                # `{"web": {"max_upload_bytes": 0}}` 回 200「配置已保存」而 live 与磁盘未动。
                known_sections = (set(ConfigValidator.consumed_section_keys())
                                  | ConfigValidator.META_TOP_SECTIONS)
                for key in sorted(request.model_extra or {}):
                    ignored.append(key)
                    if key in known_sections:
                        notes.append(f"{key}（本端点不修改该节，请编辑 config.yaml 后重启服务）")
                    else:
                        notes.append(
                            key + ConfigValidator._suggest(
                                key, sorted(known_sections | set(ConfigUpdateRequest.model_fields)))
                        )

                # A152①：只有「真的写了东西」才落盘。`save_config` 是「读现有文件 → 合并 →
                # 整份重写」，而 `yaml.safe_dump` 不回写注释 ⇒ 一次什么都没写成的请求从前也会
                # 把磁盘上那份 `config.yaml` 的注释与排版一起抹掉。那 202 行注释里住的不是文档，
                # 是判据本身：自动保存档「10 倍静默写放大」的实测、`request_timeout` 取 120 而
                # 不是 60 的两侧代价、`max_upload_bytes` 默认 256 MiB 的定标依据。⇒ 空写入连
                # 文件都不碰：字节、mtime、内容缓存三者一律不动，`message` 也不再谎称已保存。
                if applied:
                    save_config(p.config, str(config_file_path()))
                    # 写盘成功即作废内容类缓存：`save_config` 是整份重序列化，`web` 那两键
                    # （数据白名单、上传上限）也一起被重写了一遍，而读它们的缓存按
                    # `(路径, mtime_ns)` 建键 ⇒ 「改过配置文件，下一次读必然看见新值」这句话
                    # 本来是由操作系统时钟是否跨过一格决定的（本机 tick 实测 0.5 ms）。缓存的
                    # 写入方就在本进程，所以这一格只有显式失效能封死；跨进程与「保住 mtime」
                    # 的写方管不到，那两格记在 A156 / A158。
                    invalidate_config_caches()
                    message = "配置已保存，部分配置需要重启服务生效"
                else:
                    message = "本次请求未写入任何配置项，config.yaml 保持不变"
                committed = True
            finally:
                if not committed:
                    _restore_config(p.config, snapshot)
        if ignored:
            # 措辞从「未知配置项」改成「未写入的配置项」：A151 之后这份清单里
            # 也可能是**存在但本端点不写**的节（`web`），叫它「未知」是假话。
            message += "（已忽略未写入的配置项：" + "、".join(notes) + "）"
        return {"success": True, "message": message, "ignored_keys": ignored}
    except HTTPException:
        # `resolve_within_roots` 的 400/403 已经是对调用方说清楚的话，不能被下面的
        # 兜底分支折成 500（那会把「你给的落点在闸外」报成「服务端坏了」）。
        raise
    except DataValidationError as e:
        # 越界的新值要的是 400（「你给的这个值不合法」），不是 500（「服务端坏了」）。
        # `DataValidationError` 是 `ValueError` 子类，`to_http_error` 那一档正好译成
        # 400 且回传原文案；必须排在下面的 `Exception` 分支之前，否则一律落 500。
        raise to_http_error(e) from e
    except Exception as e:
        raise_internal_error(e)


@router.get("/api/models", response_model=ModelsResponse, summary="列出可用模型")
async def list_models():
    """列出可用模型"""
    try:
        p = get_pipeline()
        models = list(p.config.models.keys())
        return {"models": models, "default": p.config.default_model}
    except Exception as e:
        raise_internal_error(e)
