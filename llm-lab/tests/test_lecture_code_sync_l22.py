# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""C22 契约：llm-lab 讲义与真实实现逐条同步。

任何一侧漂移都应让本测试变红：

* 代码侧事实：``GPT.forward`` 的 ``caches`` / ``T_past`` 接续、
  ``CausalSelfAttention`` 的预分配缓冲、``generate`` 窗口内自动走缓存，
  以及 torchgpt 轨的 ``kv_caches`` / ``pos_offset``；
* 讲义侧：代码块与索引关键词必须反映上述事实；RoPE 只能作为
  「本项目未实现的延伸概念」出现，不能冒充已实现特性。
"""

import re
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
LAB = ROOT / "llm-lab"
DOCS = ROOT / "docs" / "projects" / "llm-lab"
SITE = ROOT / "docs" / "site" / "content" / "llm-lab"


def _read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def _fenced_python(text: str) -> list[str]:
    return re.findall(r"```python\n(.*?)```", text, flags=re.S)


# --- 代码侧事实：先锁定「真值」再校验讲义 ---------------------------------


def test_code_fact_minigrad_gpt_forward_continues_positions():
    src = _read(LAB / "minigrad" / "nn.py")
    assert "def forward(self, idx, caches=None):" in src
    assert 'T_past = caches[0]["k"].shape[2]' in src
    assert "self.wpe(np.arange(T_past, T_past + T))" in src
    assert "x = block(x, caches[i] if caches is not None else None)" in src


def test_code_fact_minigrad_cache_uses_preallocated_buffer():
    src = _read(LAB / "minigrad" / "nn.py")
    assert "k_buf" in src and "v_buf" in src
    assert "buf[:, :, past:need] = new.data" in src


def test_code_fact_minigrad_generate_auto_delegates_to_cache():
    src = _read(LAB / "minigrad" / "sample.py")
    assert "def generate_cached(" in src
    assert "return generate_cached(model, ids, max_new_tokens, temperature, top_k, rng)" in src


def test_code_fact_torchgpt_forward_and_generate_use_cache():
    src = _read(LAB / "torchgpt" / "model.py")
    assert "def forward(self, idx, targets=None, kv_caches=None, pos_offset=0):" in src
    assert "torch.arange(pos_offset, pos_offset + T" in src
    assert "kv_caches=caches, pos_offset=pos_offset" in src


# --- 讲义侧同步 -------------------------------------------------------------


@pytest.mark.parametrize("name", ["02-嵌入与位置编码.md", "04-Transformer结构.md"])
def test_minigrad_forward_snippet_matches_code(name: str):
    blocks = _fenced_python(_read(DOCS / name))
    assert any(
        "def forward(self, idx, caches=None):" in block
        and "T_past" in block
        and "self.wpe(np.arange(T_past, T_past + T))" in block
        for block in blocks
    ), f"{name}: 未找到与 minigrad/nn.py:211-226 一致的 GPT.forward 代码块"


def test_torchgpt_forward_snippet_matches_code():
    blocks = _fenced_python(_read(DOCS / "04-Transformer结构.md"))
    assert any(
        "def forward(self, idx, targets=None, kv_caches=None, pos_offset=0):" in block
        and "torch.arange(pos_offset, pos_offset + T" in block
        for block in blocks
    ), "04-Transformer结构.md: 未找到与 torchgpt/model.py:142-156 一致的 forward 代码块"


@pytest.mark.parametrize("name", ["02-嵌入与位置编码.md", "04-Transformer结构.md"])
def test_lessons_have_no_stale_arange_t_snippet(name: str):
    text = _read(DOCS / name)
    assert "self.wpe(np.arange(T))" not in text, (
        f"{name}: 仍有过时的 arange(T) 写法；缓存解码必须按 T_past 接续"
    )


@pytest.mark.parametrize(
    "path",
    [
        DOCS / "README.md",
        DOCS / "00-学习路线.md",
        SITE / "_index.md",
        LAB / "README.md",
    ],
)
def test_index_keywords_do_not_claim_rope_is_implemented(path: Path):
    lines = [ln for ln in _read(path).splitlines() if "嵌入与位置编码" in ln]
    assert lines, f"{path}: 找不到位置编码讲义条目"
    for line in lines:
        assert "可学习绝对位置编码" in line, f"{path}: 必须点明真实实现是可学习绝对位置编码"
        if "RoPE" in line:
            assert any(mark in line for mark in ("未实现", "延伸", "概念")), (
                f"{path}: RoPE 只能标注为未实现/延伸概念，不能与已实现特性并列"
            )


def test_lesson02_keeps_rope_as_unimplemented_extension():
    text = _read(DOCS / "02-嵌入与位置编码.md")
    assert "## 延伸：其他位置编码方案（本项目未实现）" in text
    assert "### RoPE（旋转位置编码）" in text
    assert "本项目用的是**可学习绝对位置编码**" in text


def test_lesson10_describes_both_generate_paths_as_cached():
    text = _read(DOCS / "10-推理优化.md")
    for stale in (
        "都是**没有 KV cache 的朴素版**",
        "**刻意保持朴素版**",
        "把新算出的 K/V `np.concatenate` 追加进缓存",
    ):
        assert stale not in text, f"10-推理优化.md 仍含过时表述：{stale}"
    assert "自动走 KV cache" in text
    assert "回退朴素滑窗" in text
    assert "预分配" in text


def test_llmlab_readme_points_to_existing_lecture_dir():
    text = _read(LAB / "README.md")
    assert "`docs/llm-lab/`" not in text, "llm-lab/README.md 仍指向不存在的 docs/llm-lab/"
    assert "`docs/projects/llm-lab/`" in text
    assert (DOCS / "00-学习路线.md").is_file()
