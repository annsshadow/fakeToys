# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""minigrad.modern —— 现代 LLM 常见组件的「延伸实现」。

主线 ``minigrad/nn.py`` 用的是 LayerNorm + GELU + 标准多头注意力（MHA），
这里单独实现四个常见变体，作为讲义 ``docs/projects/llm-lab/11-现代LLM组件.md``
的可运行对照：

* RMSNorm（Llama 系）  —— 去掉均值中心化，只除以均方根；
* RoPE（旋转位置编码）—— 用旋转把相对位置编码进 Q/K；
* SwiGLU（PaLM/Llama 系）—— 用逐元素门控替代 GELU；
* GQA（分组查询注意力）—— 多个查询头共享少量 KV 头，省显存。

它们全部建立在 ``engine.Tensor`` 的基础算子之上，因此和主线一样自动反向传播；
**不引入 torch 硬依赖**，纯 numpy 即可运行。这里刻意不改动主线 ``nn.py``：
变体是「看得见、改得动」的教学延伸，不是对主线实现的替换。
"""

from __future__ import annotations

import numpy as np

from . import engine
from .engine import Tensor
from .nn import Module


def rmsnorm(x, weight, eps=1e-5):
    """RMSNorm：沿最后一维除以均方根再乘可学习增益（不含均值/偏置）。

    与 ``engine.layernorm`` 的区别：不做均值中心化，也没有 beta 平移，
    因此计算更省，且被 Llama / Qwen 等广泛采用。
    """
    ms = (x * x).mean(axis=-1, keepdims=True)
    inv = (ms + eps) ** -0.5
    return x * inv * weight


def rope_rotate_half(x):
    """把最后一维两两成对 (x1, x2) 旋转 90°：返回 (-x2, x1)。"""
    shape = x.shape
    even = x.data.reshape(*shape[:-1], shape[-1] // 2, 2)
    rot = np.stack([-even[..., 1], even[..., 0]], axis=-1)
    return Tensor(rot.reshape(shape))


def rope_cos_sin(seq_len, dim, base=10000.0):
    """生成 RoPE 的 (cos, sin)，形状均为 ``(seq_len, dim)``。

    频率 ``1 / base**(2i/dim)`` 与 Transformer 原版正弦位置编码同构，
    但这里产出的表用来**旋转** Q/K，而不是加到嵌入上。
    """
    positions = np.arange(seq_len)[:, None]
    i = np.arange(dim // 2)[None, :]
    inv_freq = 1.0 / base ** (2 * i / dim)
    angles = positions * inv_freq
    cos = np.repeat(np.cos(angles), 2, axis=-1)
    sin = np.repeat(np.sin(angles), 2, axis=-1)
    return cos, sin


def apply_rope(q, k, cos, sin):
    """把 RoPE 旋转施加到 q/k 的末尾两维（头内维）。

    ``q/k`` 形状 ``(B, H, T, d)``；``cos/sin`` 形状 ``(T, d)``。
    """
    cos_t = Tensor(cos[None, None, :, :])
    sin_t = Tensor(sin[None, None, :, :])
    q_rot = q * cos_t + rope_rotate_half(q) * sin_t
    k_rot = k * cos_t + rope_rotate_half(k) * sin_t
    return q_rot, k_rot


def swiglu(x, gate):
    """SwiGLU 前馈：``silu(x) * gate``，其中 ``silu(x)=x/(1+exp(-x))``。

    主线 ``nn.MLP`` 用 ``gelu``；这里用逐元素门控替代，是 Llama 系 FFN 标配。
    """
    silu = x / (Tensor(np.ones_like(x.data)) + (-x).exp())
    return silu * gate


class GroupedQueryAttention(Module):
    """分组查询注意力（GQA）：Hq 个查询头共享 Hkv 组 K/V 头（Hq % Hkv == 0）。

    标准 MHA 是 Hq == Hkv 的特例；MQA 是 Hkv == 1 的特例。
    这里为突出「分组」语义，K/V 直接以 ``(B, Hkv, T, d)`` 传入，
    通过 ``np.repeat`` 扩到 Hq 个头后走与主线一致的缩放点积注意力。
    """

    def __init__(self, n_q_head, n_kv_head):
        assert n_q_head % n_kv_head == 0, "n_q_head 必须能被 n_kv_head 整除"
        self.n_q_head = n_q_head
        self.n_kv_head = n_kv_head
        self.group = n_q_head // n_kv_head

    def forward(self, q, k, v):
        B, _, T, d = q.shape
        k_rep = Tensor(np.repeat(k.data, self.group, axis=1))
        v_rep = Tensor(np.repeat(v.data, self.group, axis=1))
        scale = (q @ k_rep.transpose((0, 1, 3, 2))) * (1.0 / np.sqrt(d))
        attn = engine.softmax(scale, axis=-1)
        y = attn @ v_rep
        return y
