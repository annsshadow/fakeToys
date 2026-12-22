# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t886：评测可复现性元数据 + 固定种子的冒烟测试（不调用真实模型）。"""

import json
from datetime import datetime, timezone

import numpy as np

import experiments.scaling_law as sl
from experiments import repro

REQUIRED_ENV = {"created_at", "python", "platform", "numpy", "torch", "git_commit"}


class FakeModel:
    """假模型：按 batch 均值给损失，不做任何真实推理。"""

    def loss(self, batch) -> float:
        return float(np.mean(batch))


def fake_eval(model, data, seed):
    """固定种子的假评测：同种子必须逐位相同。"""
    rng = np.random.RandomState(seed)
    batch = data[rng.randint(0, len(data), size=8)]
    return {"loss": model.loss(batch), "batch_sum": int(batch.sum())}


def test_collect_env_records_versions_and_commit_only():
    env = repro.collect_env(now=datetime(2026, 1, 2, 3, 4, 5, tzinfo=timezone.utc))
    assert set(env) == REQUIRED_ENV
    assert env["created_at"] == "2026-01-02T03:04:05+00:00"
    assert env["numpy"] is not None
    assert env["git_commit"] == "unknown" or len(env["git_commit"]) == 40
    # 不泄漏本机路径/用户名：只有版本、平台名与提交号。
    text = json.dumps(env, ensure_ascii=False)
    assert "Users" not in text and "\\\\" not in text


def test_git_commit_is_unknown_outside_a_repo(tmp_path):
    assert repro.git_commit(str(tmp_path)) == "unknown"


def test_same_seed_is_identical_different_seed_moves_the_batch(tmp_path):
    data = np.arange(100)
    model = FakeModel()

    first = fake_eval(model, data, seed=7)
    again = fake_eval(model, data, seed=7)
    other = fake_eval(model, data, seed=8)

    assert first == again
    assert first != other

    out = tmp_path / "result.json"
    payload = repro.write_result(out, seed=7, params={"model": "fake"}, results=first)
    loaded = json.loads(out.read_text(encoding="utf-8"))
    assert loaded == payload
    assert loaded["schema"] == repro.RESULT_SCHEMA
    assert loaded["seed"] == 7
    assert loaded["params"] == {"model": "fake"}
    assert loaded["results"] == first
    assert set(loaded["env"]) == REQUIRED_ENV


def test_scaling_sidecar_carries_seed_params_results_and_env(tmp_path, monkeypatch):
    sizes = [("T1", dict(n_layer=1, n_head=2, n_embd=24))]
    monkeypatch.setattr(sl, "SIZES", sizes)

    rows = sl.run(steps=8, out_csv=str(tmp_path / "scaling.csv"), seed=7, verbose=False)

    meta = json.loads((tmp_path / "scaling.meta.json").read_text(encoding="utf-8"))
    assert meta["seed"] == 7
    assert meta["params"] == {
        "steps": 8,
        "batch_size": 16,
        "block_size": 32,
        "sizes": {"T1": {"n_layer": 1, "n_head": 2, "n_embd": 24}},
    }
    assert meta["results"] == rows
    assert set(meta["env"]) == REQUIRED_ENV


def test_scaling_same_seed_reproduces_identical_rows(tmp_path, monkeypatch):
    monkeypatch.setattr(sl, "SIZES", [("T1", dict(n_layer=1, n_head=2, n_embd=24))])

    first = sl.run(steps=8, out_csv=str(tmp_path / "a.csv"), seed=5, verbose=False)
    second = sl.run(steps=8, out_csv=str(tmp_path / "b.csv"), seed=5, verbose=False)

    assert first == second
