<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# LLM 实验 · llm-lab

从零开始、动手搞懂大模型训练。不堆术语，而是**亲手把一个 GPT 从零造出来、训练起来、再优化**，全程配可运行代码。

## 两条代码轨

| 轨道 | 目录 | 依赖 | 定位 |
| --- | --- | --- | --- |
| **原理轨** | `llm-lab/minigrad` | 只需 `numpy` | 纯手写自动微分 + GPT，任何环境都能跑。看懂每一行就看懂了反向传播、注意力与训练循环。 |
| **实战轨** | `llm-lab/torchgpt` | 需要 `torch` | 用 PyTorch 复刻 nanoGPT，覆盖 AMP、梯度累积、LoRA、DPO、困惑度评估等工程手段。 |

两轨结构刻意对齐（同样的 Pre-LN、因果注意力、4x MLP）：先在原理轨搞懂"为什么"，再去实战轨看"工程上怎么做"。

依赖下限以 `llm-lab/requirements.txt` 与 `llm-lab/requirements-torch.txt` 为准：原理轨 `requirements.txt` 声明 `numpy>=2.5.5`、`pytest>=9.2.0`；实战轨 `requirements-torch.txt` 在此基础上要求 `torch>=2.16.0`。

## 讲义目录

讲义编号 00–11，共 **12 篇**：00 是学习路线，01–11 是 11 篇正文。

| # | 讲义 | 关键词 |
| --- | --- | --- |
| 00 | [学习路线图](00-学习路线.md) | 环境准备 / 两轨对照 / 建议顺序 |
| 01 | [分词与词表](01-分词与词表.md) | 字符级 / BPE / 中文分词 |
| 02 | [嵌入与位置编码](02-嵌入与位置编码.md) | token 嵌入 / 可学习绝对位置编码 / RoPE（仅 `minigrad/modern.py` 延伸实现，主线未采用）/ 权重共享 |
| 03 | [自注意力机制](03-自注意力机制.md) | QKV / 缩放点积 / 因果 mask / 多头 |
| 04 | [Transformer 结构](04-Transformer结构.md) | 残差 / Pre-LN / MLP / 参数量 |
| 05 | [预训练与训练循环](05-预训练与训练循环.md) | autograd / 交叉熵 / AdamW / 学习率调度 |
| 06 | [规模化训练](06-规模化训练.md) | 混合精度 / 梯度累积 / DDP / FSDP / ZeRO |
| 07 | [微调 SFT·LoRA·QLoRA](07-微调-SFT-LoRA-QLoRA.md) | 指令微调 / 低秩适配 / 4bit |
| 08 | [对齐 RLHF·PPO·DPO](08-对齐-RLHF-PPO-DPO.md) | 偏好对齐 / 奖励模型 / 直接偏好优化 |
| 09 | [评估](09-评估.md) | 困惑度 / 基准 / 采样策略 |
| 10 | [推理优化](10-推理优化.md) | KV cache / 量化 / 投机解码 |
| 11 | [现代 LLM 组件](11-现代LLM组件.md) | RMSNorm / RoPE / SwiGLU / GQA（延伸实现，主线未采用） |

!!! tip "先读第 00 篇"
    讲义按顺序编排，每篇都依赖前一篇的结论。第一次读请从 [学习路线图](00-学习路线.md) 开始，那里有环境安装与练习安排。
