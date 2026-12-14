# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""C22 补充契约：现代 LLM 组件「延伸实现」与讲义逐条同步。

背景：主线 ``minigrad/nn.py`` 用的是 LayerNorm + GELU + 标准 MHA，
**没有**采用 RMSNorm / RoPE / SwiGLU / GQA。本测试锁定两件事：

1. 代码侧：``minigrad/modern.py`` 把这些变体做成**纯 NumPy + engine.Tensor**
   的教学延伸实现（不引入 torch 硬依赖），且前向/反向数值正确；
2. 讲义侧：新增讲义 ``11-现代LLM组件.md`` 的 `````python` 代码块与实现逐字一致，
   并显式声明「主线未采用、这是延伸实现」，四处索引都能导航到它。

任一侧漂移（改了实现不改讲义、或讲义冒充主线已实现）都应让本测试变红。
"""

import re
from pathlib import Path

import numpy as np
import pytest

from minigrad import engine, modern

ROOT = Path(__file__).resolve().parents[2]
LAB = ROOT / "llm-lab"
DOCS = ROOT / "docs" / "projects" / "llm-lab"
SITE = ROOT / "docs" / "site" / "content" / "llm-lab"

LESSON = "11-现代LLM组件.md"


def _read(path):
    return path.read_text(encoding="utf-8")


def _fenced_python(text):
    return re.findall(r"```python\n(.*?)```", text, flags=re.S)


# ---------------------------------------------------------------- 代码侧真值


def test_modern_has_no_torch_hard_dependency():
    src = _read(LAB / "minigrad" / "modern.py")
    assert "import torch" not in src, "modern.py 不得引入 torch 硬依赖"
    assert "from torch" not in src


def test_code_fact_rmsnorm_signature():
    src = _read(LAB / "minigrad" / "modern.py")
    assert "def rmsnorm(x, weight, eps=1e-5):" in src
    body = src.split("def rmsnorm(x, weight, eps=1e-5):")[1].split("\ndef ")[0]
    code_only = re.sub(r'""".*?"""', "", body, flags=re.S)
    assert "engine.layernorm" not in code_only, "RMSNorm 必须独立实现，不能退化成 layernorm"


def test_code_fact_rope_helpers():
    src = _read(LAB / "minigrad" / "modern.py")
    assert "def rope_rotate_half(x):" in src
    assert "def rope_cos_sin(seq_len, dim, base=10000.0):" in src
    assert "def apply_rope(q, k, cos, sin):" in src


def test_code_fact_swiglu_and_gqa():
    src = _read(LAB / "minigrad" / "modern.py")
    assert "def swiglu(x, gate):" in src
    assert "class GroupedQueryAttention(Module):" in src
    assert "n_q_head" in src and "n_kv_head" in src


# ---------------------------------------------------------------- 数值正确性


def test_rmsnorm_unit_rms_and_backward():
    rng = np.random.default_rng(0)
    data = rng.normal(size=(3, 8))
    x = engine.Tensor(data.copy())
    w = engine.Tensor(np.ones(8))
    y = modern.rmsnorm(x, w)
    # 除以 sqrt(ms+eps) 使均方为 ms/(ms+eps)，与 1 的差约 eps；eps=1e-5 故 atol 取 1e-4
    np.testing.assert_allclose((y.data**2).mean(axis=-1), 1.0, atol=1e-4)
    y.sum().backward()
    assert np.any(x.grad != 0), "RMSNorm 反向应有非零梯度"


def test_rope_rotate_half_is_orthogonal():
    rng = np.random.default_rng(1)
    data = rng.normal(size=(2, 4, 8))
    x = engine.Tensor(data.copy())
    once = modern.rope_rotate_half(x)
    twice = modern.rope_rotate_half(once)
    np.testing.assert_allclose(twice.data, -x.data, atol=1e-10)
    np.testing.assert_allclose((once.data**2).sum(-1), (x.data**2).sum(-1), atol=1e-10)


def test_apply_rope_identity_when_cos_one_sin_zero():
    rng = np.random.default_rng(2)
    q = engine.Tensor(rng.normal(size=(1, 2, 3, 8)))
    k = engine.Tensor(rng.normal(size=(1, 2, 3, 8)))
    cos = np.ones((3, 8))
    sin = np.zeros((3, 8))
    qr, kr = modern.apply_rope(q, k, cos, sin)
    np.testing.assert_allclose(qr.data, q.data)
    np.testing.assert_allclose(kr.data, k.data)


def test_rope_cos_sin_shape():
    cos, sin = modern.rope_cos_sin(5, 8)
    assert cos.shape == (5, 8) and sin.shape == (5, 8)


def test_swiglu_matches_manual_silu_gate():
    rng = np.random.default_rng(3)
    xd = rng.normal(size=(4, 6))
    gd = rng.normal(size=(4, 6))
    got = modern.swiglu(engine.Tensor(xd.copy()), engine.Tensor(gd.copy()))
    silu = xd / (1.0 + np.exp(-xd))
    np.testing.assert_allclose(got.data, silu * gd, atol=1e-10)


def test_gqa_shape_and_gradient():
    rng = np.random.default_rng(4)
    B, Hq, Hkv, T, d = 1, 4, 2, 5, 8
    q = engine.Tensor(rng.normal(size=(B, Hq, T, d)))
    k = engine.Tensor(rng.normal(size=(B, Hkv, T, d)))
    v = engine.Tensor(rng.normal(size=(B, Hkv, T, d)))
    attn = modern.GroupedQueryAttention(n_q_head=Hq, n_kv_head=Hkv)
    out = attn(q, k, v)
    assert out.shape == (B, Hq, T, d)
    out.sum().backward()
    assert np.any(q.grad != 0)


# ---------------------------------------------------------------- 讲义侧同步


def test_lesson11_exists_and_declares_extension_not_mainline():
    text = _read(DOCS / LESSON)
    assert "RMSNorm" in text and "RoPE" in text and "SwiGLU" in text and "GQA" in text
    assert "延伸实现" in text, "讲义必须声明这些是延伸实现"
    assert "主线" in text and "未采用" in text, "讲义必须声明主线未采用这些变体"
    assert "LayerNorm" in text and "GELU" in text, "讲义必须交代主线真实用的是什么"


@pytest.mark.parametrize(
    "snippet",
    [
        "def rmsnorm(x, weight, eps=1e-5):",
        "def rope_rotate_half(x):",
        "def apply_rope(q, k, cos, sin):",
        "def swiglu(x, gate):",
        "class GroupedQueryAttention(Module):",
    ],
)
def test_lesson11_python_blocks_match_code(snippet):
    blocks = _fenced_python(_read(DOCS / LESSON))
    assert any(snippet in block for block in blocks), (
        f"11-现代LLM组件.md 未找到与 minigrad/modern.py 一致的代码块：{snippet}"
    )


@pytest.mark.parametrize(
    "path",
    [
        LAB / "README.md",
        DOCS / "README.md",
        DOCS / "00-学习路线.md",
        SITE / "_index.md",
    ],
)
def test_indexes_navigate_to_lesson11(path):
    text = _read(path)
    # 站点索引遵循 Hugo 小写 slug 约定（如 11-现代llm组件/），讲义正文用原文大小写
    assert "11-现代llm组件" in text.lower(), f"{path}: 未收录第 11 讲现代组件"


def test_lesson11_present_in_all_lesson_tables():
    for path in (DOCS / "README.md", DOCS / "00-学习路线.md"):
        text = _read(path)
        assert "11-现代LLM组件.md" in text, f"{path}: 讲义表格未列 11-现代LLM组件.md"
