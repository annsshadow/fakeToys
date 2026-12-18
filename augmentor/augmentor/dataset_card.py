# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""导出目录的数据集卡（README.md）与清单（manifest.json）。

存在理由（research 候选 5，S / 可证伪）：
    导出目录过去只写数据文件，消费者拿到一份 `train_alpaca.json` 却无从得知
    它来自哪里、有哪些字段、多少条、每个文件是否完整。本模块在**同一次导出**里
    附带两份机器/人可读的旁车文件：
      * `README.md` —— 数据集卡：来源、字段、条数、许可占位、已知缺陷/限制；
      * `manifest.json` —— split、字段、条数、逐文件 sha256、导出时间、版本引用。

设计约束（与验收口径逐条对应）：
    * **离线零网络**：本模块只依赖标准库 + 本包 `atomic_write` / `export`，不发起
      任何网络请求；来源/许可默认写成占位符，不写真实域名或密钥。
    * **缺模板仍产最小卡**：`template_path` 指向不存在的文件（或为 None）时回退到
      内置最小卡，不整段失败；README 一定存在。
    * **向后兼容**：这是一个**新增**入口 `export_dataset_bundle`，不改动
      `Exporter.export / export_all_formats / export_batch` 的任何行为与返回值。
    * **不引入新依赖**：hashlib / json / datetime / pathlib 均为标准库。

用法（调用方持有 `Exporter` 实例）：:

    from augmentor.export import Exporter
    from augmentor.dataset_card import export_dataset_bundle

    manifest = export_dataset_bundle(
        Exporter(), {"train": items, "test": items2}, out_dir, formats=["alpaca"]
    )
"""

import hashlib
import json
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Dict, List, Optional

from .atomic_write import atomic_write_json, atomic_write_text
from .exceptions import DataValidationError
from .export_enhanced import ExportFormat

#: manifest 结构版本。消费者据此判断能否解析字段；不随数据版本变化。
MANIFEST_SCHEMA_VERSION = "1"

#: 无模板时的最小卡也必须有这几节，缺一节即为缺陷（对应验收「来源/字段/条数/许可/限制」）。
_MINIMAL_CARD_TEMPLATE = """\
# {{DATASET_NAME}} 数据集卡

> 由 augmentor {{GENERATOR_VERSION}} 于 {{EXPORTED_AT}} 离线导出。
> 本卡为**最小模板**（未提供自定义模板）；字段与条数由导出数据自动生成。

## 来源

{{SOURCE}}

## 字段

{{FIELDS}}

## 条数

{{ITEM_COUNT_TOTAL}}

{{SPLITS_TABLE}}

## 许可

{{LICENSE}}

## 已知缺陷与限制

{{LIMITATIONS}}

## 文件校验（逐文件 sha256）

{{FILE_TABLE}}

> 清单见 `manifest.json`（schema_version={{SCHEMA_VERSION}}）。
"""

#: 自定义模板可使用的占位符白名单；未知占位符保持原样，便于模板作者自查。
_TEMPLATE_FIELDS = (
    "DATASET_NAME",
    "GENERATOR_VERSION",
    "EXPORTED_AT",
    "SOURCE",
    "LICENSE",
    "FIELDS",
    "ITEM_COUNT_TOTAL",
    "SPLITS_TABLE",
    "LIMITATIONS",
    "FILE_TABLE",
    "SCHEMA_VERSION",
)

_DEFAULT_SOURCE = "<来源占位：请补充数据来源说明>"
_DEFAULT_LICENSE = "<许可占位：请补充数据集许可>"
_DEFAULT_LIMITATIONS: List[str] = [
    "来源与许可当前为占位符，公开发布前必须替换为真实信息。",
    "字段清单来自导出记录的键并集，随上游数据变化，消费方需按 manifest 校验。",
    "逐文件 sha256 仅覆盖本次导出的数据文件，不覆盖外部再分发后的副本。",
]

#: 导出格式到文件扩展名的映射；未列出的格式沿用历史约定 `.json`。
#: 这里给 jsonl 显式 `.jsonl`，使 bundle 的 `<split>/data.<ext>` 自描述。
#: 注意：这不改旧 `Exporter.export_batch` 的历史行为（它仍产出 `*_jsonl.json`）。
_FORMAT_EXTENSIONS: Dict[str, str] = {
    ExportFormat.JSONL.value: ".jsonl",
    ExportFormat.CSV.value: ".csv",
    ExportFormat.TSV.value: ".tsv",
}


def file_sha256(path: Any) -> str:
    """计算文件的 sha256（流式读取，避免把大文件整份读进内存）。

    Args:
        path: 文件路径（`str` 或 `Path`）

    Returns:
        64 位小写十六进制摘要字符串
    """
    digest = hashlib.sha256()
    with open(Path(path), "rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _collect_fields(items: List[Dict]) -> List[str]:
    """按键在数据中**首次出现的顺序**收集字段并集；空数据返回空列表。"""
    fields: List[str] = []
    seen = set()
    for item in items:
        for key in item:
            if key not in seen:
                seen.add(key)
                fields.append(key)
    return fields


def _render_table(headers: List[str], rows: List[List[str]]) -> str:
    """渲染一张 Markdown 表格（表头 + 分隔行 + 数据行）。"""
    lines = [
        "| " + " | ".join(headers) + " |",
        "| " + " | ".join("---" for _ in headers) + " |",
    ]
    for row in rows:
        lines.append("| " + " | ".join(str(cell) for cell in row) + " |")
    return "\n".join(lines)


def render_dataset_card(manifest: Dict[str, Any], template: Optional[str]) -> str:
    """把 manifest 渲染成 README.md 文本。

    Args:
        manifest: 由 `build_manifest` 生成的清单
        template: 模板文本；为 None（调用方未给模板或模板不存在）时用内置最小卡

    Returns:
        README.md 的完整文本
    """
    splits_table = _render_table(
        ["split", "条数", "字段", "文件"],
        [
            [
                name,
                info["item_count"],
                ", ".join(info["fields"]) or "(空)",
                ", ".join(f["path"] for f in info["files"]) or "(无)",
            ]
            for name, info in manifest["splits"].items()
        ],
    )
    file_table = _render_table(
        ["路径", "格式", "字节", "sha256"],
        [
            [f["path"], f["format"], f["bytes"], f["sha256"]]
            for f in manifest["files"]
        ],
    )
    context = {
        "DATASET_NAME": manifest["dataset_name"],
        "GENERATOR_VERSION": manifest["generator"]["version"],
        "EXPORTED_AT": manifest["exported_at"],
        "SOURCE": manifest["source"],
        "LICENSE": manifest["license"],
        "FIELDS": ", ".join(manifest.get("all_fields", [])) or "(空)",
        "ITEM_COUNT_TOTAL": "数据集共 %d 条（%d 个 split）"
        % (manifest["total_items"], len(manifest["splits"])),
        "SPLITS_TABLE": splits_table,
        "LIMITATIONS": "\n".join("- " + line for line in manifest["known_limitations"]),
        "FILE_TABLE": file_table,
        "SCHEMA_VERSION": manifest["schema_version"],
    }
    text = template if template is not None else _MINIMAL_CARD_TEMPLATE
    for key in _TEMPLATE_FIELDS:
        text = text.replace("{{%s}}" % key, str(context[key]))
    return text


def build_manifest(
    output_dir: Path,
    datasets: Dict[str, List[Dict]],
    format_paths: Dict[str, Dict[str, Path]],
    *,
    dataset_name: str,
    source: str,
    license_name: str,
    known_limitations: List[str],
    exported_at: str,
    generator_version: str,
    used_template: bool,
) -> Dict[str, Any]:
    """根据落盘文件构造 manifest 字典（纯函数，不写盘）。

    Args:
        output_dir: 导出根目录，文件记录用相对它的 POSIX 路径
        datasets: split 名到原始记录的映射
        format_paths: split 名到 {格式: 实际路径} 的映射
        dataset_name / source / license_name / known_limitations: 卡的元数据
        exported_at: ISO8601 导出时间
        generator_version: 导出器版本引用
        used_template: 是否成功应用了用户模板

    Returns:
        可 JSON 序列化的 manifest 字典
    """
    all_fields: List[str] = []
    for items in datasets.values():
        for field in _collect_fields(items):
            if field not in all_fields:
                all_fields.append(field)

    files: List[Dict[str, Any]] = []
    splits: Dict[str, Any] = {}
    for name, items in datasets.items():
        split_files: List[Dict[str, Any]] = []
        for fmt, path in format_paths.get(name, {}).items():
            record = {
                "path": path.relative_to(output_dir).as_posix(),
                "format": fmt,
                "sha256": file_sha256(path),
                "bytes": path.stat().st_size,
            }
            split_files.append(record)
            files.append(record)
        splits[name] = {
            "item_count": len(items),
            "fields": _collect_fields(items),
            "files": split_files,
        }

    return {
        "schema_version": MANIFEST_SCHEMA_VERSION,
        "dataset_name": dataset_name,
        "exported_at": exported_at,
        "generator": {"name": "augmentor", "version": generator_version},
        "source": source,
        "license": license_name,
        "known_limitations": known_limitations,
        "used_template": used_template,
        "total_items": sum(len(items) for items in datasets.values()),
        "all_fields": all_fields,
        "splits": splits,
        "files": files,
    }


def export_dataset_bundle(
    exporter: Any,
    datasets: Dict[str, List[Dict]],
    output_dir: Any,
    formats: Optional[List[str]] = None,
    template_path: Optional[str] = None,
    dataset_name: str = "dataset",
    source: Optional[str] = None,
    license_name: Optional[str] = None,
    known_limitations: Optional[List[str]] = None,
    exported_at: Optional[str] = None,
    generator_version: Optional[str] = None,
) -> Dict[str, Any]:
    """导出多 split 数据并附带 README.md 数据集卡与 manifest.json。

    这是**新增**入口：内部复用 `Exporter.export` 写数据文件，因此数据格式与
    旧调用方完全一致；旧方法本身不被修改。整个过程离线完成，零网络。

    Args:
        exporter: `Exporter` 实例（任何带 `export(items, path, fmt)` 的对象）
        datasets: split 名到记录列表的映射；空列表表示空 split（仍会产出卡）
        output_dir: 导出根目录
        formats: 格式名列表，为 None 时用 exporter 的默认格式
        template_path: 数据集卡模板文件路径；不存在 / None 时用内置最小卡
        dataset_name: 卡标题里的名字
        source / license_name / known_limitations: 卡的元数据（默认占位符）
        exported_at: ISO8601 导出时间，None 时取当前 UTC 时间
        generator_version: 版本引用，None 时读取 `augmentor.__version__`

    Returns:
        写入磁盘的 manifest 字典
    """
    output_dir = Path(output_dir).resolve()
    output_dir.mkdir(parents=True, exist_ok=True)

    format_names = formats if formats is not None else [exporter.default_format.value]
    for fmt in format_names:
        ExportFormat(fmt)  # 非法格式早失败，避免写出半份清单

    # 用相对路径表示数据文件，目录结构与 split 同名：<split>/data.<ext>
    format_paths: Dict[str, Dict[str, Path]] = {}
    for split_name, items in datasets.items():
        split_dir = require_split_dir(output_dir, split_name)
        split_paths: Dict[str, Path] = {}
        for fmt in format_names:
            ext = _FORMAT_EXTENSIONS.get(fmt, ".json")
            path = split_dir / ("data" + ext)
            exporter.export(items, str(path), fmt)
            split_paths[fmt] = path
        format_paths[split_name] = split_paths

    template = None
    used_template = False
    if template_path:
        tpl_file = Path(template_path)
        if tpl_file.is_file():
            template = tpl_file.read_text(encoding="utf-8")
            used_template = True

    if exported_at is None:
        exported_at = datetime.now(timezone.utc).isoformat().replace("+00:00", "Z")
    if generator_version is None:
        from . import __version__ as generator_version  # 延迟导入，避免循环
    if source is None:
        source = _DEFAULT_SOURCE
    if license_name is None:
        license_name = _DEFAULT_LICENSE
    if known_limitations is None:
        known_limitations = list(_DEFAULT_LIMITATIONS)

    manifest = build_manifest(
        output_dir,
        datasets,
        format_paths,
        dataset_name=dataset_name,
        source=source,
        license_name=license_name,
        known_limitations=known_limitations,
        exported_at=exported_at,
        generator_version=generator_version,
        used_template=used_template,
    )

    # 先写 README 再写 manifest：manifest 记录 files 只覆盖数据文件，
    # 不把 README / manifest 自身算进去（否则出现自引用 sha256）。
    atomic_write_text(output_dir / "README.md", render_dataset_card(manifest, template))
    atomic_write_json(output_dir / "manifest.json", manifest, ensure_ascii=False, indent=2)
    return manifest


def require_split_dir(output_dir: Path, split_name: str) -> Path:
    """得到（并创建）某个 split 的数据子目录。

    独立成函数是为了给 split 名留一道校验闸：拒绝绝对路径与 `..` 上跳，
    避免恶意 split 名把数据写到导出目录之外（与 `validation.require_within_dir`
    的同名意图一致，这里用更轻的实现，避免为一个字符串引入新依赖）。

    名字一旦不含分隔符且非 `.` / `..`，`output_dir / split_name` 必然位于导出
    目录内；若该位置是指向外部的符号链接，`build_manifest` 的 `relative_to`
    会 loud-fail，不需要这里再叠一层事实上不可达的检查。
    """
    if not split_name or split_name in (".", "..") or "/" in split_name or "\\" in split_name:
        raise DataValidationError("非法的 split 名称: %r" % split_name)
    split_dir = output_dir / split_name
    split_dir.mkdir(parents=True, exist_ok=True)
    return split_dir
