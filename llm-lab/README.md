# 🧠 llm-lab · 从零动手学大模型训练

一个**可运行、可验证、带完整中文讲义**的大模型训练教学项目。目标不是堆术语，而是让你亲手把一个 GPT **从零造出来 → 训练起来 → 再优化**，每个机制都看得见、改得动。

> 学习项目：模型只有几万~几十万参数，为的是"跑得动、看得清"。但它的每个组件（自动微分、注意力、训练循环、LoRA、DPO）和真正的大模型是同构的。

## 两条代码轨

| 轨道 | 目录 | 依赖 | 定位 |
| --- | --- | --- | --- |
| **原理轨 minigrad** | [`minigrad/`](minigrad) | 仅 `numpy` | 纯手写张量级自动微分 + GPT，**任何环境都能跑**。看懂它=看懂反向传播/注意力/训练循环的全部机制。 |
| **实战轨 torchgpt** | [`torchgpt/`](torchgpt) | `torch`（可选） | PyTorch 复刻 nanoGPT，演示工业界真用的东西：AMP 混合精度、梯度累积/裁剪、LoRA、DPO、困惑度评估。未装 torch 时相关测试自动跳过。 |

两轨结构刻意一致（Pre-LN、因果注意力、4x MLP），先在原理轨搞懂"为什么"，再去实战轨看"怎么工程化"。

## 快速开始

```bash
cd llm-lab
pip install -r requirements.txt      # 只需 numpy + pytest

python -m minigrad.train             # 训练字符级 GPT：loss ~4.1 → ~0.25（末步 train 实测约 0.252），并生成文本
pytest tests/ -q                     # Python 3.12.10 + torch 2.14.1+cpu 实测 172 passed；未装 torch 时实战轨用例自动跳过

python -m minigrad.visualize         # 训练一个小模型并生成注意力热力图 data/attention_demo.html
python -m experiments.scaling_law    # 尺度实验：S/M/L 三档模型的参数量 vs loss，输出 CSV
```

想上 PyTorch 实战轨：

```bash
pip install -r requirements-torch.txt   # 版本按 https://pytorch.org 选
pytest tests                             # 装 torch 后全量 172 passed, 0 skipped
python -m torchgpt.main train --data data/tiny_corpus.txt --steps 500
python -m torchgpt.main sample --ckpt checkpoints/ckpt.pt --prompt "The " --tokens 200
```

> **Python 版本**：无需降级。Python 3.14 可直接 `pip install torch`（自 torch 2.14 起提供 cp314 轮子）；本仓库已在 **Python 3.12.10 + torch 2.14.1+cpu** 上实测 **172/172 全绿**并跑通 CLI；老版本 Python（3.10–3.13）对应更早的 torch 也兼容（代码 AMP API 下限为 torch 2.4）。

## 目录结构

```
llm-lab/
├── minigrad/            # 原理轨（纯 NumPy）
│   ├── engine.py        #   张量级 autograd 引擎（反向传播地基）
│   ├── nn.py            #   Linear/Embedding/LayerNorm/注意力/Block/GPT（注意力支持 KV cache）
│   ├── optim.py         #   SGD / AdamW
│   ├── tokenizer.py     #   字符级 + BPE 分词器
│   ├── data.py          #   批次采样
│   ├── train.py         #   完整训练循环（char/bpe 分词、checkpoint、训练统计）
│   ├── sample.py        #   自回归生成：朴素版 + KV cache 版（逐 logit 等价）
│   ├── checkpoint.py    #   模型保存/恢复（参数+配置+词表打包 npz）
│   └── visualize.py     #   注意力热力图 → 独立 HTML（零依赖）
├── torchgpt/            # 实战轨（PyTorch）
│   ├── model.py         #   nanoGPT 风格 GPT（FlashAttention 快路径）
│   ├── train.py         #   AMP + 梯度累积 + 裁剪 + 余弦 LR + checkpoint
│   ├── lora.py          #   LoRA 低秩微调
│   ├── dpo.py           #   DPO 偏好对齐
│   ├── eval.py          #   困惑度评估
│   ├── sample.py / data.py / config.py
│   └── main.py          #   CLI：python -m torchgpt.main train|sample
├── experiments/
│   └── scaling_law.py   #   玩具版尺度实验：模型大小 vs loss
├── data/tiny_corpus.txt # 内置小语料
└── tests/               # 梯度校验 + 单元 + KV cache 等价性 + 端到端冒烟
```

## 课程讲义

讲义已汇总到仓库根 `docs/projects/llm-lab/`（2026-10-14 从本项目的 `docs/` 迁出），
**在线浏览：<https://annsshadow.github.io/fakeToys/llm-lab/00-学习路线/>**。
从 [`docs/projects/llm-lab/00-学习路线.md`](https://annsshadow.github.io/fakeToys/llm-lab/00-学习路线/) 开始，按顺序读讲义 + 读对应代码 + 做练习：

| # | 讲义 | 关键词 |
| --- | --- | --- |
| 01 | [分词与词表](https://annsshadow.github.io/fakeToys/llm-lab/01-分词与词表/) | 字符级 / BPE / 中文分词 |
| 02 | [嵌入与位置编码](https://annsshadow.github.io/fakeToys/llm-lab/02-嵌入与位置编码/) | token 嵌入 / 可学习绝对位置编码 / RoPE（未实现的延伸概念） |
| 03 | [自注意力机制](https://annsshadow.github.io/fakeToys/llm-lab/03-自注意力机制/) | QKV / 缩放点积 / 因果 mask / 多头 |
| 04 | [Transformer 结构](https://annsshadow.github.io/fakeToys/llm-lab/04-Transformer结构/) | 残差 / Pre-LN / MLP / 参数量 |
| 05 | [预训练与训练循环](https://annsshadow.github.io/fakeToys/llm-lab/05-预训练与训练循环/) | autograd / 交叉熵 / AdamW / 过拟合 |
| 06 | [规模化训练](https://annsshadow.github.io/fakeToys/llm-lab/06-规模化训练/) | 混合精度 / 梯度累积 / DDP / FSDP / ZeRO |
| 07 | [微调 SFT·LoRA·QLoRA](https://annsshadow.github.io/fakeToys/llm-lab/07-微调-SFT-LoRA-QLoRA/) | 指令微调 / 低秩适配 / 4bit |
| 08 | [对齐 RLHF·PPO·DPO](https://annsshadow.github.io/fakeToys/llm-lab/08-对齐-RLHF-PPO-DPO/) | 偏好对齐 / 奖励模型 / DPO |
| 09 | [评估](https://annsshadow.github.io/fakeToys/llm-lab/09-评估/) | 困惑度 / 基准 / 采样策略 |
| 10 | [推理优化](https://annsshadow.github.io/fakeToys/llm-lab/10-推理优化/) | KV cache / 量化 / 投机解码 |
| 11 | [现代 LLM 组件](https://annsshadow.github.io/fakeToys/llm-lab/11-现代LLM组件/) | RMSNorm / RoPE / SwiGLU / GQA（延伸实现，主线未采用） |

## 设计原则

- **可验证**：`tests/test_engine.py` 用中心差分对每个算子做数值梯度校验——引擎正确性有据可查，不是"看起来对"。`tests/test_kvcache.py` 验证 KV cache 增量前向与整段前向逐 logit 一致。
- **原理优先**：所有网络层都建立在自己手写的 autograd 之上，复杂函数（LayerNorm、注意力）的反向传播是"免费"的，这正是自动微分的威力。
- **两轨印证**：手写版讲清机制，PyTorch 版讲清工程，差异处（如权重共享、FlashAttention、KV cache）在讲义里专门点出。
- **看得见**：`minigrad/visualize.py` 把注意力权重画成零依赖的 HTML 热力图；`experiments/scaling_law.py` 让你亲手跑一次"模型越大 loss 越低、小语料上大模型先过拟合"的尺度实验。

## 许可证

AGPL-3.0-or-later，随 fakeToys 仓库整体协议。
