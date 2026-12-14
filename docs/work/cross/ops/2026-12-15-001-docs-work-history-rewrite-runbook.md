# docs/work 历史重写 Runbook（git filter-repo，D4-b）

> ⚠️ **已被 `2026-12-15-002-d4b-history-rewrite-verdict.md` supersede（取代可执行状态）**：本文 §1.2 基线（633 提交 / 21 tag）已失效，原样执行 = **NO-GO**；D4-b 已以方案 (a) 结案（不重写历史、不 push）。本文仅保留为历史操作手册，供将来若再次拍板 (b) 时参考，执行前必须按裁决文档 §5 重新采集基线。**不要直接按本文执行。**

> 文档类型：**操作手册（runbook）**，不是计划、不是决策依据。D4 已由用户拍板选择 (b)：一次性 `git filter-repo` 重写历史，接受 21 个 tag 全废与 129 个文档链接要处理；后续新截图直接 `.gitignore`（`docs/work/cross/research/2026-12-14-next-evolution/09-roadmap-final.md:192-195, 206, 218`）。
>
> 适用对象：被指定执行本次重写的维护者。需要另一个人照做也能安全执行，因此每一步都给出命令、判据与失败处理。
>
> 本文中的命令块用于**复制执行**，不改变以下硬约束：
>
> - 本文作者**未执行**任何 `git filter-repo`、`git commit`、`git push`、切分支操作；
> - 本文不含真实域名 / IP / 私钥路径 / 个人目录；所有路径为仓库相对路径或占位符；
> - 这是**破坏性且默认不可逆**操作。skip 任何一步都可能导致历史无法恢复。
>
> 所有数字均带证据出处；引用原始数字而复核值相同时给原始出处，复核得到不同数字时给复核命令输出。

---

## 变量约定（全文通用，执行前先设置）

本文命令块用以下占位符代表**工作树之外**的绝对路径。它们都是占位符，不含真实个人目录或域名；执行者按自己的环境赋值：

```bash
BACKUP_DIR=<工作树外的备份目录绝对路径>       # 存 bundle、refs/tags 清单、SHA 基线、commit-map 副本、callback 脚本
TEMP=<工作树外的临时目录绝对路径>              # 临时 dry-run 克隆
ARCHIVE_DIR=<工作树外的归档目录绝对路径>       # 仅路径 (b) 外置截图时用
```

> 在 PowerShell 中等价为 `$env:BACKUP_DIR = '<...>'` 等；本文 bash 风格 `$BACKUP_DIR` 在 Git Bash 中可直接 `export`。**三个目录都必须在工作树之外**，否则 §1.3 的 cleanup、§6 的回滚会互相污染。

---

## 0. 范围与不变量（先读，不可讨价还价）

### 0.1 本次重写要解决什么

- `docs/work` 总计 **250.3 MB**：laiyipao 229.6、oa4rust 16.9、cross 3.6、augmentor 0.2（`docs/work/cross/research/2026-12-14-next-evolution/01-repo-inventory.md`，队长复核 2026-12-14）。
- `docs/work/laiyipao`：450 个 `.md` = 3.7 MB，**2,169 张图片 = 223.2 MB**；全 `docs/work` 图片 2,169 个 / 223.2 MB，其中 **2,168 个 / 223.1 MB 已被 git 跟踪**（同上，队长复核）。
- 全仓最大单文件：`docs/work/oa4rust/notes/2026-11-08-004-cjk-recovery-log.md` **14.4 MB**（纯 md，非图片，同上）。
- `docs/work` 下 **671 个 md，其中 129 个引用 `screenshots/`**（队长复核口径）。本次执行前复核：`git grep -l 'screenshots/' -- 'docs/work/**/*.md'` 实测 **恰为 129**（与队长一致）；但 `git ls-files 'docs/work/**/*.md'` 实测 **661**（另有 14 个未跟踪 md，filesystem 共 675）。**数字口径差异不影响本任务**：129 个引用以 `git grep` 实测为准（§4.1），md 总数仅作背景，执行者不必因 661/671 差异停手。
- 仓库规模：**633 提交**、**21 个 tag**（全为 `archive/*`，形如 `archive/docs-plans-status-audit-20261019`）、`.git` **481.6 MB**、HEAD 树 **326 MB**（同上）。
- `git filter-repo` 已可用：`git filter-repo --version` 返回 `a40bce548d2c`，`importlib.util.find_spec('git_filter_repo')` 为 True（队长复核，2026-12-14）。

### 0.2 硬约束：研究档案必须存活

`docs/work/cross/research/2026-12-14-next-evolution/` 下的 **01–09 号文件与 README.md**（共 10 个文件）是决策档案，**必须排除在任何清理、外置、删除范围之外**。原始定义见 `docs/work/cross/research/2026-12-14-next-evolution/09-roadmap-final.md:195`（D4 例外）与 `:218`（风险表）。

这条约束的执行含义有三层：

1. 本次剔除图片**只用 `--filename-callback` 逐个文件判定**（§3.2），在该 callback 第一行显式把档案目录 `return filename` 保留。**不要**用 `--path ... --invert-paths`：`--path` 是"只保留匹配项"的 keep-only 过滤（本机 `git_filter_repo.py:1909,1912`），叠加 `--invert-paths` 后变成"删掉匹配项"，两者都无法表达"档案目录无条件保留、其余图片按路径删"的例外优先级，且极易误删。唯一安全写法是用 callback 编码优先级（具体命令见 §3.2）。
2. `--strip-blobs-bigger-than` 按体积筛选，档案的 10 个文件都是小文件、不会命中，与 callback 兼容；执行后仍须按第 3 层校验。
3. 重写后必须对这 10 个文件做**逐字节完整性校验**（§7.4），任一文件丢失、内容变化即按 §6 回滚。

### 0.3 范围外资产（不要碰）

- `docs/work` 之外只有 3 张图：`laiyipao/miniapp/docs/laiyipao/audits/round7-growth/screenshots/after-equipment.png`、`after-gems.png`、`after-skills.png`（队长复核）。本次路径规则不得命中它们。
- `.venv-docs`（87 MB）与 `.agents`（435.6 MB）已被忽略、未跟踪（队长复核）。filter-repo 的 cleanup 阶段会删除被忽略目录（见 §1.4 与 `docs/shared/solutions/development-workflow/git-history-scrub-mechanics-and-pitfalls.md:106-117` 坑 2），因此**执行前必须把它们移出工作树**，详见 §1.3。

---

## 1. 执行前检查清单（逐条勾选；任何一项不满足就停止）

### 1.1 干净度与身份

- [ ] **工作区干净**：`git status --porcelain` 输出为空。非空则先 `git stash push -u` 或把改动提交；不允许带着未提交改动执行。
- [ ] **head 与分支已确认**：`git status -sb` 显示的分支是你打算重写的分支；`git rev-parse HEAD` 记录当前 SHA（填入 §1.5 表）。
- [ ] **所有本地分支已确认来源**：`git branch -vv` 逐个核对 upstream；没有 upstream 的分支要单独记录，不能假设"反正都在远端"。
- [ ] **filter-repo 版本已记录**：`git filter-repo --version`，预期 `a40bce548d2c`（队长复核值）。版本不同则先读该版本 changelog 再继续。

### 1.2 基线数字（填写后留存，供事后对账）

- [ ] `git rev-list --all --count` = **633**（队长复核；写入下表"改写前"列）。
- [ ] `git tag -l | wc -l` = **21**（队长复核；全部 `archive/*`，`git tag -l` 逐个记录）。
- [ ] `git rev-parse HEAD` = ____________ （执行者填写）。
- [ ] `git for-each-ref --format='%(refname)' refs/heads refs/remotes` 输出已保存到备份目录（见 §1.4）。
- [ ] **基线体积**：`du -sh .git` ≈ 481.6 MB、`git ls-files | xargs du -cb | tail -1` ≈ 326 MB（队长复核；数值为复核时点，允许小偏差）。
- [ ] **研究档案 10 文件哈希**：把下面命令的输出**固定保存为 `$BACKUP_DIR/research-before.sha256`**（§7.2 E 步按同名文件对照，文件名不可改）：
  ```bash
  sha256sum docs/work/cross/research/2026-12-14-next-evolution/{01,02,03,04,05,06,07,08,09}-*.md \
    docs/work/cross/research/2026-12-14-next-evolution/README.md > "$BACKUP_DIR/research-before.sha256"
  ```

### 1.3 备份与工作树保护（缺一不可）

- [ ] **全量 bundle 备份**：`git bundle create "$BACKUP_DIR/pre-rewrite.bundle" --all`（`docs/shared/solutions/development-workflow/git-history-scrub-mechanics-and-pitfalls.md:50-51`）。`$BACKUP_DIR` 设为**工作树之外**的绝对路径；把 bundle 复制到至少另一处物理存储并核对 `sha256sum`。
- [ ] **refs 清单备份**：`git for-each-ref --format='%(objectname) %(refname)' > "$BACKUP_DIR/refs-before.txt"`。
- [ ] **21 个 tag 的 SHA 清单**：`git for-each-ref --format='%(objectname) %(refname:short)' refs/tags > "$BACKUP_DIR/tags-before.txt"`（§5 要用）。
- [ ] **被忽略目录移出工作树**：`.venv-docs`、`.agents` 以及任何你自己知道的大型被忽略目录，**移动**（不是删除）到 `$BACKUP_DIR/` 之外的工作树外路径；记录原路径与文件数。理由：filter-repo cleanup 会 `git clean`，`.gitignore` 保护的是"不被提交"，不是"不被删"（`docs/shared/solutions/development-workflow/git-history-scrub-mechanics-and-pitfalls.md:106-117`）。
- [ ] **权限确认**：对重写后要 force push 的远端有写权限；若权限来自团队，先通知团队"即将强推 + tag 全废"（§5）。
- [ ] **时间窗口确认**：选在无其他人 push 的窗口；强推会让其他人本地历史分叉。

### 1.4 Windows 专项（本机为 Windows）

- [ ] `core.autocrlf` 已记录：`git config --get core.autocrlf`。若为 `true`，改写前设 `false`，改写后恢复（§3.3、§7.3）。原因：`core.autocrlf=true` 会把 blob 往返写成 CRLF，使 `git diff --stat` 出现 3939 文件 / 611338 行纯空白 diff，而 `git diff -w` 为空（`docs/shared/solutions/development-workflow/git-history-scrub-mechanics-and-pitfalls.md:95-104`）。
- [ ] 已知潜伏风险：仓库中曾有"blob 含 CRLF 而 `.gitattributes` 要求 LF"的不一致，平时被 index stat 缓存掩盖，索引一重建（filter-repo 会重建）就暴露为几千个文件"已修改"（`docs/shared/solutions/development-workflow/git-history-scrub-mechanics-and-pitfalls.md:139-148`）。若 §7.2 的 `git diff -w --stat` 为空但普通 diff 非空，按该文坑 5 用 `git add --renormalize` 单独提交，不要混进重写提交。
- [ ] 路径风格：本文命令使用 POSIX 风格相对路径；在 PowerShell 中可直接用于 git 参数。含空格路径统一用双引号。

### 1.5 执行记录表（现场填写）

| 项 | 改写前 | 改写后 | 判据 |
|---|---|---|---|
| 提交数 `git rev-list --all --count` | 633 | 预期 ≤633（删历史会减少，剔除空提交后可能更少） | 记录实际值 |
| tag 数 `git tag -l \| wc -l` | 21 | 0（预期全废） | §5 处理 |
| HEAD SHA | ______ | 新 SHA（必然变化） | 记录映射 |
| `.git` 体积 | 481.6 MB | 预期显著下降 | 若未下降说明规则没命中 |
| 图片数 `git ls-files \| grep -Ec '\.(png\|jpe?g\|gif\|webp)$'` | 2,168（tracked，队长复核） | 路径 (a) 为 0；路径 (b) 为 0（外置后不跟踪） | §3 |
| 研究档案 10 文件 SHA256 | 已存 `$BACKUP_DIR` | 必须逐字节相同 | §7.4 |

---

## 2. 决策点：保留 vs 外置截图（执行前必须二选一）

用户已选 D4-b（重写历史），但**已跟踪图片如何处置**仍有两条路径。选择前请看代价，选定后写进 §1.5 记录表并全组同步。

### 2.1 路径 (a)：从历史中彻底删除所有 `docs/work/**/screenshots/` 图片

- **做法**：用 §3.2 的路径规则剔除图片 blob；保留 `.md` 正文，仅把 129 个 md 里的 `screenshots/` 引用按 §4 机械改写。
- **代价**：
  - 仓库体积下降最多（2,168 / 223.1 MB 图片全清，队长复核）；
  - 129 个 md 的引用必须全部处理（§4），这是本路径的主要人工成本；
  - 历史中图片永久不可恢复（若 §1.3 的 bundle 也删除）；截图承载的视觉证据只能靠 md 内文字描述重建。
- **适用**：截图是"过程产物"，文字结论才是交付物。符合 `09-roadmap-final.md:195` 的"审计证据不可重建"担忧的反面——保留 `.md` 结论，放弃像素本身。

### 2.2 路径 (b)：图片外置归档，历史中删除，但留一份可检索副本

- **做法**：执行 §3 之前，把 2,169 张图片（`docs/work` 内全部）**先复制**到工作树外的归档卷（`$ARCHIVE_DIR/docs-work-screenshots/`，按原目录结构）；再用 §3.2 规则从 git 历史剔除；md 引用改为归档路径说明或稳定链接占位符（§4.3）。
- **代价**：
  - clone 体积同样下降；但多出一份需长期维护的归档（2,169 文件 / 223.2 MB，队长复核）；
  - 需明确归档的访问权限与保留期（不得包含真实域名/IP/个人信息，见 `AGENTS.md` Secrets 章节）；
  - 引用从"仓内相对路径"变成"外部归档说明"，离线读者需要额外取档步骤。
- **适用**：截图确实承载不可重建的视觉证据（如 UI 违规截图），且团队愿意承担归档维护。

### 2.3 推荐与不可协商项

- **推荐 (a)**，理由：D4-b 的目标就是减体积；2,168 / 2,169 张图片已被跟踪（队长复核），只有把它们从历史剔除才达成目标。
- **不可协商**：无论选 (a) 还是 (b)，`docs/work/cross/research/2026-12-14-next-evolution/` 的 01–09 + README 必须保留（§0.2）；该目录不含截图，但路径规则必须使用排除表达式显式保护，不能靠"碰巧没命中"。
- **共同前置**：两种路径都必须在执行前完成 §1.3 全量 bundle 备份。选 (b) 还须先完成归档复制并核对文件数（2,169）与总字节（223.2 MB，队长复核）。

---

## 3. filter-repo 命令序列（按顺序执行；每条都有判据）

> 前置：`git filter-repo --version` 已确认（§1.1）；`$BACKUP_DIR` 已就位（§1.3）；`core.autocrlf=false`（§1.4）。

### 3.1 步骤 0：保存 refs 与关闭自动 gc

```bash
# 防止中间产物被自动 gc，给回滚留窗口
git config gc.auto 0
# 记录当前所有 refs（已备份则跳过，但再存一份在仓库外更保险）
git for-each-ref --format='%(objectname) %(refname)' > "$BACKUP_DIR/refs-before.txt"
```

**判据**：`refs-before.txt` 非空，行数 = 分支数 + tag 数（21）+ 远端跟踪引用数。

### 3.2 步骤 1：路径剔除（核心命令，含保留规则）

**不要只写一条命令。** 先在一个**临时克隆**上试跑（§3.2.1），确认无误再对真仓库执行（§3.2.2）。

#### 3.2.1 试跑（在临时克隆上）

```bash
# 临时克隆到工作树外；--no-local 保证拿到完整对象而非硬链接
git clone --no-local <repo-url> "$TEMP/filter-repo-dryrun"
cd "$TEMP/filter-repo-dryrun"
git filter-repo --version        # 确认版本一致
```

#### 3.2.2 真仓库执行：先图片，再大文件

**路径 (a) / (b) 通用——剔除 `docs/work` 下的图片 blob，同时硬保护研究档案目录：**

> **为什么不用 `--path ... --invert-paths`**：`--invert-paths` 的作用是"**删除所有匹配到的路径**"。若把研究档案目录写进 `--path` 再叠加 `--invert-paths`，恰恰会**删除**档案——与 §0.2 的硬约束完全相反。而若只用图片 glob + `--invert-paths`，则无法表达"档案目录无条件保留"的例外（glob 命中即删，档案里的图片——虽然目前没有——也会被引擎删掉）。因此**本任务唯一安全的写法是 `--filename-callback`**，它逐文件决定保留/剔除，能显式编码例外优先级。

**`--filename-callback` 的准确语义（已核对本机 `git_filter_repo.py`，`--version a40bce548d2c`）：**

- 参数值是一段 **Python 函数体**，引擎会编译成 `def callback(filename): <BODY>`（源码 `:3221-3229`）；
- 若参数值是一个**已存在的文件路径**，引擎读取该文件内容作为函数体（源码 `:3237-3239`）；
- `filename` 是 **bytes 串**（形如 `b'docs/work/x.png'`，见源码示例 `:1866`）；
- 函数体**必须含 `return`**（源码 `:3244-3247`）：`return filename` = 保留，`return None` = 剔除（源码 `:3893-3897`，返回空值即 `continue`，文件被丢弃）。

**正确写法（把函数体写入文件，路径作为参数传入）：**

```bash
# 注意：文件内容是"函数体"，不是完整 def；且用 bytes 前缀 b''
cat > "$BACKUP_DIR/filename-callback-body.py" <<'PY'
KEEP = b'docs/work/cross/research/2026-12-14-next-evolution/'
IMGS = (b'.png', b'.jpg', b'.jpeg', b'.gif', b'.webp')
# 1) 研究档案目录最高优先级：无条件保留（09-roadmap-final.md:195 例外）
if filename.startswith(KEEP):
  return filename
# 2) docs/work 下的图片：剔除（返回 None）
if filename.startswith(b'docs/work/') and filename.lower().endswith(IMGS):
  return None
# 3) 其余全部保留（含 docs/work 外的 3 张图、所有 .md、全部代码）
return filename
PY
git filter-repo --force \
  --filename-callback "$BACKUP_DIR/filename-callback-body.py" \
  --refs $(git for-each-ref --format='%(refname)' refs/heads refs/remotes)
```

> **易错点**：不要写 `return True/False`（布尔值会被当成新文件名，导致文件被改名成 `b'True'` 而非保留/剔除）；不要写 `exec(open(...).read())` 或 `lambda`（引擎会直接把整段当函数体编译，报语法错或缺少 `return`）；不要用字符串字面量做 `startswith`，必须是 bytes（`b'...'`）。
>
> **在临时克隆（§3.2.1）上先确认 callback 生效**：试跑后 `git ls-files docs/work/cross/research/2026-12-14-next-evolution/` 应列出 10 个档案文件；`git ls-files 'docs/work/**' | grep -Ec '\.(png|jpe?g|gif|webp)$'` 应为 0；`docs/work` 外 3 张图仍在。

**判据**：执行后 `git ls-files | grep -Ec '\.(png|jpe?g|gif|webp)$'` 在 `docs/work` 下应为 0；`docs/work` 外 3 张图（`laiyipao/miniapp/docs/laiyipao/audits/round7-growth/screenshots/{after-equipment,after-gems,after-skills}.png`，队长复核）仍在。

**再剔除超大纯 md（14.4 MB 文件）：**

```bash
# --strip-blobs-bigger-than 按 blob 体积筛选，与路径 callback 兼容
# 14.4 MB 的 docs/work/oa4rust/notes/2026-11-08-004-cjk-recovery-log.md 会被命中
git filter-repo --force --strip-blobs-bigger-than 10M \
  --refs $(git for-each-ref --format='%(refname)' refs/heads refs/remotes)
```

> **取舍说明**：`--strip-blobs-bigger-than` 是体积筛选，不认识路径；它命中 14.4 MB 的 cjk-recovery-log.md（`01-repo-inventory.md`，队长复核），也会命中其他任何 >10 MB 的 blob。选 10M 而非 14M 是为了留出余量；若你希望只删这一个文件，改用：
>
> ```bash
> git filter-repo --force --invert-paths \
>   --path docs/work/oa4rust/notes/2026-11-08-004-cjk-recovery-log.md
> ```
>
> 二选一，不要两条都跑（重复清理同一 blob 无意义，且增加混淆）。

### 3.3 步骤 2：恢复 autocrlf 并关闭清理副作用

```bash
git config core.autocrlf true     # 恢复原值；若原为 false 则保持 false
git config gc.auto 1              # 视需要恢复
```

**判据**：`git config --get core.autocrlf` 与 §1.4 记录一致。

### 3.4 步骤 3：远端跟踪引用（如需要）

`docs/shared/solutions/development-workflow/git-history-scrub-mechanics-and-pitfalls.md:119-128`（坑 3）指出 `--refs` 不改写 `refs/remotes/*`。若你在本地仍有远端跟踪引用的命中，针对它们单独再跑一遍：

```bash
# 复用 §3.2 生成的同一个函数体文件；--filename-callback 直接接文件路径，引擎会读取其内容（源码 :3237-3239）
git filter-repo --force \
  --filename-callback "$BACKUP_DIR/filename-callback-body.py" \
  --refs $(git for-each-ref --format='%(refname)' refs/remotes)
```

**判据**：`git log --all --oneline -S '<被删图片的文件名>'` 为空。

### 3.5 步骤 4：不要做的事

- 不要在重写过程中 `git commit` / `git push` / 切分支（本文硬约束）。
- 不要用 `paths:` 过滤给 CI 减负来"配合"这次重写——`09-roadmap-final.md:166` 明确 required check 与 paths 互斥，仓库已踩过。
- 不要对 `docs/work/cross/research/2026-12-14-next-evolution/` 执行任何 `--invert-paths` / `--strip-blobs-bigger-than` 的直击；该目录靠 callback 第一行保护。

---

## 4. 129 个 `screenshots/` 引用的机械处理判据

`docs/work` 下 **129 个 md 引用 `screenshots/`**（§4.1 实测；队长同为 129）。重写后图片 blob 已不存在，这些引用会变成断链。按下面的**三段决策树**逐个处理，不许"看着办"。

### 4.1 先枚举（生成工作清单）

```bash
# 列出所有含 screenshots/ 引用的 md（作为逐条处理台账）
git grep -l 'screenshots/' -- 'docs/work/**/*.md' > "$BACKUP_DIR/screenshot-refs.txt"
wc -l "$BACKUP_DIR/screenshot-refs.txt"   # 预期 129
```

### 4.2 三段决策树（按优先级命中即停）

对 `$BACKUP_DIR/screenshot-refs.txt` 中的每个 md、每个 `screenshots/` 引用，依次判断：

1. **判据 A — 引用点附近已有等价文字结论**（同一段落或紧邻的列表/表格已用文字说明截图证明的事实）：
   - 处置：**删除该图片引用行**（markdown 图片语法 `![...](...screenshots/...)` 或裸链接整行），保留文字结论。
   - 理由：像素是冗余的，文字已经承重。这是多数情况。
2. **判据 B — 引用点是纯证据展示，无文字等价物，但截图来自路径 (b) 的归档**：
   - 处置：**保留引用但改为归档说明**，例如把 `![界面](screenshots/round7-after.png)` 改为 `[界面截图：见外部归档 docs-work-screenshots/...，归档说明见本文附录]`。不得写真实域名/IP/个人目录（`AGENTS.md` Secrets）。
   - 理由：证据仍需可达，但不能指向已被重写删除的仓内路径。
3. **判据 C — 引用点无文字结论，且未选路径 (b)（无归档）**：
   - 处置：**改写成文字描述**——打开截图（从 §1.3 bundle 或 §2.2 归档临时取出），把可见事实写成一句话（如"页面显示 6 类颜色对比度违例、焦点环 1.0"），替换图片引用；描述要具体到可复核（数字/控件名/状态），而不是"见截图"。
   - 若无法打开截图（bundle 已删、归档未做）：**删除引用并加一行 `> [截图已随 D4-b 历史重写移除，结论不可重建]`**，诚实标注缺口，不许保留死链。

### 4.3 硬约束贯穿

- 处理过程中不得改动 01–09 + README 的内容（§0.2）；它们若含 `screenshots/` 引用（经检查它们不含），也只能通过 §7.4 的哈希校验确认未变。
- 每个被改的 md 只改引用相关行，不做重排/格式化（`AGENTS.md` Engineering Rules 3、10）。
- 处理完后：`git grep -l 'screenshots/' -- 'docs/work/**/*.md'` 应为空（或仅剩明确标注为归档说明的文字，不再是 markdown 图片语法）；把本节台账与 §7.2 的 diff 一起存档。

---

## 5. 21 个 tag 的处理（重写后全废）

- **事实**：仓库有 **21 个 tag**，全部 `archive/*` 形如 `archive/docs-plans-status-audit-20261019`（队长复核）；`git tag -l | wc -l` = 21（§1.2）。
- **后果**：filter-repo 改写提交 SHA 后，tag 指向的旧 SHA 不再存在于新历史中；tag 全部失效，必须处置。理由：tag 是对 commit SHA 的引用，SHA 变了引用就悬空。
- **现场判断**：`git tag -l` 在重写后的输出若仍显示 21 个，它们指向的是旧对象（悬空）；用 `git show-ref --tags -d` 核对每个 tag 的 SHA 是否存在于新历史。

**两条路，必须二选一：**

| 选项 | 做法 | 代价 |
|---|---|---|
| **(A) 直接放弃** | 确认无人依赖后 `git tag -l \| xargs -n1 git tag -d` 删除本地 tag，强推时加 `--tags` 同步删除远端 tag | 21 个 `archive/*` 里程碑消失；历史位置只能靠日期/标题检索。适合这些 tag 本就是临时归档标记的场景 |
| **(B) 重打** | 对每个旧 tag，找到其指向的内容在新历史中的对应提交（用提交信息或文件快照定位），`git tag archive/... <new-sha>` 重打；`tags-before.txt`（§1.3）提供原 SHA 对照 | 需要人工核对 21 次映射；映射错误会给出错误的历史锚点 |

- **推荐 (A) 直接放弃**，理由：D4-b 接受"21 个 tag 全废"（任务描述），这些 tag 名字是 `archive/docs-plans-status-audit-*`，本质是审计快照标记，重写后其锚点意义已丧失。若团队确有引用，选 (B) 并逐条记录映射表。
- **无论选哪条**：执行前通知团队；强推分支时 tag 不会自动更新，需显式处理远端 tag。

---

## 6. 回滚点（重写前后各自的 restore 命令 + 时间窗口）

### 6.1 回滚窗口

- **理论窗口**：只要 §1.3 的全量 bundle 存在，回滚**没有时间上限**——bundle 是独立对象库，只要它不被删除就能恢复。
- **实际窗口**：建议把 bundle 保留至少 **2 周**：覆盖一个完整迭代 + 一次发布周期，足以发现"某个历史提交被后续引用"的滞后问题。
- **强推后的约束**：一旦已 force push 且其他人基于新历史工作，回滚会再次改写公开历史，代价翻倍。因此**强推前是廉价的回滚点，强推后应视为不可逆**。

### 6.2 重写前发现问题的 restore

若只是执行中途失败、尚未强推：

```bash
# 从 bundle 把所有 refs 恢复到 refs/backup-bundle/*（参考 git-history-scrub-mechanics :196-202）
git fetch "$BUNDLE" '+refs/heads/*:refs/backup-bundle/*'
# 逐个分支把原 ref 写回
for r in $(git for-each-ref --format='%(refname)' refs/backup-bundle); do
  n=${r#refs/backup-bundle/}
  git update-ref "refs/heads/$n" "$r"
done
git reset --hard main    # 或在 §1.5 记录的原分支
```

**判据**：`git rev-parse HEAD` 回到 §1.5 记录的改写前 SHA；`git tag -l | wc -l` 回到 21。

### 6.3 重写后、强推前的 restore

同上 §6.2，因为本地新历史尚未成为团队共识，直接 `_reset --hard` 回去即可。

### 6.4 强推后的 restore（高代价）

```bash
# 先再次全量备份当前（重写后）状态，避免回滚本身丢失现场
git bundle create "$BACKUP_DIR/post-rewrite-before-rollback.bundle" --all
# 从 pre-rewrite.bundle 恢复所有 refs（§6.2 同样命令）
git fetch "$BACKUP_DIR/pre-rewrite.bundle" '+refs/heads/*:refs/restore-bundle/*'
for r in $(git for-each-ref --format='%(refname)' refs/restore-bundle); do
  n=${r#refs/restore-bundle/}
  git update-ref "refs/heads/$n" "$r"
done
# 强推回去（会再次改写所有协作者的历史——必须提前通知）
git push --force --all origin
git push --force --tags origin
```

**判据**：远端 SHA 回到 §1.5 原值；通知所有协作者重新 clone 或 `git fetch --all && git reset --hard origin/main`。

---

## 7. 重写后必做的收尾

### 7.1 `docs/shared/solutions` 中 16 个 solutions 文件的 commit SHA 引用失效处置

**问题**：重写改变所有提交 SHA。`docs/shared/solutions/` 下有 **16 个文件**含 commit SHA 引用，它们指向的旧 SHA 在新历史中不存在，会变成死引用。必须处置。

已枚举的 **16 个唯一文件**（`grep -rE '\b[0-9a-f]{8}\b' docs/shared/solutions/` 复核，逐条带 `文件:行号`）：

| # | 文件:行号 | 引用的 SHA | 类型 / 处置 |
|---|---|---|---|
| 1 | `best-practices/input-validation-pattern.md:136` | `869188d9`, `0f66c101` | commit，替换 |
| 2 | `best-practices/checkpoint-resume-actual-length-authority.md:120` | `d98af7723` | commit，替换 |
| 3 | `integration-issues/nested-tokio-runtime-panic.md:32-36,71,92-93` | `2c47b3a0`,`a01d9832`,`6fcf5646`,`3cbb5fd1`,`ba8d1368` | commit（多处），逐个替换 |
| 4 | `development-workflow/dependabot-pr-triage-2026-10-18.md:63,93,122-127` | `22f0706d7`,`6bacf19ed`,`129ddf3e9`,`f4a46e360`,`87b176706`,`fd089b4e0`,`b73185a78` | commit，逐个替换 |
| 5 | `development-workflow/main-existing-reds-fix-2026-10-19.md:32-37,62,66,81,111` | `129ddf3e9`,`f4a46e360`,`87b176706`,`fd089b4e0`,`b73185a78` | commit，逐个替换 |
| 6 | `development-workflow/plan-status-lifecycle.md:111` | `46c4f51e` | commit，替换 |
| 7 | `security-issues/assemble-control-write-gates-round2.md:35` | `5fe82f1e7` | commit，替换 |
| 8 | `security-issues/idor-vulnerability-write-handlers.md:104,114` | `fdf483d9`,`869188d9` | commit，替换 |
| 9 | `security-issues/csv-tsv-header-formula-injection.md:148` | `75342b9e1` | commit，替换（同文件 `:122` 的 `d9ead53868047ee9` 是 **sha256 校验值**，非 commit，**不处理**） |
| 10 | `testing/gfm-table-pipe-escaping.md:90` | `a4c93b729` | commit，替换 |
| 11 | `testing/ledger-dangling-citation-repin-policy.md:44,108,136` | `58a1f9987`,`fdc8a5e4a`,`0b32da27f`,`da6426a7f` | commit，逐个替换（该文件主题就是"哈希钉/重钉"，替换后须逐条核对语义） |
| 12 | `testing/ledger-backlog-id-claim-roster.md:126,152` | `473c43811` | commit，替换 |
| 13 | `testing/ledger-not-commit-batch-hash-roster.md:124` | `07bc9b0c2` | commit，替换（注意该文件主题是 `not_a_commit` 档哈希，替换的是"提交本文的 SHA"，不是档内数据） |
| 14 | `testing/windows-read-replace-permission-window.md:101` | `b2e55f440` | commit，替换 |
| 15 | `development-workflow/warning-gate-verification-pitfalls.md:97-98` | `2fbe1cf0...`,`63cf3c08...` | **blob 哈希**（`git ls-files -s` / `git hash-object` 输出），非 commit，**不处理** |
| 16 | `architecture-patterns/static-fallback-api-namespace.md:163` | `e6b0cffaf` | commit，替换 |

> 口径说明：复核（`git grep -l -E '[0-9a-f]{8}' -- docs/shared/solutions` 实测 **16 个唯一文件**，与队长口径一致）。类型经 `git cat-file -t` 抽查：`869188d9`/`0f66c101`/`d98af7723`/`22f0706d7` 均为 **commit**；`2fbe1cf0` 为 **blob**（#15，不处理）；`d9ead53868047ee9` 非对象（#9 的 **sha256 校验值**，不处理）。16 个文件中 **14 个含需替换的 commit SHA**，#15 只含 blob 哈希、#9 是混合文件（既有 commit `75342b9e1` 又有 sha256，只替换 commit 那条）。本 runbook 以"所有形似 SHA 的引用都过一遍判据"为准，确保不漏、不误伤 sha256/blob 值。

**为什么不能用二次 `filter-repo --replace-text` 搞定这件事（先讲清，避免踩坑）：**

- `--replace-text` 的替换对象**只是 blob 内容**（源码 `git_filter_repo.py:2015-2021`），它**不会**改写 commit SHA 本身；而 commit 的新 SHA 要等 §3 重写完成后才由 `commit-map` 确定。若想在"同一次"重写里把旧 SHA 换成新 SHA，是**循环依赖**（新 SHA 取决于 blob 内容，blob 内容又取决于新 SHA），做不到。
- 因此**唯一正确时序**是：先完成 §3 重写 → 读取 `commit-map` 拿到旧→新映射 → 在**重写后的干净工作树**里逐文件编辑 solutions 的 `.md`（普通文件编辑）→ 作为**一次新的普通提交**，不是历史重写。
- `--preserve-commit-hashes` 也帮不上忙：它只控制 **commit message** 内 SHA 引用的自动更新（源码 `:2043-2048`），对文件正文里的 SHA 无作用。
- `--replace-text` 若不加路径限定会对**整个历史所有 blob**替换（源码 `:2015-2021`）；而 `--path` 是 keep-only 过滤（源码 `:1909,1912`），`--replace-text ... --path docs/shared/solutions/` 的效果是"只保留 solutions 目录、删掉仓库其余全部文件"——**绝不可这样写**。若确实想用 `--replace-text`，也只能在**不带任何 `--path`** 的情况下全仓替换，且必须逐条确认字面量唯一（下详）；鉴于风险，**本 runbook 推荐逐文件 `edit`，不推荐 replace-text**。

**处置方案（机械可执行，四步）：**

**第一步：建立旧→新 SHA 映射表。** filter-repo 在 `.git/filter-repo/commit-map` 生成映射（若用了 `--no-commit-map` 则无；本 runbook 不启用该开关）。确认它存在：

```bash
test -f .git/filter-repo/commit-map && wc -l .git/filter-repo/commit-map
# 首行为表头 "old new"；每行 old-sha new-sha；被丢弃的提交 new-sha 为全零
# 源码：git_filter_repo.py:4782-4786（commit-map 写盘）、:4555-4560（二次运行时读回并链接映射）
```

> 注意：§3.4 若对 `refs/remotes` 又跑了一次 filter-repo，filter-repo 会把两次映射**串联**成"最初旧 SHA → 最终新 SHA"（源码 `:4550-4567`），所以最终 `commit-map` 的第一列仍是重写前的原始 SHA，可直接用于本步骤。

**第二步：给每个旧 SHA 找新 SHA。** 取上表中的短 SHA，先在 commit-map 中查（它按前缀匹配即可）：

```bash
grep -i '<old-sha-prefix>' .git/filter-repo/commit-map
# 例：grep -i '869188d9' .git/filter-repo/commit-map
```

**第三步：三种结果，三种处置：**

| 查询结果 | 含义 | 处置 |
|---|---|---|
| 找到非全零 new-sha | 提交存活、SHA 已变 | 取新 SHA 的前 8 位（与原引用等长），逐文件 `edit` 精确替换（第四步） |
| new-sha 为全零 | 提交在重写中被丢弃（空提交/未落在保留 refs 上） | **不能替换成全零**。改为把该引用改写成文字描述：`（原提交 <旧短 SHA>，D4-b 重写后不可达）`；有等价文字结论的直接删该行 |
| commit-map 中无此 SHA | 引用本就错误/来自未被重写的分支，或它是 blob/sha256 非 commit | 保持原样，在该行加注 `（非本次重写对象；核实于 D4-b）`；blob 哈希（上表 15）与 sha256（上表 9 的 `d9ead538…`）属此类，**不改** |

**第四步：逐文件编辑（推荐；不重启历史重写）。** 对上表每个 commit 引用，用编辑器精确替换哈希字符串，只改哈希、不动任何其他字符（`AGENTS.md` Engineering Rules 3、10）：

```bash
# 先用 grep 确认每个旧 SHA 的出现位置，与表格逐条对账
git grep -n -E '869188d9|0f66c101|d98af7723' -- 'docs/shared/solutions/**/*.md'
# 逐个 edit 替换后，核对只改了哈希：
git diff -w -- 'docs/shared/solutions/**/*.md'
# 检查没有遗留被替换的旧 SHA（应为空）：
git grep -n -F '869188d9' -- 'docs/shared/solutions/**/*.md'
```

> **若坚持用 `--replace-text`**（不推荐，仅在逐文件 edit 不可行时）：规则文件用 `literal:<旧SHA>==><新SHA>` 语法（源码 `:2015-2021`），且命令**不得带 `--path`/`--invert-paths`/`--filename-callback`** 等任何路径过滤（否则触发 keep-only 语义删文件），也不要带 `--refs` 之外的改写规则，等价于对全历史做一次纯文本替换。前置条件：每条 `literal` 旧值在**全仓所有历史 blob** 中唯一——生成规则前必须 `git grep -n -F '<old>' $(git rev-list --all)` 确认；替换后仍须逐文件 diff 核对。任何一条不满足就退回逐文件 edit。

> **收尾提交**：上述编辑作为**一次普通提交**（如 `docs(solutions): repin commit SHAs after D4-b rewrite`），在正常历史上提交，**不要**再跑 filter-repo（否则新 SHA 又变，陷入循环）。

### 7.2 完整性对账（全部跑，不能只跑一条）

```bash
# A. 图片是否从 docs/work 清除（预期 0）
git ls-files 'docs/work/**' | grep -Ec '\.(png|jpe?g|gif|webp)$'

# B. 忽略空白后的 diff 应只剩"该改的"（研究档案须零差异；solutions 哈希在重写后的普通提交里改）
# 注意：重写后旧 HEAD（$PRE）的提交对象已不在新历史中，不能用 git diff $PRE HEAD；
# 改为在"重写刚完成、尚未编辑 solutions"时打一个临时 tag 作锚点：
git tag _d4b-post-rewrite-anchor        # 在 §3 完成、§7.1 编辑之前打
# ...完成 §7.1 逐文件编辑后...
git diff -w --stat _d4b-post-rewrite-anchor HEAD   # 预期：只有 solutions 的哈希行
# 用完删除临时 tag：git tag -d _d4b-post-rewrite-anchor

# C. 提交信息是否含被删图片文件名（应为空）
git log --all --format='%H %s %b' | grep -F '<被删图片文件名>'

# D. 工作区与索引是否干净（应为空）
git status --porcelain

# E. 研究档案 10 文件逐字节哈希（与 §1.2 存的基线逐行 diff，应无差异）
sha256sum docs/work/cross/research/2026-12-14-next-evolution/0{1,2,3,4,5,6,7,8,9}-*.md \
  docs/work/cross/research/2026-12-14-next-evolution/README.md > "$BACKUP_DIR/research-after.sha256"
diff "$BACKUP_DIR/research-before.sha256" "$BACKUP_DIR/research-after.sha256"   # 必须为空
```

> §7.2 B 步的 `_d4b-post-rewrite-anchor` 是重写完成后临时打的本地 tag，用完即删，不进强推（删后再执行 §5 的 tag 同步）。`docs/shared/solutions/development-workflow/git-history-scrub-mechanics-and-pitfalls.md:73-91` 给出原始验证配方，这里针对本任务做了裁剪。

### 7.3 Windows 专项验证

- `git diff --stat` 若显示几千文件变化而 `git diff -w --stat` 为空 → CRLF 往返问题（§1.4），按 `docs/shared/solutions/development-workflow/git-history-scrub-mechanics-and-pitfalls.md:95-104` 处理。
- `git status --porcelain` 若显示几千个"已修改"但内容没变 → 索引 CRLF 不一致（同文 :139-148），`git add --renormalize` 单独提交（纯空白），不与重写混在一起。
- 被忽略目录（`.venv-docs` / `.agents`）若消失 → 从备份恢复（§1.3），不要指望 `.gitignore` 保护过它们。

### 7.4 研究档案完整性（不可协商）

§7.2 E 步的 `diff` 必须为空。若不为空，立刻按 §6 回滚，不要尝试"补回几个文件"继续。理由：`09-roadmap-final.md:195, 218` 明确这些文件是决策档案、清理范围排除，丢失即违反用户拍板的硬约束。

### 7.5 发布路径（强推，按 §5 同步处理 tag）

- 在临时克隆上验证完成后（§3.2.1 的流程），才对主仓库强推：
  ```bash
  git push --force --all origin
  # tag 按 §5 选择 (A) 删除或 (B) 重打后同步：
  git push --force --tags origin     # (B)；或显式删除远端 tag 列表（(A)）
  ```
- 强推前再次确认团队已通知、bundle 已异地复制、§7.2 全部判据通过。
- 强推后要求所有协作者重新 clone 或 `git fetch --all && git reset --hard origin/main`。

---

## 8. `.gitignore` 新增条目（防止再次增长）

在根目录 `.gitignore` 追加以下规则（注意 `AGENTS.md` Secrets 章节：不得提交真值）。**新截图直接忽略，不再入历史**：

```gitignore
# D4-b 后续策略：docs/work 下的过程截图不再入库
docs/work/**/screenshots/
docs/work/**/*.png
docs/work/**/*.jpg
docs/work/**/*.jpeg
docs/work/**/*.gif
docs/work/**/*.webp
```

**关键提醒**：`.gitignore` 只对**未跟踪**文件生效。已有跟踪文件不会因为加了规则就停止被提交（`docs/shared/solutions/development-workflow/git-history-scrub-mechanics-and-pitfalls.md:130-137` 坑 4）。本次是重写历史时删除 blob，所以规则加在重写**之后**的提交里即可；若重写前就加，会导致 `git status` 显示大量已跟踪文件"被忽略但仍跟踪"的困惑。顺序：

1. 完成 §3 重写并验证（图片已从历史剔除）；
2. 在新历史的一个独立提交里追加上述 `.gitignore` 规则；
3. 验证：新建一张 `docs/work/.../screenshots/test.png`，`git status --porcelain` 不应显示它（确认规则生效），然后删除该测试文件。

**例外保护**：`docs/work/cross/research/2026-12-14-next-evolution/` 不含图片，上述规则不会命中它；但 §7.2 E 步仍要复核 10 个文件哈希。

---

## 9. 执行完成判据（全部勾选才算成功）

- [ ] §1.2 基线数字已填写；§1.3 bundle 已异地备份且校验通过。
- [ ] §3 路径剔除与大文件剔除执行完毕，判据通过（`docs/work` 图片数 0；14.4 MB md 已清除）。
- [ ] §4 的 129 个 screenshots 引用已按三段决策树处理，`git grep -l 'screenshots/' -- 'docs/work/**/*.md'` 无图片语法残留。
- [ ] §5 的 21 个 tag 已按选择 (A)/(B) 处理完毕，团队已通知。
- [ ] §6 回滚窗口已确认（bundle 保留 ≥2 周）。
- [ ] §7.1 的 16 个 solutions 文件的 SHA 引用已逐条处置并 diff 核对。
- [ ] §7.2 A–E 全部通过，尤其 E（研究档案 10 文件哈希零差异）。
- [ ] §8 `.gitignore` 规则已加，并经新文件测试验证生效。
- [ ] 强推完成，协作者已收到重新 clone 通知。

> 本 runbook 到此结束。任何一步失败，按 §6 回滚，不要"带着问题继续"。
