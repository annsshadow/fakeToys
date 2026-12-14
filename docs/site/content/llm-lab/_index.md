---
title: LLM 实验 · llm-lab
description: 从零手写 GPT 的讲义与可运行代码说明。
type: docs
weight: 30
no_list: true
---
- [00 · 学习路线图](00-学习路线/) — 环境准备、两轨对照与建议阅读顺序。
- [01 · 分词与词表](01-分词与词表/) — 字符级、BPE 与中文分词。
- [02 · 嵌入与位置编码](02-嵌入与位置编码/) — token 嵌入、可学习绝对位置编码、权重共享；RoPE 仅作未实现的延伸概念。
- [03 · 自注意力机制](03-自注意力机制/) — QKV、因果 mask 与多头注意力。
- [04 · Transformer 结构](04-transformer结构/) — 残差、Pre-Ln 与参数量。
- [05 · 预训练与训练循环](05-预训练与训练循环/) — autograd、交叉熵与 AdamW。
- [06 · 规模化训练](06-规模化训练/) — 混合精度、梯度累积与 FSDP/ZeRO。
- [07 · 微调：SFT、LoRA 与 QLoRA](07-微调-sft-lora-qlora/) — 指令微调与低秩适配。
- [08 · 对齐：RLHF、PPO 与 DPO](08-对齐-rlhf-ppo-dpo/) — 奖励模型与直接偏好优化。
- [09 · 评估](09-评估/) — 困惑度、基准与采样策略。
- [10 · 推理优化](10-推理优化/) — KV cache、量化与投机解码。
- [11 · 现代 LLM 组件](11-现代llm组件/) — RMSNorm、RoPE、SwiGLU 与 GQA（延伸实现，主线未采用）。
{.cards}
