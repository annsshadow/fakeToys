# augmentor t637 台账：OpenAI 兼容后端透传 reasoning_effort + requirements 运行依赖补齐

## 1. 改动内容
- 产品代码：`augmentor/config.py` 新增 `REASONING_EFFORT_CHOICES`（`none`/`low`/`medium`/`high`）与 `ModelConfig.reasoning_effort: Optional[str] = None`，在模型条目 `__post_init__` 内做类型与枚举判据（非法值抛 `DataValidationError`，消息带允许档位）；`augmentor/config_validator.py` 的 `MODEL_ENTRY_FIELDS` 同步补 `reasoning_effort` 可空字符串规格；`augmentor/models/openai_model.py` 仅在显式非 `None` 时向 OpenAI 兼容请求体写入 `reasoning_effort`，未配置时请求体与改前逐字节一致，非 OpenAI 后端不受影响。
- 依赖声明：`augmentor/requirements.txt` 补 `pandas`、`openpyxl`、`psutil`（代码已直接 import，原依赖清单缺项）。
- 文档：`augmentor/OPTIMIZATION_LOOP.md` 中随配置插行平移的两处历史定位引用按现量重钉（配置模块 823→835 行、999→1011 行、715-796→727-808 行）。
- 新增守卫：`augmentor/tests/unit/test_reasoning_effort_l637.py`（16 例，含 2 处 parametrize；覆盖四档透传、None 省略、非法值拒收、静态规格、写路径回滚、requirements 依赖存在性与 AST 结构守卫）。
- 跟随重钉的既有守卫：`test_model_entry_defaults_l75`、`test_model_entry_keys_l78`、`test_model_entry_ranges_l72`、`test_config_validator`、`test_export_census_sentinel_l177`、`test_line_ref_content_audit_l342`、`test_parametrize_ids_l97`、`test_parametrize_blind_face_l98`、`test_doc_line_refs_l79`、`test_save_config_null_projection_l89`。
- 全程仅改 `augmentor/` 目录，未触碰 `oa4rust/`、`laiyipao/` 与团队状态文件。

## 2. 问题依据
- 任务要求把 OpenAI 兼容推理模型的 `reasoning_effort` 档位接进配置与请求体，避免 qwen3.5-4b 等推理模型把 `max_tokens` 全消耗在 `reasoning_content`、`content` 为空；必须显式传 `none` 才直接出正文。
- `config.yaml` 中模型条目原先无此字段，`ConfigValidator` 与运行时 `ModelConfig` 两侧均无判据；`OpenAIModel._build_request` 无此键。
- `requirements.txt` 缺 `pandas`/`openpyxl`/`psutil`，与代码实际 import 面不一致。

## 3. 参考依据
- 沿用本仓既有纪律：一条界只住一个地方，静态规格（`config_validator.MODEL_ENTRY_FIELDS`）与运行时判据（`ModelConfig.__post_init__`）同批改；`POST /api/config` 的 `apply_section_update` 写后复查 `__post_init__` 不需要另加判据。
- `None` 默认与 `base_url` / `request_timeout` 同族（可空但写 null 无害），故进入 `test_save_config_null_projection_l89` 的白名单并按逐键注入验证。
- 文档定位引用按 A127 / L79「只降不升」口径就地重钉，不放松任何硬 0 门禁。

## 4. 验证方式
- RED 反证：把 4 个产品文件临时还原 HEAD 态后跑新守卫，收集阶段即以 `ImportError: cannot import name 'REASONING_EFFORT_CHOICES' from 'augmentor.config'` 失败（EXIT 2）；恢复现文件后转绿。
- 定向测试：`python -m pytest -q --no-cov tests/unit/test_reasoning_effort_l637.py tests/unit/test_export_census_sentinel_l177.py tests/unit/test_config.py tests/unit/test_model_entry_defaults_l75.py tests/unit/test_model_entry_keys_l78.py tests/unit/test_model_entry_ranges_l72.py tests/unit/test_line_ref_content_audit_l342.py tests/unit/test_config_validator.py tests/unit/test_parametrize_ids_l97.py tests/unit/test_parametrize_blind_face_l98.py` → 527 passed / 5 errors（5 errors 为定向跑不足 3000 条采集触发的 `RulerNotProven`，全量采集后归零）。
- 文档与空值守卫：`test_doc_line_refs_l79` / `test_dot_claim_l342` / `test_save_config_null_projection_l89` / `test_line_ref_content_audit_l342` 全绿。
- 全量 Python 套件结果见第 5 节。

## 5. 实际结果与遗留风险
- 新守卫 16 例全绿；四档透传、None 省略、非法值拒收、写路径回滚、requirements 依赖校验均通过。
- 全量 Python 套件最终实测：11161 passed / 3 skipped / 13 failed（491 s）。用「临时还原全部本任务改动到 HEAD 跑同一批」取证，HEAD 基线同为 13 failed；本任务未新增任何失败。本轮顺带修平 l79 账本档 3 条与 a184 锚点 2 条（均因配置插行平移的历史定位引用就地重钉），并同步把 `OPTIMIZATION_LOOP_2.md` 一处随插行失效的 VersioningConfig 定位引用重钉。
- 遗留风险：1）`reasoning_effort` 仅对 OpenAI 兼容后端透传，其它后端用户写了也不会生效（配置层接受、请求层忽略），属于既定边界；2）HEAD 存量 13 条文档/账本与 API 异常文案计数漂移失败待相关前序任务各自收口，本任务不越界修改其账本正文。
