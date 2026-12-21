# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t98：JSONL 上传走流式落盘（逐行解析、逐条写出），内存不随记录数线性涨。

30 MB 的 JSONL（20 万条）一次性解析成 items 再写盘，t90 实测 RSS 峰值约 9×
文件大小。这里钉住三件事：落盘字节与整份写口径逐字节相同、失败时目标文件
保持原样且不留临时件、以及一份大 JSONL 的 tracemalloc 峰值低于回归阈值。
"""

import io
import json

import pytest

ROWS = [
    {"instruction": "问1", "input": "", "output": "答1"},
    {"instruction": "问2", "input": "上文", "output": "答2"},
]
JSONL_BYTES = b"\n".join(json.dumps(r, ensure_ascii=False).encode("utf-8") for r in ROWS) + b"\n"
JSON_BYTES = json.dumps(ROWS, ensure_ascii=False).encode("utf-8")


@pytest.fixture
def api_env(tmp_path, monkeypatch):
    """白名单收到 tmp_path/ds，工作目录留在 tmp_path（同 L91 的收窄口径）。"""
    root = tmp_path / "ds"
    root.mkdir()
    monkeypatch.setenv("AUGMENTOR_DATA_ROOTS", str(root))
    monkeypatch.chdir(tmp_path)
    from fastapi.testclient import TestClient
    from api.main import app

    return TestClient(app), root, tmp_path


def post_upload(http, filename, content, input_format=None):
    files = {"file": (filename, io.BytesIO(content), "application/octet-stream")}
    data = {} if input_format is None else {"input_format": input_format}
    return http.post("/api/data/upload", files=files, data=data)


def test_jsonl_upload_is_byte_identical_to_full_write(api_env):
    http, root, _ = api_env
    resp = post_upload(http, "stream.jsonl", JSONL_BYTES)
    assert resp.status_code == 200, resp.text
    assert resp.json()["count"] == len(ROWS)
    saved = (root / "stream.json").read_text(encoding="utf-8")
    assert saved == json.dumps(ROWS, ensure_ascii=False, separators=(",", ":"))


def test_broken_line_keeps_existing_target_and_leaves_no_tmp(api_env):
    http, root, _ = api_env
    target = root / "keep.json"
    target.write_text('[{"old": 1}]', encoding="utf-8")
    resp = post_upload(http, "keep.jsonl", JSONL_BYTES + b"{not json\n")
    assert resp.status_code == 400
    assert target.read_text(encoding="utf-8") == '[{"old": 1}]'
    assert not list(root.glob(".keep.json.tmp-*"))


def test_non_object_line_reports_item_index(api_env):
    http, root, _ = api_env
    resp = post_upload(http, "shape.jsonl", b"42\n")
    assert resp.status_code == 400
    assert "第 1 个数据项必须是 JSON 对象" in resp.json()["detail"]
    assert not (root / "shape.json").exists()


def test_whole_json_array_named_jsonl_is_still_rejected(api_env):
    http, root, _ = api_env
    resp = post_upload(http, "lie.jsonl", JSON_BYTES)
    assert resp.status_code == 400
    assert "名字或 input_format 与内容不符" in resp.json()["detail"]


def test_blank_only_jsonl_lands_as_empty_array(api_env):
    http, root, _ = api_env
    resp = post_upload(http, "blank.jsonl", b"\n\n")
    assert resp.status_code == 200, resp.text
    assert resp.json()["count"] == 0
    assert (root / "blank.json").read_text(encoding="utf-8") == "[]"


def _large_jsonl(count: int) -> bytes:
    rows = [
        {"instruction": f"问{i}", "input": "上下文" * 3, "output": f"答{i}"}
        for i in range(count)
    ]
    return "\n".join(json.dumps(r, ensure_ascii=False) for r in rows).encode("utf-8")


def test_streaming_peak_is_far_below_full_parse(tmp_path):
    """同一份大 JSONL：流式峰值必须不到「整份解析 + 整份写」的一半。

    用相对阈值而不是绝对 MB，换机器仍然成立；两份产物同时要求逐字节一致。
    """
    import tracemalloc

    from augmentor.atomic_write import atomic_write_json
    from api.routes.data import _write_jsonl_upload_locked

    content = _large_jsonl(100_000)
    tracemalloc.start()
    try:
        count = _write_jsonl_upload_locked(content, tmp_path / "stream.json", "x.jsonl")
        _, stream_peak = tracemalloc.get_traced_memory()
    finally:
        tracemalloc.stop()
    tracemalloc.start()
    try:
        items = [json.loads(line) for line in content.decode("utf-8").splitlines() if line.strip()]
        atomic_write_json(tmp_path / "full.json", items)
        _, full_peak = tracemalloc.get_traced_memory()
    finally:
        tracemalloc.stop()

    assert count == 100_000
    assert (tmp_path / "stream.json").read_text(encoding="utf-8") == (
        (tmp_path / "full.json").read_text(encoding="utf-8")
    )
    print(f"PEAK_MB stream={stream_peak / 1048576:.1f} full={full_peak / 1048576:.1f}")
    assert stream_peak < full_peak * 0.5


def test_jsonl_upload_is_wired_to_the_streaming_writer(api_env, monkeypatch):
    """接线：JSONL 必须真的走 _write_jsonl_upload_locked，而不是又落回整份读。

    把路由里的分支改成 elif False 时，这条会精确变红（spy 一次都没被调用）。
    """
    from api.routes import data as data_module

    http, root, _ = api_env
    calls = []
    real = data_module._write_jsonl_upload_locked

    def spy(content, save_path, filename):
        calls.append(filename)
        return real(content, save_path, filename)

    monkeypatch.setattr(data_module, "_write_jsonl_upload_locked", spy)
    resp = post_upload(http, "wired.jsonl", JSONL_BYTES)
    assert resp.status_code == 200, resp.text
    assert calls == ["wired.jsonl"]
