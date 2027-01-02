<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# 11 · 现代 LLM 组件（延伸实现）

> 主线 `minigrad/nn.py` 用的是 LayerNorm + GELU + 标准多头注意力（MHA），**并没有采用** RMSNorm / RoPE / SwiGLU / GQA。本篇把这些现代大模型里常见的变体做成可运行的延伸实现，代码在 `minigrad/modern.py`。

---

## 为什么要单开一篇

先在原理轨把主线吃透，再来看这些变体。这里有两个必须说清楚的事实：

- **主线未采用**：`minigrad/nn.py` 的真实实现是 LayerNorm、GELU 和 4 头标准 MHA（`q/k/v` 三个独立 `Linear`），`torchgpt/model.py` 同构。不要以为项目里已经在用 RoPE 或 RMSNorm。
- **这些是延伸实现**：`minigrad/modern.py` 另起模块，把 RMSNorm、RoPE、SwiGLU、GQA 做成**纯 numpy + `engine.Tensor`** 的教学实现，**不引入 torch 硬依赖**。其中 RMSNorm、SwiGLU 完全由 `engine` 可微算子组合，反向传播自动且完整；RoPE 与 GQA 的当前实现只保证前向数值/形状正确，反向覆盖不完整（实测见文末「局限与未接入项」）。它们和主线是「对照」关系，不是「替换」关系。

下面每个代码块都直接摘自 `minigrad/modern.py`，可以逐字对照源码。

## RMSNorm

Llama / Qwen 系把 LayerNorm 换成 RMSNorm：去掉均值中心化和 beta 平移，只除以均方根再乘一个可学习增益，计算更省。

```python
def rmsnorm(x, weight, eps=1e-5):
    ms = (x * x).mean(axis=-1, keepdims=True)
    inv = (ms + eps) ** -0.5
    return x * inv * weight
```

它和 `engine.layernorm` 的区别只有「减不减均值 / 有没有 beta」，但因为一切建立在 `engine.Tensor` 上，反向传播依旧自动得到。

## RoPE（旋转位置编码）

主线用的是**可学习绝对位置编码**（`nn.GPT` 里的 `self.wpe`）。RoPE 是另一种思路：不把位置编码**加**到嵌入上，而是按位置**旋转** Q/K，让注意力分数天然携带相对位置信息。

先把最后一维两两成对旋转 90°：

```python
def rope_rotate_half(x):
    shape = x.shape
    even = x.data.reshape(*shape[:-1], shape[-1] // 2, 2)
    rot = np.stack([-even[..., 1], even[..., 0]], axis=-1)
    return Tensor(rot.reshape(shape))
```

旋转 90° 两次等于取负（`R(90°)² = -I`），这也是它在实现上正确的直观检查。频率表和 Transformer 原版正弦位置编码同构：

```python
def rope_cos_sin(seq_len, dim, base=10000.0):
    positions = np.arange(seq_len)[:, None]
    i = np.arange(dim // 2)[None, :]
    inv_freq = 1.0 / base ** (2 * i / dim)
    angles = positions * inv_freq
    cos = np.repeat(np.cos(angles), 2, axis=-1)
    sin = np.repeat(np.sin(angles), 2, axis=-1)
    return cos, sin
```

把旋转施加到 Q/K 的末尾头内维：

```python
def apply_rope(q, k, cos, sin):
    cos_t = Tensor(cos[None, None, :, :])
    sin_t = Tensor(sin[None, None, :, :])
    q_rot = q * cos_t + rope_rotate_half(q) * sin_t
    k_rot = k * cos_t + rope_rotate_half(k) * sin_t
    return q_rot, k_rot
```

> 注意：这里的 RoPE 是**延伸实现**，主线的 `GPT.forward` 仍然走 `self.wpe(np.arange(T_past, T_past + T))` 的可学习绝对位置。

## SwiGLU

主线 `nn.MLP` 的中间激活是 `engine.gelu`。Llama / PaLM 系改用 SwiGLU：用 `silu(x)=x·sigmoid(x)` 给另一路逐元素开闸。

```python
def swiglu(x, gate):
    silu = x / (Tensor(np.ones_like(x.data)) + (-x).exp())
    return silu * gate
```

「门控」的直观效果：当 `gate` 接近 0 时整路被关掉，网络可以学到「哪些特征该放行」，比固定激活更灵活。

## GQA（分组查询注意力）

标准 MHA 里每个查询头各配一组 K/V；GQA 让多个查询头**共享**少量 K/V 头（`n_q_head` 必须能被 `n_kv_head` 整除），在真实推理引擎里可大幅省下 KV cache 显存（只需缓存 Hkv 组 K/V）。`Hq == Hkv` 退化为 MHA，`Hkv == 1` 即 MQA。这里 K/V 以 `(B, Hkv, T, d)` 传入，再扩到 Hq 个头：

```python
class GroupedQueryAttention(Module):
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
```

注意它和主线 `CausalSelfAttention` 的分工：主线带因果 mask 与 KV cache，用于自回归生成；这里的 GQA 只演示「分组共享 KV 头」这一件事，没加 mask——想接回生成流程，把分组逻辑并回主线的注意力块即可。

## 局限与未接入项（以当前实现为准）

- **未接入主线**：`minigrad/nn.py` 与 `torchgpt/model.py` 都不导入 `modern.py`；`GPT.forward` 仍使用 `wpe` 可学习绝对位置、LayerNorm、GELU、MHA。
- **RoPE 反向不完整、且只接受偶数头维**：`rope_rotate_half` 用 `np.stack` 从 `x.data` 重建 `Tensor`，没有把结果接回 `x` 的计算图。因此 `apply_rope` 对 q/k 的梯度只来自 `q * cos_t + ...` 的直接项（等于 `cos`），旋转分支的 `sin` 贡献没有回传。实测 `qr.sum()+kr.sum()` 反向后，在 `sin != 0` 的位置解析梯度与中心差分数值梯度不一致（例如 t=1、d=0 处解析值约 0.5403，数值梯度约 1.3818）。它只适合前向演示/数值检查，不能直接用于训练。另外 `rope_rotate_half` 要求最后一维为偶数，奇数维会在 `reshape` 处抛 `ValueError`。
- **GQA 的梯度与显存**：`GroupedQueryAttention.forward` 用 `np.repeat(k.data, ...)`、`np.repeat(v.data, ...)` 重新包成 `Tensor`，切断了 K/V 与计算图的连接——实测 `out.sum().backward()` 后只有 `q.grad` 非零，`k.grad`/`v.grad` 全为 0。同时它把 K/V 物理复制到 Hq 个头，并不真正节省显存，也没有因果 mask 与 KV cache；它演示的是分组共享的数学形状，不能直接替换主线注意力或用于训练 K/V 投影。
- **RMSNorm / SwiGLU**：完全由 `engine.Tensor` 可微算子组合，前向与反向都完整（实测 `rmsnorm` 对输入和 weight、`swiglu` 对输入和 gate 的梯度均非零），但同样未接入主线。

## 小结与对照

| 组件 | 主线 `nn.py` | 延伸 `modern.py` |
| --- | --- | --- |
| 归一化 | LayerNorm（减均值 + beta） | RMSNorm（只除均方根） |
| 位置编码 | 可学习绝对位置 `wpe` | RoPE（旋转 Q/K） |
| FFN 激活 | GELU | SwiGLU（门控） |
| 注意力 | 标准 MHA（每头独立 KV） | GQA（多头共享 KV） |

契约测试 `tests/test_lecture_modern_blocks_c22.py` 会核对上述代码块的关键签名/片段在讲义中存在，并对 RMSNorm、SwiGLU、RoPE 前向与 GQA 输出形状做数值检查；改动实现或讲义任一侧都可能让它变红。但注意它只断言 GQA 的 `q.grad` 非零，并不检查 `k.grad`/`v.grad`，也不校验 RoPE 的完整梯度——见上文「局限与未接入项」。

## 练习

1. 用 `engine.Tensor` 的数值梯度校验，验证 `rmsnorm` 对 `weight` 的梯度是否正确（参考 `tests/test_engine.py` 的中心差分写法）。
2. 断言 `rope_rotate_half(rope_rotate_half(x)) == -x`，理解「旋转两次取负」。
3. 令 `cos=1, sin=0` 传给 `apply_rope`，验证输出与原 Q/K 逐元素相等。
4. 把 `GroupedQueryAttention` 的 `n_kv_head` 设为 `n_q_head`，对比输出是否与标准 MHA 一致。

## 延伸阅读

- Llama（RMSNorm + RoPE + SwiGLU）：<https://arxiv.org/abs/2302.13971>
- GQA（分组查询注意力）：<https://arxiv.org/abs/2305.13245>
- RoPE（旋转位置编码）：<https://arxiv.org/abs/2104.09864>
