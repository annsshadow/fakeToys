# C22/C27 · llm-lab CI 与协作治理文件实施计划（2026-12-15）

> **性质**：实施前置 plan。本文件只含方案、证据、验证口径与回滚，不含任何已生效的
> workflow / 文档改动；实施者据此另起提交，不把本稿当成"已经做了"。
>
> **对应**：`docs/work/cross/research/2026-12-14-next-evolution/09-roadmap-final.md` §4
> Now 表序 5（C22 的 CI 部分，1 人日，:110）/ 序 6（C27 治理文件，2 人日，:111）。
>
> **证据日期**：2026-12-14 采集（离线读文件 + 本机实测）；行号以采集时工作区为准。
>
> **硬约束**：中文写作；不改业务代码；不 `git commit` / `push` / 切分支；每个数字带
> `文件:行号` 或可复跑的实测命令；遵守 `AGENTS.md`「Secrets & Environment Data」的规则（不写真实
> 域名 / IP / 私钥路径 / 个人环境信息）。

---

## 0. 核实基线（实施前必须认同的三处口径修正）

路线图与调研报告对用户承诺的"现状"与本次实测有三处出入。若照原口径实施，会重复造
轮子或一上来就红主干。先对齐再动手。

### 0.1 llm-lab 并非"完全没有 CI"

| 说法出处 | 原话 | 实测结论 |
| --- | --- | --- |
| `05-tools-opportunities.md:207-215`（C3） | "llm-lab 没有 CI；95 个用例只在本地跑；没有 ruff/pytest 门禁" | **部分过时**。`warnings-gate.yml:5-6` 注释与 `:70` 的 `--only rust-lints,llm-lab,llm-lab-tests,...` 表明：llm-lab 的字节码编译（`scripts/check-warnings.mjs:286-292`）与 pytest 行为面（同文件 `:294-304`）**已在跨项目门禁里跑** |

- `.github/workflows/` 共 9 个 workflow（实测 `Get-ChildItem -Filter '*.yml'`），无
  `llm-lab-ci.yml`。准确说法是：**llm-lab 没有"专属"CI，其行为面挂在跨项目
  warnings-gate 里**。
- 因此新增 `llm-lab-ci.yml` 的**真实增量**不是"从零接 pytest"，而是三件 warning-gate
  没给的东西：① **ruff 静态门禁**（warning-gate 未跑 ruff，全仓 `.github/workflows/` 与
  `scripts` 均无 ruff 调用，`grep ruff` 零命中）；② **llm-lab 专属身份**（改 llm-lab 时
  门禁结果归属清楚，不必在跨项目 gate 里翻）；③ **torch 可选矩阵**（warning-gate 只钉
  Python 3.12 + NumPy 轨，`warnings-gate.yml:51-58`）。
- **实施含义**：不得把 warning-gate 里的 `llm-lab` / `llm-lab-tests` 两项删掉或迁移——
  它们是无 `paths` 的必过门禁（`:19-20`），删了会削弱全仓保护。新 workflow 与它们**并存**，
  职责边界见 §1.1。

### 0.2 pytest / ruff 的可信基线（实测，非文档抄数）

| 项目 | 文档说法 | 本次实测（2026-12-14） |
| --- | --- | --- |
| pytest 用例数 | `llm-lab/README.md:23` "62 passed, 10 skipped"（无 torch）；`:33` "95 passed, 0 skipped"（有 torch）；`warnings-gate.yml:5` 注释"未装 torch 时 62 passed" | 当前环境（Python 3.12 / torch 2.14.1+cpu / pytest 9.1.1）：`python -m pytest tests/ --collect-only -q -o addopts= -p no:cacheprovider --no-header` → **130 tests collected in 1.47s**；`python -m pytest tests/ -o addopts= -p no:cacheprovider --no-header --tb=no` → **130 passed in 8.39s** |
| 测试文件数 | `05-tools-opportunities.md:219` "16 个测试文件" | 实测 `llm-lab/tests/` 下 `test_*.py` **19 个** |
| ruff 存量 | `llm-lab/pyproject.toml:20-22` 配了 `[tool.ruff.lint] select=["E","F","W","I"]` / `:15-18` line-length=100；但从未在 CI 执行 | 实测 `python -m ruff check .`（ruff 0.17.3）→ **exit 1，`Found 21 errors. 8 fixable with --fix.`**；规则以 E501（行宽，约 11）、F401（未用 import，约 5）、I001（import 排序）、E741（歧义变量名）为主，精确逐条以实施时实跑为准 |

- **实施含义 1**：CI **不得硬编码 `95` / `62` / `130` 这类用例数**（每次新增测试都会让硬
  编码失效）。应断言三件事：`pytest` 退出码为 0、`failed == 0`、`skipped` 不比基线增加。
  无 torch 轨的真实 skipped 数需在新 CI 里首次实测后写进注释，而非抄 README 的 10。
- **实施含义 2**：`ruff check .` 一上来就是必过 = **21 个存量错误立即红主干**。这是 1 人日
  估算里**没算进去的隐藏成本**，必须按 §1.2 的过渡策略处理，不能假装不存在。

### 0.3 文档路径小瑕疵（顺带记录，不属本次范围）

`llm-lab/README.md:70-72` 写讲义"已汇总到仓库根 `docs/llm-lab/`"（在线链接亦如此），但实测
`docs/work/llm-lab` 与 `docs/llm-lab` 均不存在，讲义实际在 `docs/projects/llm-lab/`
（`llm-lab/README.md` 的链接与 `docs/projects/llm-lab/README.md` 存在已确认）。这是 09 路线图
C1"讲义代码同步"范畴，**本次 C22-CI 部分不处理**，仅登记，避免实施者误把"不存在"的路径
写进新 CI 或 CONTRIBUTING。

---

## 1. 子计划 A：新增 `.github/workflows/llm-lab-ci.yml`（C22 的 CI 部分）

### 1.1 现状与职责边界

- **现状**：`.github/workflows/llm-lab-ci.yml` **不存在**（`Test-Path` + `git ls-files` 双确认）。
  9 个既有 workflow 中无 llm-lab 专属项。
- **既有保护（保留不动）**：`warnings-gate.yml:69-70` 的 `--only` 列表已含 `llm-lab`
  与 `llm-lab-tests`，对应 `scripts/check-warnings.mjs:286-292`（字节码编译）与 `:294-304`
  （pytest，`requires: hasPythonModule('pytest')` 守门避免环境性红，见 `:185-192`）。
- **边界**：warning-gate 继续做"全仓廉价静态门禁"；新 `llm-lab-ci.yml` 只做 llm-lab 专属的
  **ruff + pytest（NumPy 必过 / torch 可选）**。两者可以有 pytest 重叠——重叠是有意的冗余，
  不为了去重而删无 `paths` 的必过门禁。

### 1.2 改动点（逐条）

1. **新建 `.github/workflows/llm-lab-ci.yml`**，结构参照 `warnings-gate.yml`：
   - `on: push` + `on: pull_request`（**不带 `paths:`**）。理由见 `09-roadmap-final.md:166`
     与 `warnings-gate.yml:19-20`：**带 `paths` 的 workflow 永不可设为 required check**
     （GitHub 对未触发 PR 显示 Expected-waiting，PR 永远无法合并）。这条是本仓已踩过的坑。
   - 设 `permissions: contents: read` 与 `concurrency`（`cancel-in-progress: true`），同
     `warnings-gate.yml:27-34`。
   - `actions/checkout`、`actions/setup-python` 用 **SHA 钉住**（照抄
     `warnings-gate.yml:41` / `:51-55` 的 SHA；不得写浮动 tag，符合 C25 供应链方向）。
     `python-version: "3.12"`——理由同 `:53-55`：3.x 会漂到更新解释器，DeprecationWarning
     会误触门禁，`llm-lab/requirements.txt:1-3` 也声明基线 3.12.10 / numpy>=2.5.5。
   - 安装依赖：`python -m pip install -r llm-lab/requirements.txt`
     （`llm-lab/requirements.txt:1-4`：仅 numpy + pytest，NumPy 轨零 torch）。
2. **ruff 门禁**（必须要有，这是本次相对 warning-gate 的核心增量）。用
   `working-directory: llm-lab` 后跑 `python -m ruff check .`（ruff 走项目自带配置
   `pyproject.toml:15-22`）。
   - **存量处理（关键，二选一，实施前拍板）**：
     - **A（推荐）**：先用一个**独立前置提交**清掉 `ruff check .` 的 21 个存量错误
       （`ruff check . --fix` 自动修约 8 处 + 手工修 E501/F401/I001/E741 余项），使工作树
       `ruff check .` 退出码为 0，再把 ruff 设为必过。代价：额外约 0.5–1 人日（未含在 1 人日
       估算内），但门禁一步到位、无历史包袱。
     - **B（保守）**：ruff 先以"**只卡新增违规**"接入（对当前存量做基线快照 / diff 过滤），
       存量分批清。代价：门禁强度弱、基线文件需要维护。
     - 两者都**不得**选"直接 `ruff check .` 必过且不清存量"——那会让每个无关 PR 都红，
       门禁很快被当成噪音绕开。这与 `09-roadmap-final.md:217` 对 C24"先本地建基线再进 PR，
       避免首次就卡红主干"的要求同精神。
3. **pytest 门禁（NumPy 轨，必过）**：`python -m pytest tests/ -q --no-header -p no:cacheprovider`
   （同 `scripts/check-warnings.mjs:297`）。断言用退出码 + 失败数为 0，**不硬编码用例数**
   （理由见 §0.2）。torch 未安装时，相关用例经 `pytest.importorskip("torch")` 自动跳过——
   已确认 6 个文件带此守卫（`tests/test_torchgpt.py:9`、`tests/test_torchgpt_batch_l76.py:13`、
   `tests/test_torchgpt_pipeline.py:25`、`tests/test_train_atomic_l94.py:20`、
   `tests/test_kv_cache_l86.py:17`、`tests/test_edge_paths.py:37` 的 `pytest.mark.skipif`）。
   **不得**让未装 torch 变成失败。
4. **torch 可选 job（可选轨）**：单独 job，`python -m pip install -r llm-lab/requirements-torch.txt`
   （`llm-lab/requirements-torch.txt:1-10`，torch>=2.15.0，注释强调"版本按 pytorch.org 选、
   不锁版本是有意为之"）。定位为 `continue-on-error` 的**观察轨**，不作为 required check，
   避免 torch 版本漂移误伤主干；缓存 wheel 以控成本（呼应 `05-tools-opportunities.md:213`）。
   - 注意：`requirements-torch.txt` 的 `torch>=2.15.0` 与本机实测 `2.14.1+cpu` 及
     `llm-lab/README.md:38` 的 "torch 2.14.1+cpu 实测 95/95 全绿" **不一致**。实施者须先
     确认 CI 上哪个 torch 版本可复现，必要时用 `pip install torch --index-url ...` 指定 CPU
     wheel；这是可选轨，不阻塞 NumPy 必过轨。

### 1.3 验证命令

```bash
# 本地对齐（实施前）：确认存量已清、基线可复跑
cd llm-lab
python -m ruff check .                       # 选项 A 下须 exit 0
python -m pytest tests/ -q --no-header -p no:cacheprovider   # 须 failed==0；skipped 不增量

# YAML 语法与关键约束（不触发 CI）
python -c "import yaml; yaml.safe_load(open('.github/workflows/llm-lab-ci.yml'))"
grep -n 'paths:' .github/workflows/llm-lab-ci.yml   # 必须无命中（required check 互斥）
grep -n 'uses: .*@v' .github/workflows/llm-lab-ci.yml  # 必须无命中（须 SHA 钉住）

# 门禁强度自测（同 warnings-gate.yml:72-73 精神）：临时制造一处 ruff 违规应让新 job 变红，
# 验证后还原；不把故障提交推上去。
```

### 1.4 回滚方案

- 新增文件型改动，回滚极轻：`git revert` 该提交即删掉 `llm-lab-ci.yml`，恢复为仅由
  warning-gate 保护的状态（该门禁未被改动，故一定回得去）。
- 若采用选项 A 且把"清 ruff 存量"与"加 CI"拆成两个提交：CI 提交回退不会影响已清好的
  代码；若整批回退，代码恢复 21 处存量 lint 违规（非功能回归，可再次分批清）。
- **不做**：不删除 / 不改写 `warnings-gate.yml`、`scripts/check-warnings.mjs`、`llm-lab`
  业务代码（选项 A 的 lint-only 修正除外，且限于格式 / import / 未用变量，不改行为）。

### 1.5 人日估算

- 新增 workflow + 接线 + 本地验证：**约 1 人日**（与 `09-roadmap-final.md:110` 一致）。
- **未含**：选项 A 清 21 处 ruff 存量约 0.5–1 人日；torch 可选轨若需调 wheel 版本另计。
  拍板时须明确这两块是否纳入本次，避免 1 人日变成隐性超支。

---

## 2. 子计划 B：协作治理文件三份（C27）

### 2.1 现状（全部确认不存在，属真新建，非"降级补缺"）

用 `Test-Path` + `git ls-files` 双重核实，下列**全部不存在**：
`CONTRIBUTING.md`、`SECURITY.md`、`CHANGELOG.md`、`CODEOWNERS`、
`.github/pull_request_template.md`、`.github/PULL_REQUEST_TEMPLATE.md`、`.github/ISSUE_TEMPLATE`。
与 `06-platform-opportunities.md:328-336`（F1）证据一致：仓库只有 `AGENTS.md` 与各子项目
README。本次只做路线图 Now 序 6（`:111`）点名的**三份**：CONTRIBUTING / SECURITY / PR 模板；
CHANGELOG / CODEOWNERS / issue 模板留在 C27 后续，不在本次范围。

### 2.2 改动点（逐文件）

1. **`CONTRIBUTING.md`（新建，仓库根）**
   - 内容：一键门禁命令（引用真实存在的入口 `scripts/check-warnings.mjs` 与
     `.github/workflows/warnings-gate.yml`）、按子项目的工具链矩阵（Rust/Go/Node+pnpm/
     Python/PostgreSQL/Hugo，来源 `06-platform-opportunities.md:338-346` F2）、PR 流程。
   - 只写"命令从哪来 / 在哪个目录跑"，不写机器特定路径；包管理器口径对齐 CI 的 corepack
     `pnpm@11.25.0`（`:341`）。
2. **`SECURITY.md`（新建，仓库根）**
   - **必须给出漏洞报告渠道**。优先用 GitHub 私有漏洞报告（Security Advisories 的
     private reporting）机制——这是机制描述，不是真值；若需邮箱占位，写
     `<SECURITY_CONTACT>` 占位符，由部署方填真实值。
   - 遵守 `AGENTS.md`「Secrets & Environment Data」：绝不写真实域名 / IP / 私钥路径 / 个人邮箱；只写"值从哪读"。
   - 可链接既有安全约定（如 `oa4rust/backend/docs/security/rustsec-audit.md` 存在已确认），
     不复制其内容。
3. **`.github/pull_request_template.md`（新建）**
   - 内容：门禁勾选项（对应 `warnings-gate.yml:69-70` 的 6 项 + 各子项目 CI）、变更子项目
     勾选、回滚说明一栏。保持简短，避免成为每次 PR 的填表负担。
   - 不写任何 secrets；勾选项用相对路径 / workflow 名，不用绝对地址。

### 2.3 验证命令

```bash
# 三份文件确实入到预期位置
Test-Path CONTRIBUTING.md, SECURITY.md, .github/pull_request_template.md   # 均应 True
git ls-files | Select-String 'CONTRIBUTING.md|SECURITY.md|pull_request_template.md'  # 均应出现

# Secrets 自检（`AGENTS.md`「Secrets & Environment Data」pre-commit self-check）：逐个新文件确认无真值
git diff --cached   # 人工核对：无域名 / IP / 私钥路径 / token / 个人邮箱
grep -rniE 'https?://[0-9]{1,3}(\.[0-9]{1,3}){3}|BEGIN (RSA|OPENSSH|EC) PRIVATE KEY' `
  CONTRIBUTING.md SECURITY.md .github/pull_request_template.md   # 应无命中
# 文档完整性门禁（warnings-gate.yml:73）：既有一致性检查仍绿
node scripts/check-warnings.mjs --only docs-integrity
```

### 2.4 回滚方案

- 三份均为新增文档，`git revert` 即删除，零代码 / 零数据影响。
- SECURITY.md 若采用了私有报告机制，回退同时需在仓库 Settings 撤销对应配置（配置在远端，
  不在本仓文件内）——实施时记录为一条人工回滚备注。

### 2.5 人日估算

- 三份治理文件起草 + 对齐现有门禁命令 + 评审：**约 2 人日**（与 `09-roadmap-final.md:111`
  一致）。纯文档、无代码风险。

---

## 3. 排序、依赖与不做清单

- **可并行**：子计划 A（llm-lab CI）与 B（治理文件）互不依赖，可分两个 PR。
- **A 内部顺序**：若采用选项 A，先提交"清 ruff 存量"，再提交"加 llm-lab-ci.yml 并把 ruff
  设为必过"；两提交可分别 revert。
- **依赖外部拍板**：A 的 ruff 过渡策略（§1.2 选项 A/B）与 torch 可选轨是否纳入，需实施前
  定；不定则默认按选项 B（保守）落地，避免超 1 人日与红主干。
- **不做（本次范围外）**：
  - 不改 `warnings-gate.yml` / `scripts/check-warnings.mjs`（C24 CI 瘦身另案，见 t12）。
  - 不做 C1 讲义代码同步（RoPE / README 路径修正，见 §0.3）。
  - 不加 CHANGELOG / CODEOWNERS / issue 模板 / `.editorconfig`（C27 后续）。
  - 不把 llm-lab 打包成 pip 库（`09-roadmap-final.md:162`：`pyproject.toml:3-5` 明确不做）。
  - 不给 workflow 加 `paths:` 过滤（`:166` required check 互斥）。

---

## 4. 验收清单（实施完成后逐条打勾）

- [ ] `.github/workflows/llm-lab-ci.yml` 存在，`on:` 无 `paths:`，actions 全部 SHA 钉住。
- [ ] `python -m ruff check .`（llm-lab）退出码为 0（选项 A）或有明确基线机制（选项 B）。
- [ ] NumPy 轨 pytest 必过、failed==0、skipped 未增量；未装 torch 不导致失败。
- [ ] torch 可选轨为 `continue-on-error`，不阻塞主干。
- [ ] `warnings-gate.yml` 的 `llm-lab` / `llm-lab-tests` 两项保持原样、仍为必过。
- [ ] `CONTRIBUTING.md` / `SECURITY.md` / `.github/pull_request_template.md` 三份存在；
      SECURITY.md 有明确报告渠道且无真值泄漏。
- [ ] 全部改动可用 `git revert` 回滚；未改任何业务代码、未 push、未切分支。
