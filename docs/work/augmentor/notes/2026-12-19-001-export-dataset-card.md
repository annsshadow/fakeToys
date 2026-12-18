# 2026-12-19-001 导出产物带数据集卡（README）+ manifest.json

- 任务：`t362`（augmentor 候选 5，S / 可证伪）
- 来源：`docs/work/cross/research/2026-12-18-augmentor-online-benchmark.md` 候选 5
- 状态：已实现并验证（未提交，未 push）

## 做了什么

现状是 `augmentor/export_enhanced.py:29 ExportFormat` 与 `export.py` 只写数据格式文件，
导出目录里没有数据集卡、也没有任何完整性清单，消费者拿到一份 `*_alpaca.json` 无从
判断来源 / 字段 / 条数 / 每个文件是否完整。

新增 `augmentor/augmentor/dataset_card.py`，提供**新增**入口
`export_dataset_bundle(exporter, datasets, output_dir, ...)`：

- 一次导出在每个 split 子目录写数据文件 `<split>/data.<ext>`，并在导出根同时产出：
  - `README.md` —— 数据集卡：来源、字段、条数、许可占位、已知缺陷与限制、逐文件
    sha256 表、split 概览表；
  - `manifest.json` —— `schema_version` / `dataset_name` / `exported_at`(ISO8601 UTC)
    / `generator{name,version}` / `source` / `license` / `known_limitations` /
    `used_template` / `total_items` / `all_fields` / `splits{split:{item_count,fields,
    files[]}}` / `files[]{path,format,sha256,bytes}`。
- 离线零网络：只依赖标准库（hashlib / json / datetime / pathlib）与包内
  `atomic_write` / `export`；来源、许可默认写占位符，不含真实域名或密钥。
- 缺模板回退：`template_path` 为 None 或指向不存在文件时用内置最小卡，README 仍必定
  产出，`manifest.used_template=false`；提供模板时按 `{{占位符}}` 渲染，`true`。
- 向后兼容：这是新增入口，`Exporter.export / export_all_formats / export_batch`
  的签名、返回值与产物一律不动（专门有用例逐条验证）。
- 不引入新依赖。

## 改动文件

- 新增 `augmentor/augmentor/dataset_card.py`（实现）
- 新增 `augmentor/tests/unit/test_dataset_card.py`（12 个用例，含缺模板 / 空数据 /
  多 split / sha256 篡改校验 / 零网络 / 向后兼容 / 元数据覆盖 / 非法 split 名）
- 修改 `augmentor/tests/unit/test_export_census_sentinel_l177.py`（全仓文件计数记账：
  494→496、135→137；含并行子项 metrics 的 +1/+1，见下方"协调事项"）
- 新增本文档

## RED → GREEN 原文

### RED（新增实现前，测试因缺模块收集失败）

命令：`python -m pytest tests/unit/test_dataset_card.py -q --no-cov`

```
=================================== ERRORS ====================================
______________ ERROR collecting tests/unit/test_dataset_card.py _______________
ImportError while importing test module 'D:\WORKSPACE\fakeToys\augmentor\tests\unit\test_dataset_card.py'.
Traceback:
tests\unit\test_dataset_card.py:25: in <module>
    from augmentor.dataset_card import (
E   ModuleNotFoundError: No module named 'augmentor.dataset_card'
=========================== short test summary info ===========================
ERROR tests/unit/test_dataset_card.py
!!!!!!!!!!!!!!!!!!! Interrupted: 1 error during collection !!!!!!!!!!!!!!!!!!!!
1 error in 0.45s
```

### GREEN（实现后，10 个基础用例通过）

命令：`python -m pytest tests/unit/test_dataset_card.py -q --no-cov`

```
..........                                                               [100%]
10 passed in 0.70s
```

补两个覆盖率用例（显式元数据覆盖、非法 split 名拒绝）后：

```
............                                                             [100%]
12 passed in 1.94s
```

新模块覆盖率（语句 + 分支）：

```
Name                        Stmts   Miss Branch BrPart  Cover   Missing
augmentor\dataset_card.py     101      0     44      0   100%
```

## 验证命令与结果

1. 新测试：`python -m pytest tests/unit/test_dataset_card.py -q --no-cov`
   → **12 passed**
2. 新模块覆盖率：`python -m coverage run --branch --source=augmentor -m pytest
   tests/unit/test_dataset_card.py -q --no-cov` + `coverage report` → **100%**
3. 导出相关全套（含 census 守卫）：
   ```
   python -m pytest tests/unit/test_dataset_card.py tests/unit/test_export.py
     tests/unit/test_export_enhanced.py tests/unit/test_export_opt.py
     tests/unit/test_export_atomic_l163.py tests/unit/test_export_enhanced_atomic_l167.py
     tests/unit/test_export_enhanced_empty_set_l286.py
     tests/unit/test_export_census_sentinel_l177.py -q --no-cov
   ```
   → **148 passed**

（说明：仓库 `pytest.ini` 的 addopts 含 `--cov-fail-under=99`，本任务用 `--no-cov`
跑局部套件；上述命令均在 `augmentor/` 目录下执行。）

## 协调事项

- `test_export_census_sentinel_l177.py` 是**全仓**产品/测试文件计数守卫。当前并行还有
  另一子项（metrics 路由）新增了 `augmentor/api/routes/metrics.py` 与
  `tests/integration/test_api_metrics.py`。两笔合起来正好产品 135→137、测试 494→496，
  本次已一并记账。若 metrics 子项也改这个断言，请以当前 137/496 为准、不要回退。
- 两支新测试文件均**零 `parametrize`**，故该哨兵内 l97/l98 两把按 parametrize 展开的
  尺子量面未动、无需改。

## 已知限制

- `manifest.files[].sha256` 只覆盖本次导出的数据文件，不含 README / manifest 自身
  （避免自引用）；产物再分发后需重新校验。
- 字段清单来自导出记录的键并集，随上游数据变化；消费方应以 manifest 为准。
- 来源 / 许可默认占位，公开发布前必须替换（卡内"已知缺陷与限制"节已写明）。
