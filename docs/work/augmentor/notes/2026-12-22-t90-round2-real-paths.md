# t90 · augmentor 第二轮真实路径盘点（Web/API/CLI/后端）

日期：2026-12-22 · 执行人：augmentor-dev · 范围：仅 `augmentor/`

## 方法与环境

- Web：Playwright 1.65.2 驱动本机 Chrome 打开 `http://127.0.0.1:3000`（Vite，代理到真实 API `http://127.0.0.1:8000`），逐个路由走查并做真实上传/转换/导出操作。
- API/后端：真实服务 :8000（pid 34520）；另起一套隔离沙箱 :8011（`AUGMENTOR_DATA_ROOTS` 指向临时目录，配置里 `models.default=stub`、`base_url=http://127.0.0.1:9099/v1`），配一个可计数、可延时、可返回 500/畸形响应的 stub 模型服务 :9099。
- CLI：在 `augmentor/` 下用真实命令跑 `stats/validate/convert/preview/augment`，并用 `CTRL_BREAK` 验证中断。
- 隐私目录（身份证/选房等）未读取；`data/` 下的临时产物在测试后已清理。

## 本轮修复（RED → GREEN）

**CLI 共用加载器不认 `.jsonl`**：`augmentor/cli/io.py:27` 的 `_load_items` 只做 `json.load`，而同一个 `--input` 参数在 `convert` / `augment` 与 Web 上传里都吃 `.jsonl`；preview / quality / export / profiling 等 8 个命令组因此对 `.jsonl` 直接报 `Extra data`。

- 修复：按扩展名分流（`.jsonl` 不区分大小写走逐行解析，跳过空行，坏行抛带行号的 `ValueError`），`.json` 行为不变。
- 新增 `tests/unit/test_cli_io_jsonl_t90.py`（逐行读取、空行、坏行行号、.json 回归）与 `tests/integration/test_cli_jsonl_input_t90.py`（`preview --input x.jsonl` 端到端）。
- 证据：修复前 4 failed / 1 passed；修复后 5 passed。受影响 CLI 既有测试（core/data_ops/merged/new/profiling/version/branch/preview-parity/pipeline + 两个 unit 分支文件）206 passed。`ruff check` 干净。

## 发现（按 用户价值 × 确定性 × 可验证性 排序）

1. **[已修] CLI 各个分析命令读不了 `.jsonl`**（见上）。
2. **`augment` 全部条目失败时退出码仍是 0**：`augmentor/cli/commands/pipeline.py:11` 只打印报告，从不设置退出码；实测无可用模型时 stderr 说「增强功能将不可用」，3 条全失败、产物为空，退出码却是 0。脚本会把它当成功。注意 `tests/integration/test_cli_pipeline_commands.py:83` 明确断言了 `code is None`（优雅降级），所以这是契约变更，本轮不改，留待产品决策。
3. **显式传的 `--config` 不存在时被静默忽略**：`augmentor/config.py:1089` 只 `if config_path and os.path.exists(config_path)` 才加载；路径写错就拿默认配置继续跑，没有任何提示。`validate-config` 因为直接读 `args.config`（`augmentor/cli/commands/data_ops.py:92`）才报错。
4. **模型响应解析失败被吞成「成功 0 变体」**：`augmentor/pipeline.py:244` 的 `_generate_variants` 捕获一切异常只记 warning，外层报告 processed=6、failed=0、errors=[]、output_count=0。对畸形响应（stub 返回纯文本）实测如此；报告里区分不了「解析失败」和「本来就没有变体」。
5. **同一输入并发跑两次会重复打模型**：task_id 只由输入路径派生（`augmentor/pipeline.py:605`），checkpoint/进度/内存报告缓存（`api/routes/augment.py` 的 `_REPORTS`）都按它共享。实测两次并发共 12 次模型调用（本应 6 次），两个产物都完整、最终 checkpoint `[0,4,1,2,3,5]` 无损坏，但报告只保留后完成那次。
6. **同 task_id 重启后 GET report 有短暂旧值**：第二次 start 后立刻查 report 会拿到上一轮的报告（缓存 key 相同），本轮跑完才覆盖。低危。
7. **大文件上传内存峰值**：30 MB `.jsonl` 上传耗时 2.8 s，服务器 RSS 从 120.8 MB 峰值到 392.6 MB（Δ≈272 MB，约 9× 文件大小；采样 20 ms 一次）。上限 `web.max_upload_bytes` 默认 256 MB，按线性外推有 GB 级峰值风险；代码注释已把这个上限当作真正的封顶，属于已知取舍，建议下调默认上限或改流式解析。
8. **强杀进程会丢在途批次**：kill uvicorn 后 checkpoint 仍是 processed_items=0（整批丢失），重启后进度从 checkpoint 恢复、report 404（内存态，文档已说明），重新 start 可以继续。属于断点语义，不是本轮新缺陷。
9. **`/system` 页首载提示「综合状态没取到」**：:8000 上运行的是旧进程，`/api/status` 响应缺 `response_cache` 键，而前端 schema（`web/src/schemas/full-schemas.ts:539`）要求该键必须存在（可 null），校验失败。当前代码（:8011）已带 `response_cache: null`，重启后端即可；是版本错配，不是代码缺陷。
10. **convert 到 csv 后列表里看不到产物**：`GET /api/data/list` 只 glob `*.json`（`api/routes/data.py:168`），而转换产物 `t90_conv_out2.csv` 落在 `data/`。设计上数据列表只面向 JSON，`tests/unit/test_data_list_all_files_l251.py` 已固化；属于「可感知但不一定是缺陷」，记录备查。

## 已核实不是问题

- 11 个路由全部可渲染（除旧进程导致的 /system 提示与 antd `rowKey` 弃用告警外无 console 错误）。
- 上传坏 JSON：400 + 具体行列信息，前端 toast 正常显示。
- API 错误契约：404 文件不存在、400 页码/不支持格式、422 缺参、未知路由 404，均为中文可读 detail。
- `preview` 默认格式与 API 对齐（t638），未回归。

## 残留风险

- 发现 2–4 都涉及产品语义（退出码、配置容错、解析失败计数），需要 captain/产品定夺，未擅自改。
- 发现 5、7 是架构取舍；若要做，需独立立项（任务去重/上传流式）。
- 本次浏览器走查用的是本机 Chrome + 现有 :8000 旧进程，页面运行时行为以当前代码 :3000 + :8011 复核为准。