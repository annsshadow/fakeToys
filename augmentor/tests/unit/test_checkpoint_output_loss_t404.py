# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""T404 守卫：断点显示已完成、但目标输出文件不存在时，不得静默写出空产物。

S 级缺陷（只读探针实证）：`build_task_id(input_file)`（pipeline.py:169-183）
只由输入路径派生。同一输入换一个输出路径重跑 ⇒ 命中旧断点、
`remaining_indices=[]`、`skipped=len(items)>0`、新输出文件不存在 ⇒
`all_results` 保持 [] ⇒ `atomic_write_json(output_file, [])` 写空数组，
报告 `output_count=0 / errors=[] / 进度 100%` —— 静默空成功（数据丢失）。

这与 t56 修的「无模型静默空成功」是同族但触发路径不同：此处
`remaining=[]` 根本不进循环，`_require_model_backend()` 不会被调用。

正确语义：断点只是加速缓存，产物文件才是真相。断点说已完成但产物不在，
说明断点与产物脱节（换输出路径 / 产物被删），必须丢弃陈旧断点从头重跑。
"""

import json

from augmentor import AugmentorPipeline
from augmentor.checkpoint import CheckpointManager


def _fake_seed(item, use_quality_check=False, existing_generated=None):
    return [{
        "instruction": "变体-" + str(item.get("instruction")),
        "input": item.get("input", ""),
        "output": item.get("output", ""),
    }]


def _make_pipeline(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    p = AugmentorPipeline()
    p.config.versioning.enabled = False
    p.config.versioning.auto_snapshot = False
    p.config.vector.enabled = False
    p.checkpoint_manager = CheckpointManager(checkpoint_dir=str(tmp_path / "ckpts"))
    p._require_model_backend = lambda: None
    p.augment_seed = _fake_seed
    return p


def test_completed_checkpoint_with_missing_output_reruns_full(tmp_path, monkeypatch):
    """同输入换输出路径重跑：新产物必须完整，不能是空的「成功」文件。"""
    p = _make_pipeline(tmp_path, monkeypatch)
    items = [
        {"instruction": "q1", "input": "", "output": "a1"},
        {"instruction": "q2", "input": "", "output": "a2"},
    ]
    src = tmp_path / "in.json"
    src.write_text(json.dumps(items, ensure_ascii=False), encoding="utf-8")
    out1 = tmp_path / "out1.json"
    out2 = tmp_path / "out2.json"

    first = p.augment_dataset(str(src), str(out1), use_checkpoint=True,
                              use_parallel=False, use_quality_check=False, use_dedup=False)
    assert first["output_count"] == 2, "首跑应正常产出 2 条"

    second = p.augment_dataset(str(src), str(out2), use_checkpoint=True,
                               use_parallel=False, use_quality_check=False, use_dedup=False)
    produced = json.loads(out2.read_text(encoding="utf-8"))
    assert len(produced) == 2, (
        "断点显示已完成但输出文件缺失时，应忽略陈旧断点从头重跑，"
        f"不得把空数组写成成功产物（实测 {len(produced)} 条）"
    )
    assert second["output_count"] == 2
    assert not second["errors"]
