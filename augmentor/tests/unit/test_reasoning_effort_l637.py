# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t637：OpenAI 推理档位 reasoning_effort 透传与运行依赖完整性守卫。

背景：captain 用 qwen3.5-4b 实测，默认 reasoning 把 max_tokens=64 全耗在
reasoning_content、content 为空；显式 reasoning_effort="none" 得 content="4"、
completion_tokens=2。因此配置里必须能带上这一档，并在 OpenAI 请求体里透传。
"""
import ast
from pathlib import Path

import pytest

from augmentor.config import ModelConfig, REASONING_EFFORT_CHOICES
from augmentor.config_validator import ConfigValidator
from augmentor.exceptions import DataValidationError
from augmentor.models.openai_model import OpenAIBackend

ROOT = Path(__file__).resolve().parents[2]


def _backend(effort=None):
    cfg = ModelConfig(type="openai", api_key="k", model="m", reasoning_effort=effort)
    return OpenAIBackend(cfg)


@pytest.mark.parametrize("effort", REASONING_EFFORT_CHOICES)
def test_openai_payload_transmits_reasoning_effort(effort):
    _, payload = _backend(effort)._build_request([{"role": "user", "content": "hi"}])
    assert payload["reasoning_effort"] == effort


def test_reasoning_effort_none_is_omitted_from_payload():
    _, payload = _backend(None)._build_request([{"role": "user", "content": "hi"}])
    assert "reasoning_effort" not in payload


@pytest.mark.parametrize("bad", ["extreme", "NONE", 0, True, []])
def test_reasoning_effort_rejects_unknown_values(bad):
    with pytest.raises(DataValidationError, match="reasoning_effort"):
        ModelConfig(type="openai", reasoning_effort=bad)


def test_reasoning_effort_in_model_entry_whitelist_and_nullable():
    fields = ConfigValidator.MODEL_ENTRY_FIELDS
    assert "reasoning_effort" in fields
    assert fields["reasoning_effort"]["type"] is str
    assert fields["reasoning_effort"]["nullable"] is True
    # 判决维仍在运行时 __post_init__，不放回 choices/range 表
    assert "choices" not in fields["reasoning_effort"]
    assert "range" not in fields["reasoning_effort"]


def test_reasoning_effort_through_config_write_path():
    from augmentor.config import apply_section_update, ModelConfig as MC

    m = MC(type="openai", api_key="k", model="m")
    apply_section_update(m, {"reasoning_effort": "none"})
    assert m.reasoning_effort == "none"
    with pytest.raises(DataValidationError, match="reasoning_effort"):
        apply_section_update(m, {"reasoning_effort": "bogus"})
    assert m.reasoning_effort == "none"


def test_requirements_declares_runtime_dependencies_used_by_imports():
    """requirements.txt 必须声明被产品代码直接 import 的运行依赖。"""
    req = (ROOT / "requirements.txt").read_text(encoding="utf-8")
    names = set()
    for line in req.splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        names.add(line.split("==")[0].split(">=")[0].split("<=")[0].split("[")[0].lower())
    assert {"pandas", "openpyxl", "psutil"} <= names


def test_openai_model_build_request_has_no_unconditional_reasoning_effort():
    """AST 守卫：reasoning_effort 只在显式配置非 None 时写入 payload。"""
    src = (ROOT / "augmentor" / "models" / "openai_model.py").read_text(encoding="utf-8")
    tree = ast.parse(src)
    fn = next(n for n in ast.walk(tree)
              if isinstance(n, ast.FunctionDef) and n.name == "_build_request")
    assigns = [n for n in ast.walk(fn) if isinstance(n, ast.Assign)
               and any(isinstance(t, ast.Subscript) and isinstance(t.slice, ast.Constant)
                       and t.slice.value == "reasoning_effort" for t in n.targets)]
    assert len(assigns) == 1
    assert any(isinstance(n, ast.If) and assigns[0] in ast.walk(n) for n in ast.walk(fn))
