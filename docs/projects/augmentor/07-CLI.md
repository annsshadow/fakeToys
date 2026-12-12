# 07 · CLI

> **现量复核**：依据 `augmentor/cli.py`（分发、37 个规范命令）、`augmentor/cli/commands/`（按领域分组）、`augmentor/cli/parser.py`（`build_parser`）。端点无关的 CLI 口径；REST 清单见 [03-API文档.md](03-API文档.md)。

## 1. 结构

`augmentor/cli.py` 只负责 stdio 加固、参数解析、查分发表、统一异常处理；命令实现在 `augmentor/cli/commands/<组>.py`，新增命令只需加 `run_xxx(args, config)` 并登记。共 **37 个子命令，分 9 组**：

`profiling / pipeline / quality / export / analysis / data_ops / version / security / ops`

## 2. 3.0 破坏性变更

- 8 个旧命令名（`export-enhanced` / `analyze-data` 等）连同 argparse alias 一并移除，传旧名直接被拒。
- `--enhanced` 开关移除；同一能力已合并为单一实现（见 `augmentor/cli/parser.py` 模块 docstring）。

## 3. 调用形态

```bash
python -m augmentor.cli --help              # 列出 9 组、37 子命令
python -m augmentor.cli <command> --config config.yaml
```

配置由 `augmentor/load_config` 读取；坏配置（如 `web.port: 99999`）统一转成「错误: …」+ 退出码 1，不抛裸 traceback。

## 4. 与 REST / SDK 的关系

CLI 与 SDK、REST 共用同一 `AugmentorPipeline` 能力层，行为一致。导出格式 13 种、模型后端 5 类、数据白名单规则与 REST 完全相同；对应权威分别在 [03-API文档.md](03-API文档.md)、[12-常见问题.md](12-常见问题.md) 与 [10-部署指南.md](10-部署指南.md)。
