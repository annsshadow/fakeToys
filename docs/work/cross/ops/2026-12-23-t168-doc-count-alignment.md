# t168 文档计数口径收尾（t16 三条非阻塞观察）

## 改动（相对路径 / 前后值）
| 文件 | 行 | 前 | 后 | 性质 |
|---|---|---|---|---|
| `README.md` | 49 | `83 端点 · 11073 单测` | `83 端点 · 11076 单测通过 / 2 跳过` | 口径统一 |
| `README.md` | 70 | `**11073**（pytest --collect-only -q 实测，2026-12-22）` | `**11076 passed / 2 skipped**（t1 全量复跑，2026-12-22）` | 口径统一，命令改为 `cd augmentor && python -m pytest` |
| `README.md` | 242 | `**11073 个单测**（pytest --collect-only -q 实测…）` | `**11076 passed / 2 skipped 单测**（t1 全量复跑…）` | 口径统一 |
| `augmentor/README.md` | 104-106 | dataset 14 / system 13（无说明） | 保留原值并加注「（14 / 13 为 3.0 发布时口径；现量 dataset 18 / system 18，以 03-API文档.md 为准）」 | 判定为有意保留的历史 changelog |
| `docs/work/augmentor/notes/2026-12-19-003-corpus-guard-reratchet.md` | 34 | `现量（82 操作 / 78 路径 / 82 调用形状）` | `2026-12-19 当时快照：…；现量 83/78/83，守卫断言今在 :580/:581/:605` | 判定为历史快照并加注 |

合计：3 个文件 + 本台账，5 处改动。

## 依据
- ①：`augmentor/docs/ops/2026-12-23-augmentor-t1-44a3a2f3-dependency-diagnostics-fix.md` §3 G4-07 全量 pytest 11076 passed / 2 skipped；原 11073 是 `pytest --collect-only -q` 收集数口径（README:70 旧注），与通过数不是同一口径，统一后三处不再互相矛盾。本机复核：2026-12-23 `python -m pytest tests --collect-only -q` 收集 11083 条（工作树含他人未提交用例），故收集数随树变化，不写入 README。
- ②：该段是「3.0 破坏性变更（API 面）」发布说明，14/13 描述的是当时新增的分组规模，属有意保留的历史记录；现量见 `docs/projects/augmentor/03-API文档.md`（dataset 18 = 14+2+2，system 18）。
- ③：该笔记文件名为 2026-12-19 日期快照，82/82 是当时的值；现量代码实推 83 操作 / 78 路径 / 83 调用形状（`augmentor/api/main.py` 16 router + 内联 health）。

## 验证
- 全局检索（改后）：`11073`、`82 操作`、`82 形状`、`82 调用`、`82 端点` 在 README.md / augmentor/README.md / docs/projects/augmentor 内 0 命中；仅本台账与历史快照加注行保留「当时值」字样。
- 仅文档改动，未碰代码；`git diff --stat` 只含上述 Markdown。

## 遗留风险
- 11076 passed / 2 skipped 是 t1 全量复跑时的值，之后提交会继续漂移；README 已注明「精确通过数随每次提交变化，本行为最近一次全量复跑记录」。
