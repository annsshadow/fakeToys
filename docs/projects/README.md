# 项目文档索引

五个项目的**已发布文档源**目录。Hugo 站点通过 `docs/site/hugo.yaml` 的 `module.mounts` 直接挂载这些目录，不复制文件；本索引只回答「有哪些文件、分别讲什么、从哪进」。项目按站点总览顺序排列，**PhotoMosaic 第一**。

> **计数口径（2027-01-03 按实际文件清点）**：文档数 = `docs/projects/<项目>/` 下已发布的 `.md` 文件数，**含各项目 `README.md` 总览页**；不含本索引 `docs/projects/README.md`。五项目合计 **56 篇**（PhotoMosaic 3 + OA4Rust 11 + 来一炮 16 + Augmentor 13 + LLM 实验 13）。

| 项目 | 目录 | 站点路径 | 文档数 |
| --- | --- | --- | --- |
| PhotoMosaic | [photomosaic/](photomosaic/) | `/photomosaic/` | 3 |
| OA4Rust | [oa4rust/](oa4rust/) | `/oa4rust/` | 11 |
| 来一炮 | [laiyipao/](laiyipao/) | `/laiyipao/` | 16 |
| Augmentor | [augmentor/](augmentor/) | `/augmentor/` | 13 |
| LLM 实验 | [llm-lab/](llm-lab/) | `/llm-lab/` | 13 |

> 目录里可能还有开发过程留下的运行时日志等非文档文件；它们不进入站点，也不属于文档集。文档站本身的说明见 [docs/README.md](../README.md)。

## PhotoMosaic · photomosaic

入口：[photomosaic/README.md](photomosaic/README.md)（文档总览：纯本机 Android 照片拼贴应用，v0.0.1）。

| 文件 | 标题 |
| --- | --- |
| [01-架构与实现.md](photomosaic/01-架构与实现.md) | 01 · 架构与实现 |
| [02-使用与验证.md](photomosaic/02-使用与验证.md) | 02 · 使用与验证 |

## OA4Rust · oa4rust

入口：[oa4rust/README.md](oa4rust/README.md)（项目文档）。

| 文件 | 标题 |
| --- | --- |
| [01-架构.md](oa4rust/01-架构.md) | 01 · 项目定位与整体架构 |
| [02-模块.md](oa4rust/02-模块.md) | 02 · 模块划分与核心功能 |
| [03-数据与API.md](oa4rust/03-数据与API.md) | 03 · 关键数据结构与接口说明 |
| [04-流程.md](oa4rust/04-流程.md) | 04 · 主要业务流程 |
| [05-环境.md](oa4rust/05-环境.md) | 05 · 环境依赖与配置 |
| [06-安装与运行.md](oa4rust/06-安装与运行.md) | 06 · 安装与运行方式 |
| [07-示例.md](oa4rust/07-示例.md) | 07 · 典型使用示例 |
| [08-常见问题.md](oa4rust/08-常见问题.md) | 08 · 常见问题与注意事项 |
| [09-维护.md](oa4rust/09-维护.md) | 09 · 后续维护与更新约定 |
| [10-进度.md](oa4rust/10-进度.md) | 10 · 进展快照 |

## 来一炮 · laiyipao

入口：[laiyipao/README.md](laiyipao/README.md)（文档总览）。

| 文件 | 标题 |
| --- | --- |
| [01-游戏设计.md](laiyipao/01-游戏设计.md) | 01 · 游戏设计 |
| [02-实现内容与验证.md](laiyipao/02-实现内容与验证.md) | 02 · 已实现内容与验证状态 |
| [03-工程约束.md](laiyipao/03-工程约束.md) | 03 · 关键工程约束 |
| [04-决策记录.md](laiyipao/04-决策记录.md) | 04 · 决策记录 |
| [05-已知限制.md](laiyipao/05-已知限制.md) | 05 · 已知边界 |
| [06-运维手册.md](laiyipao/06-运维手册.md) | 06 · 运维手册 |
| [07-系统架构.md](laiyipao/07-系统架构.md) | 07 · 系统架构与端间交互 |
| [08-服务端.md](laiyipao/08-服务端.md) | 08 · 服务端 |
| [09-H5端.md](laiyipao/09-H5端.md) | 09 · H5 端 |
| [10-运营后台.md](laiyipao/10-运营后台.md) | 10 · 运营后台 |
| [11-API参考.md](laiyipao/11-API参考.md) | 11 · API 参考 |
| [12-数据模型.md](laiyipao/12-数据模型.md) | 12 · 数据模型 |
| [13-部署指南.md](laiyipao/13-部署指南.md) | 13 · 部署指南 |
| [14-契约.md](laiyipao/14-契约.md) | 14 · 契约 |
| [15-升级进度.md](laiyipao/15-升级进度.md) | 15 · 升级进度与续接指南 |

逐轮审计/基线报告留在 `docs/work/laiyipao/`，不发布。

## Augmentor · augmentor

入口：[augmentor/README.md](augmentor/README.md)（企业级 AI 训练数据平台 — 使用指南）。

| 文件 | 标题 |
| --- | --- |
| [01-概览.md](augmentor/01-概览.md) | 01 · 平台定位与术语 |
| [02-架构.md](augmentor/02-架构.md) | 02 · 架构说明 |
| [03-API文档.md](augmentor/03-API文档.md) | 03 · API 文档 |
| [04-SDK速查.md](augmentor/04-SDK速查.md) | 04 · SDK 速查 |
| [05-服务端.md](augmentor/05-服务端.md) | 05 · 服务端 |
| [06-Web客户端.md](augmentor/06-Web客户端.md) | 06 · Web 客户端 |
| [07-CLI.md](augmentor/07-CLI.md) | 07 · CLI |
| [08-数据流与交互.md](augmentor/08-数据流与交互.md) | 08 · 数据流与交互 |
| [09-使用示例.md](augmentor/09-使用示例.md) | 09 · 使用示例 |
| [10-部署指南.md](augmentor/10-部署指南.md) | 10 · 部署指南 |
| [11-部署运维观察.md](augmentor/11-部署运维观察.md) | 11 · 部署运维观察 |
| [12-常见问题.md](augmentor/12-常见问题.md) | 12 · 常见问题 |

## LLM 实验 · llm-lab

入口：[llm-lab/README.md](llm-lab/README.md)。这是学习资料：从零实现并训练一个 GPT，分「原理轨 minigrad（纯 NumPy）」与「实战轨 torchgpt（PyTorch）」两条代码轨。

| 文件 | 标题 |
| --- | --- |
| [00-学习路线.md](llm-lab/00-学习路线.md) | 00 · 学习路线图 |
| [01-分词与词表.md](llm-lab/01-分词与词表.md) | 01 · 分词与词表 |
| [02-嵌入与位置编码.md](llm-lab/02-嵌入与位置编码.md) | 02 · 嵌入与位置编码 |
| [03-自注意力机制.md](llm-lab/03-自注意力机制.md) | 03 · 自注意力机制 |
| [04-Transformer结构.md](llm-lab/04-Transformer结构.md) | 04 · Transformer 结构：从一个 Block 到完整 GPT |
| [05-预训练与训练循环.md](llm-lab/05-预训练与训练循环.md) | 05 · 预训练与训练循环：从语言建模目标到一行 `backward()` |
| [06-规模化训练.md](llm-lab/06-规模化训练.md) | 06 · 规模化训练：从单卡到集群 |
| [07-微调-SFT-LoRA-QLoRA.md](llm-lab/07-微调-SFT-LoRA-QLoRA.md) | 07 微调：SFT、LoRA 与 QLoRA |
| [08-对齐-RLHF-PPO-DPO.md](llm-lab/08-对齐-RLHF-PPO-DPO.md) | 08 对齐：RLHF、PPO 与 DPO |
| [09-评估.md](llm-lab/09-评估.md) | 09 评估：从困惑度到下游基准与生成质量 |
| [10-推理优化.md](llm-lab/10-推理优化.md) | 10 推理优化：KV cache、量化、投机解码与批处理 |
| [11-现代LLM组件.md](llm-lab/11-现代LLM组件.md) | 11 · 现代 LLM 组件（延伸实现） |
