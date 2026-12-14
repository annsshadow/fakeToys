# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""C19 — 翻译回执必须披露 token / 费用账本；先失败再实现。"""

from __future__ import annotations

import json
from pathlib import Path
from types import SimpleNamespace

import pytest
from fastapi.testclient import TestClient

import api.deps as deps
from api.main import app
from api.token_ledger import delta
from tests.integration.test_translate_failure_receipt_l221 import (
    SelectiveBackend,
    language_config,
)

AI_DIR = Path(__file__).resolve().parent.parent.parent

TOKEN_KEYS = {
    "calls",
    "prompt_tokens",
    "completion_tokens",
    "total_tokens",
    "estimated",
    "estimated_cost_usd",
}


def _items_file(tmp_path: Path) -> str:
    path = tmp_path / "c19_items.json"
    path.write_text(
        json.dumps([{"instruction": f"猫喜欢吃什么食物{i}", "output": "猫粮"} for i in range(3)],
                   ensure_ascii=False),
        encoding="utf-8",
    )
    return str(path)


@pytest.fixture()
def client(monkeypatch, tmp_path: Path):
    cfg = language_config(tmp_path, **{"multilingual.enabled": True})
    stub = SimpleNamespace(config=cfg, model_backend=SelectiveBackend())
    monkeypatch.setattr(deps, "_pipeline", stub)
    with TestClient(app) as c:
        yield c, tmp_path


def test_translate_receipt_exposes_token_ledger(client, monkeypatch):
    c, tmp_path = client
    monkeypatch.setenv("AUGMENTOR_TOKEN_COST_PER_1K_USD", "1")
    response = c.post(
        "/api/dataset/translate",
        json={"input_file": _items_file(tmp_path), "target_lang": "en"},
    )
    assert response.status_code == 200
    receipt = response.json()
    assert TOKEN_KEYS <= set(receipt.get("token_usage", {}))
    usage = receipt["token_usage"]
    assert usage["estimated"] is True
    assert usage["calls"] >= 1
    assert usage["prompt_tokens"] > 0
    assert usage["completion_tokens"] > 0
    assert usage["total_tokens"] == usage["prompt_tokens"] + usage["completion_tokens"]
    assert usage["estimated_cost_usd"] >= 0


def test_translate_receipt_token_usage_is_per_call_delta(client, monkeypatch):
    c, tmp_path = client
    monkeypatch.setenv("AUGMENTOR_TOKEN_COST_PER_1K_USD", "1")
    payload = {"input_file": _items_file(tmp_path), "target_lang": "en"}
    first = c.post("/api/dataset/translate", json=payload).json()["token_usage"]
    second = c.post("/api/dataset/translate", json=payload).json()["token_usage"]
    assert second["calls"] == first["calls"]
    assert second["total_tokens"] == first["total_tokens"]
    assert set(second) == TOKEN_KEYS


def test_openapi_declares_token_usage():
    schema = app.openapi()["components"]["schemas"]["TranslateResponse"]
    assert "token_usage" in schema["properties"]
    assert "token_usage" in schema["required"]


def test_delta_never_reports_negative():
    before = {"calls": 2, "prompt_tokens": 10, "completion_tokens": 4,
              "total_tokens": 14, "estimated": True, "estimated_cost_usd": 0.014}
    after = {"calls": 1, "prompt_tokens": 5, "completion_tokens": 1,
             "total_tokens": 6, "estimated": True, "estimated_cost_usd": 0.006}
    result = delta(before, after)
    assert result["calls"] == 0
    assert result["prompt_tokens"] == 0
    assert result["total_tokens"] == 0
    assert result["estimated_cost_usd"] == 0.0
