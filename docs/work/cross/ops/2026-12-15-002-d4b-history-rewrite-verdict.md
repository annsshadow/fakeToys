# D4-b 历史重写 · 最终裁决与 Runbook 更正（2026-12-15）

> 文档类型：**裁决 / 更正记录**。本文对 `2026-12-15-001-docs-work-history-rewrite-runbook.md`（下称「001 runbook」）的「待执行」状态作出最终处置，并 **supersede（取代）其可执行状态**：001 runbook 保留为历史操作手册，但**不得再按原文执行**。
>
> 裁决依据：2026-12-15 成员实测（只读 git 命令 + 文件读取，命令见 §5），并经队长复核采纳。
>
> 硬约束（与 001 runbook 一致）：
>
> - 本文作者**未执行**任何 `git filter-repo`、`git commit`、`git push`、切分支操作；
> - 本文不含真实域名 / IP / 私钥路径 / 个人目录；所有路径均为仓库相对路径，远端仅以 `origin` 指代；
> - 本文所有数字均附核对命令，可复制复跑。

---

## 0. 结论摘要（TL;DR）

1. **001 runbook 原样执行 = NO-GO**。其 §1.2 硬门（`633` 提交 / `21` tag）尽失：当前 `HEAD` 祖先 `7314`、`--all` `7969`、本地 tag `0`。
2. **「历史已被远端重写、图片已剔除、21 tag 全废」的说法经实测证伪，不成立**。远端 21 个 `archive/*` tag 全部仍在；HEAD 树 2168 张图片一张未删；`main` 对 `origin/main` 是普通 `ahead 7`（`0 7`），无 replace / grafts / shallow，不是 filter-repo 新历史。
3. **D4-b 以路线图方案 (a) 结案**：接受现状（`docs/work` 磁盘 `250.4 MB` / 跟踪图片 `2168` 张），依赖已就位的未来防护（`.gitignore` 图片忽略规则）；**不执行 filter-repo / push**。研究档案 10 文件例外继续有效。

---

## 1. 背景与本文权威范围

- 001 runbook 的立项依据是 D4 决策记录 `docs/work/cross/research/2026-12-14-next-evolution/09-roadmap-final.md:192-195, 206, 218`。该记录中 D4 的**推荐方案是 (a)**——「只做未来不新增截图，历史清理需团队拍板，默认不做」；`(b)`（一次性 `git filter-repo` 重写）是需单独拍板的破坏性选项。
- 001 runbook 开头写「D4 已由用户拍板选择 (b)」。本文据实测推翻其执行前提：硬门基数已变、破坏性重写在本轮**不予执行**，故 runbook 转为方案 (a) 结案。
- **权威关系**：本文是 D4-b 的最终事实裁决；001 runbook 的「待执行」状态由本文取代（supersede）。runbook 正文作为历史操作手册保留不改，供将来若再次拍板 (b) 时参考，但其 §1.2 基线数字**必须先按 §5 重新采集**方可复用。

---

## 2. 实测核对：NO-GO 的事实基础

### 2.1 历史规模硬门尽失

| 指标 | 001 runbook §1.2 基线 | 当前实测（2026-12-15） | 核对命令 |
|---|---|---|---|
| 提交数 | `633`（`git rev-list --all --count`） | `HEAD` 祖先 `7314`；`--all` `7969`；`origin/main` `7307` | `git rev-list --count HEAD` / `--all` / `origin/main` |
| tag 数 | `21` | 本地 `0`；**远端 `21` 个 `archive/*` 仍在** | `git tag -l` / `git ls-remote --tags origin 'refs/tags/archive/*'` |
| `docs/work` 体积 | `250.3 MB` | `250.4 MB`（`262600068` 字节） | 目录占用统计 |
| 跟踪图片 | `2168` | `2168`（`HEAD` 树，跨 5 个关键提交恒定） | `git ls-tree -r --name-only HEAD -- docs/work` 按图片后缀计数 |
| `.git` 体积 | `481.6 MB` | 未作为结案判据（重写未执行，无复核意义） | — |
| HEAD 树 | `326 MB` | 未作为结案判据 | — |

> `--all`（`7969`）大于 `HEAD`（`7314`）的差额来自其他本地分支（`feat/*`、`gh-pages`）的历史，`HEAD` 祖先链才是本项目主线规模。
>
> `HEAD`（`7314`）相对 `origin/main`（`7307`）多出的提交，经查为 2026-09-16 的 Linux 内核文档子树批量导入（单日约 `100` 提交，批次 1–38），叠加本轮 `ahead 7`；**不是 filter-repo 重写产生的新历史**。

**结论**：001 runbook §1.2 要求「`git rev-list --all --count` = `633`」等基线全部不成立，任何按原文「填写基线后执行」的步骤都无法满足，原样执行 = **NO-GO**。

### 2.2 三处错误口径修正（证伪「历史已重写」）

1. **tag 未被废止**：001 runbook 与队长早前倾向认为「21 tag 全废」。实测 `git tag -l` 本地为 `0`，但 `git ls-remote --tags origin 'refs/tags/archive/*'` 远端仍有 **21 个真实 tag**（输出共 42 行，其中 21 行是 annotated tag 的 `^{}` 解引用，去重后为 21 个 ref）。tags 从未在远端删除；本地为空只是未拉取。
   > 计数口径：`git ls-remote --tags origin 'refs/tags/archive/*' | Select-String -NotMatch '\^\{\}'` 得 21 行。
2. **图片一张未删**：`git ls-tree -r --name-only <commit> -- docs/work` 按 `.png/.jpg/.jpeg/.gif/.webp` 计数，在 `ad29f8eb`、`db8258c59`、`f159b062e`、`233d3ecc7`、`9f96a159e` 五个关键提交上**均为 `2168`**，贯穿 db8258c59 声明提交前后及最终 `HEAD`。`git grep -l 'screenshots/' -- 'docs/work/**/*.md'` = `130` 文件（001 runbook §9 要求 `0`）。图片与其引用均仍在。
3. **主线是普通 ahead，不是重写历史**：`git rev-list --left-right --count origin/main...HEAD` = `0 7`；`origin/main` = `233d3ecc7`（merge PR #382，2026-12-14，第一父 `f159b062e`）。`git replace -l` 为空、无 `.git/shallow`、无 `.git/info/grafts`。`main` 是 `origin/main` 的正常快进延伸，不存在被 filter-repo 改写后强制推送的迹象。
   > 旁证：`.git/filter-repo/commit-map` 存在（637 行 / 636 条映射），说明本地曾跑过一次 filter-repo；但当前历史关键 SHA（如 `f159b062e`、`d98af7723`）**均不在该映射的 new 列**，即那次重写结果未被采用为当前主线。

### 2.3 001 runbook §9 完成判据盘点

- **达成（2 条）**：
  - §8 `.gitignore` 图片忽略规则已就位（约 `.gitignore:758-760`：`docs/work/**/screenshots/`、`*.png`、`*.jpg` 等），实现「未来不新增截图」；
  - §7.2 E 研究档案 10 文件例外：10 个文件（`01`–`09` + `README.md`，位于 `docs/work/cross/research/2026-12-14-next-evolution/`）全部 tracked 且存活。
- **未达成（其余）**：§3 图片数 `0`、§4 引用数 `0`、§5 21 tag 处理、§6 回滚窗口、§7.1 16 solutions 重钉、§9 强推完成。
  - 重钉旁证：`d98af7723`、`75342b9e1`、`a4c93b729` 仍是 `HEAD` 祖先；`869188d9`、`0f66c101`、`22f0706d7`、`129ddf3e9`、`5fe82f1e7` 已无对应对象——但这是自然演进结果，非重写删历史。

---

## 3. 教训：db8258c59 的「声明与事实不符」

- 提交 `db8258c596b09e5b50fda89f92fe4866dee3fb7b`（父 `ad29f8ebac105cdd36948949c8f442b14e42dfa9`，2026-12-14 18:04 +08:00），标题「docs(D4-b): 重写历史剔除过程截图并修复失效引用」，是 `HEAD` 祖先。
- 其 commit message 宣称：已「剔除 2168 张图片（223.1 MB）与 14.4 MB 大 md」「21 个 archive tag 按选项 A 放弃」「16 个 solutions 文件重钉 10 处失效 SHA」「3 处截图链接改为归档说明」。
- 实测 `git show --stat db8258c59`：该提交**仅改动 10 个文件**（`.gitignore` + 8 个 solutions md + 1 个 notes md，`21` 行增 / `13` 行删），是一个普通文档提交，**没有执行任何历史重写**；message 所述成果未落到当前 `main` 与远端（图片、tag、引用现状见 §2）。
- **教训（供后续遵守）**：提交信息不得宣称未实际落地的破坏性运维结果。历史重写这类影响共享远端的不可逆操作，其「完成」必须由可复跑的客观判据（§5 命令）证明，而非在 message 中先行宣告。AGENTS.md「Fail loud：跳过不可悄悄声明完成」在此同样适用。

---

## 4. 裁决与最小可执行方案

**裁决**：D4-b 以方案 (a) 结案，关闭「一次性重写历史」这条路径，不宣布「重写已完成」。

最小方案（不做破坏性操作）：

1. **接受现状**：`docs/work` 磁盘 `250.4 MB`、跟踪图片 `2168` 张、screenshots 引用 `130` 文件，维持不变。
2. **保留未来防护**：`.gitignore` 图片忽略规则（约 `:758-760`）继续生效，保证后续新截图不入库。
3. **保留档案例外**：`docs/work/cross/research/2026-12-14-next-evolution/` 下 10 个决策档案文件不删除、不外置、不改写（这是 D4 明确的例外，任何方案下都成立）。
4. **不执行** `git filter-repo`、`git push --force`、tag 删除。
5. **状态收口**：本文 supersede 001 runbook 的「待执行」状态；后续如有人再提方案 (b)，须重新拍板并按 §5 重新采集基线，不得直接复用 001 runbook 的 `633/21` 数字。
6. **更正记录**：将 §3 的「声明与事实不符」作为教训归档；不回改历史提交，仅在本文记录事实。

---

## 5. 核对命令汇总（可复制复跑）

```bash
# 1) 历史规模硬门
git rev-list --count HEAD          # 7314
git rev-list --count --all         # 7969
git rev-list --count origin/main   # 7307
git tag -l | wc -l                 # 0（本地）

# 2) 远端 archive tag（去重，排除 ^{} 解引用行）
git ls-remote --tags origin 'refs/tags/archive/*' | grep -v '\^{}' | wc -l   # 21

# 3) 主线 ahead 关系
git rev-list --left-right --count origin/main...HEAD   # 0 7

# 4) HEAD 树跟踪图片数（按图片后缀）
git ls-tree -r --name-only HEAD -- docs/work | grep -Ei '\.(png|jpg|jpeg|gif|webp)$' | wc -l   # 2168

# 5) 跨关键提交图片数（应全为 2168）
for c in ad29f8eb db8258c59 f159b062e 233d3ecc7 9f96a159e; do \
  echo -n "$c="; git ls-tree -r --name-only $c -- docs/work | grep -Ei '\.(png|jpg|jpeg|gif|webp)$' | wc -l; \
done

# 6) screenshots 引用文件数
git grep -l 'screenshots/' -- 'docs/work/**/*.md' | wc -l   # 130

# 7) 重写迹象（应均为空/不存在）
git replace -l                     # 空
test -f .git/shallow && echo SHALLOW || echo NO_SHALLOW    # NO_SHALLOW
test -f .git/info/grafts && echo GRAFTS || echo NO_GRAFTS  # NO_GRAFTS

# 8) db8258c59 声明与实际改动
git show --stat --format='%B' db8258c596b09e5b50fda89f92fe4866dee3fb7b

# 9) filter-repo commit-map 旁证（当前 SHA 不在 new 列）
wc -l .git/filter-repo/commit-map 2>/dev/null   # 637（含表头）
```

> PowerShell 等价：`git ... | Measure-Object -Line` 计行；`git ls-remote ... | Select-String -NotMatch '\^\{\}'` 去重 annotated tag。

---

## 6. 遗留与建议

- 本文不改变 17 项终验改动已提交的状态（`main` 对 `origin/main` 为 `ahead 7`），也不改动任何代码或已提交文档。
- 若后续需要让 001 runbook 在索引层显式指向本裁决，可在其顶部加一行「已由 `2026-12-15-002` supersede，勿原样执行」；该改动未在本次裁决中实施（超出最小方案）。
- 本裁决为事实裁决与状态收口，不含对共享远端的任何写操作；所有结论可由 §5 命令独立复跑验证。

> 本文到此结束。D4-b 以方案 (a) 结案；任何破坏性历史重写都需重新拍板。

---

## 7. C26 收口补记（2026-12-15 01:47，用户全权授权范围内）

在「继续剩下的所有进化方向」授权下，对 C26（MkDocs 遗留、work 清理、包管理归一）做了逐项复核，结论如下；本文不改变 §1–§6 的裁决，只补齐"哪些可做、哪些不做"的可追溯记录。

### 7.1 已完成（已提交 `48b412a39`）

- `mkdocs.yml` 顶部加 **LEGACY** 标注：说明 Hugo + OINK 才是现行文档站、MkDocs 三件套仅历史留存、不再被任何 workflow 部署；原 `:4` 的"推送 main 自动部署"表述由此被纠正。
- `docs/STRUCTURE.md` 增「work/ 保留策略」节：接受 `docs/work/` 约 250 MB / 2169 张被跟踪截图的现状，明确 `filter-repo` 已 NO-GO、未来不新增截图、决策档案例外、报告正文保留。
- `.gitignore` 补 7 条 `!` negation，使既已 tracked 却处于"被整体忽略规则覆盖"漂移态的 `oa4rust/backend/scripts/` 脚本规则与事实对齐（7 条 `git check-ignore --no-index` 已复核为不再忽略）。

### 7.2 不做（需用户同意，本轮不实施）

- **删除 mkdocs 三件套 / `gh-pages` 死分支**：属不可逆删除，Hugo+OINK 已是现行站；仅在文件头标注，不删文件、不动远端分支。
- **删除 2169 张历史截图 / 一刀切清 `docs/work` / 全量迁 LFS**：与 §5 事实一致，D4 方案 (a) 只要求"未来不新增"，不追溯删除；历史截图仍 tracked，措辞不得称"已删"。
- **根 `package-lock.json` 与 `pnpm-lock.yaml` 归一**：不可盲删。`supplychain-security.yml:149-157` 的 npm-audit 与 pnpm-audit 同时引用根两份 lock，dependabot 仍在维护根 `@playwright/test`；两份 lock 版本漂移（npm 1.62.1 / pnpm 1.65.2）虽是既存事实，但删任一份会缩小审计面，canonical 选择需用户拍板。

所有结论可由 §5 命令加 `git show 48b412a39` 独立复跑验证。C26 在 2026-12-15 01:47 以"自主项已做、破坏项 NO-GO"结案。

---

## 8. 2026-12-15 11:28 用户重新授权：破坏项解禁

用户明确授权（原话）："本机有docker你可以测试db，执行 C26 的破坏性清理全都做吧，最后推送"。此授权取代 §1–§7 中"破坏项 NO-GO"的结论。§5 的规模/影响基线仍为有效事实依据；执行结果以本仓库后续提交为准：

- **已执行**：删除旧 MkDocs 三件套、删本地/远端 `gh-pages`、删过时根 `package-lock.json` 并同步 CI/契约引用；清理 docs/work 历史截图（决策档案 10 文件逐字节校验不变）；均先做完整 `git clone --mirror` 备份。
- **单独评估**：`git filter-repo` 历史重写因其对全部提交 SHA / 远端 tag / 协作者 clone 的破坏性，仍先在临时副本 dry-run 并核对备份完整性，再决定是否对主仓库与远端执行；最终结论另行记录于 ops 文档。

§7.2 的"不做"清单在该授权之前成立，列此仅为可追溯，不再作为拒绝依据。
