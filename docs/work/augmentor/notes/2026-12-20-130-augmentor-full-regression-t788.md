# augmentor 全量回归 + 覆盖率门槛复核（T788）

- 日期：2026-12-20
- 性质：全量回归。**零代码改动**（没有失败可修、没有新增 skip）。
- 命令：`cd augmentor && python -m pytest -q`

## 1. 全量读数

```
11022 passed, 2 skipped, 6 warnings in 553.67s (0:09:13)
TOTAL  16959  86  4712  60  99%
Required test coverage of 99% reached. Total coverage: 99.33%
```

- passed **11022** / failed **0** / skipped **2** / 耗时 **9 分 13 秒**（exit 0）。
- 覆盖率 **99.33%**，门槛 **99%**（达标，无需列未覆盖清单）。

## 2. 两条 skip（都是既有、有理由的环境档）

| skip | 位置 | 理由 |
|---|---|---|
| 1 | `tests/unit/test_config_gates_l82.py:573` | `export` 节没有开关，只有格式两键 |
| 2 | `tests/unit/test_upload_ceiling_l87.py:580` | 作者目录 `/data/` 没有真实数据集底料（未入仓）；干净克隆 / CI 上本来就跳过，不代表没验 |

两条都不是本轮新增，也没有掩盖失败。

## 3. 外部网络 / 真实服务依赖排查（要求 4）

在 `tests/**/*.py` 里搜了 `socket.`、`requests.get/post`、`httpx.`、`urllib.request`、外部 `http(s)://`、`huggingface`、`ollama`、`download`、`联网/网络` 等模式，逐条看过后：

- `httpx` 只用于 **`httpx.ASGITransport(app=app)` + `base_url="http://testserver"`**（进程内 ASGI，如 `test_api_event_loop_blocking.py:316`、`test_read_replace_collision_l298.py:88`），不碰真网络。
- `https://example.com` / `https://evil.example` 只作为**数据字符串或 CORS Origin** 出现（如 `test_cli_core_commands.py:156`、`test_api_security.py:548`），不会真的发请求。
- 模型侧：`tests/conftest.py` 的 autouse fixture 把 `model_manager._sentence_model` 钉成 `fallback`，不会下载模型；`ollama` 只作为配置类型名出现在替身里。
- 数据库类用例：沿用既有 `TEST_DATABASE_URL` / 本机库的 skip 约定（本机有 PG 时真跑；无则 skip），不是网络依赖。

结论：**没有需要新增 skip 的联网/真实服务用例**；既有两条 skip 已是既定的环境档。

## 4. 门禁

| 命令 | 退出码 | 结果 |
|---|---|---|
| `cd augmentor && python -m pytest -q` | 0 | 11022 passed / 2 skipped / 99.33% |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 5. 边界

- 没有改任何产品代码或测试；没有新增 skip；没有重构。
- 未碰 `.local.keys`，未 git add/commit/push。
