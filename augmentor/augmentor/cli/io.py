# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""CLI 共用 I/O helper（由 cli.py 拆出）"""

import json
import sys
from pathlib import Path

from ..exceptions import DataFormatError


def harden_stdio():
    """把 stdout / stderr 的编码错误处理从 `strict` 换成 `replace`（A98）

    子进程管道按 locale 编码时（zh-CN Windows 上就是 GBK），用户数据里一个 emoji 会让
    整条命令崩成 `UnicodeEncodeError` ⇒ 被 `cli.py:main()` 翻译成人退出码 1，而 1 在
    `docs/projects/augmentor/02-架构.md` §6 的口径里正是「判决未通过」那一档 ⇒ 崩溃与判负同号。

    只改错误处理器、不改编码：GBK 能编码的字符逐字节不变，所以今天正常的输出一个字都不
    会变；变的只有今天**根本产不出来**（崩掉）的那批字符，它们落成一个 `?`，JSON 输出
    因此仍可被 `json.loads` 解析。
    """
    for stream in (sys.stdout, sys.stderr):
        if getattr(stream, "errors", None) == "strict" and hasattr(stream, "reconfigure"):
            stream.reconfigure(errors="replace")


def _load_items(path: str):
    """加载数据文件：`.jsonl` 逐行解析，其余按 JSON 整段读

    `.jsonl`（一行一条 JSON）是上传 / convert / augment 都认的同一家族格式，
    而 preview / quality / export / profiling 等命令组共用本函数读 `--input`；
    此前这里只有 `json.load`，`.jsonl` 会被报成「Extra data」的多余数据错误。

    Args:
        path: 文件路径（`.jsonl` 或不区分大小写的变体走逐行解析）

    Returns:
        数据列表

    Raises:
        DataFormatError: `.jsonl` 的某一行不是合法 JSON（仍是 ValueError；消息带文件与行号，原始 JSONDecodeError 在 __cause__）
    """
    with open(path, 'r', encoding='utf-8') as f:
        if Path(path).suffix.lower() != '.jsonl':
            return json.load(f)
        items = []
        for lineno, line in enumerate(f, 1):
            if not line.strip():
                continue
            try:
                items.append(json.loads(line))
            except json.JSONDecodeError as e:
                raise DataFormatError(
                    f"{path} 第 {lineno} 行不是合法 JSON: {e}"
                ) from e
        return items


def _save_items(items, path: str):
    """保存数据到 JSON 文件

    Args:
        path: 文件路径
    """
    output_path = Path(path)
    output_path.parent.mkdir(parents=True, exist_ok=True)
    with open(output_path, 'w', encoding='utf-8') as f:
        json.dump(items, f, ensure_ascii=False, indent=2)


def _dump_json(data, path: str):
    """将任意可 JSON 序列化对象写入文件

    Args:
        data: 可 JSON 序列化对象
        path: 输出文件路径
    """
    output_path = Path(path)
    output_path.parent.mkdir(parents=True, exist_ok=True)
    with open(output_path, 'w', encoding='utf-8') as f:
        json.dump(data, f, ensure_ascii=False, indent=2, default=str)


def _print(data):
    """打印 JSON 结果

    Args:
        data: 任意可序列化对象
    """
    print(json.dumps(data, ensure_ascii=False, indent=2, default=str))
