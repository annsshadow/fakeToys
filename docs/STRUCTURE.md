# docs 目录约定

唯一约定层：新文档该放哪、为什么这样放。详细背景见各目录内 README。

## 四类角色

- `projects/` — 五个项目的**已发布文档源**，也是 Hugo mounts 唯一指向的地方。
- `shared/` — 真正跨项目、值得长期复用的知识资产。目前只有 `solutions/`（按主题分类的解决方案）；`reports/` 已取消，原先的报告已按归属移入 `work/oa4rust/audits/`。
- `work/` — 过程留痕，**不进站点**；按**归属**分层，每个归属目录内部再用**同一套六类**分类。
- `site/` — Hugo 构建输入（`hugo.yaml` / `content` / `layouts` / `assets` / `data` / `go.sum`）。

## work/：归属优先 + 统一六类

```
docs/work/
├── photomosaic/ ─┐
├── oa4rust/      │
├── laiyipao/     ├─ 各归属目录沿用同一套子分类（按实际需要建立）：
├── augmentor/    │   plans/  audits/  ops/  research/  archive/  notes/
└── cross/        ─┘
```

六类含义（点开任何归属目录，体验完全一致）：

- `plans/` — 计划、需求、方案、设计、提案。
- `audits/` — 审计、复核、验证、排查、证据、侦察。
- `ops/` — 状态、台账、运维、收口、里程碑。
- `research/` — 调研、头脑风暴、可行性探索。
- `archive/` — 归档、废弃、遗留旧文档。
- `notes/` — 其它过程笔记（兜底）。

当前分布（已跟踪 Markdown 文档数，按 `docs/work/<归属>/` 递归清点，2027-01-03）：photomosaic 15；oa4rust 611；laiyipao 611；augmentor 85；cross 138；另有 `pr/`（PR 审计流水线留痕）1 篇。

laiyipao 的逐轮审计/复核/侦察过程文件全部在 `work/laiyipao/`，不发布；站点首页写明「详细报告仅留在仓库」。

## 判断树

1. 是某个项目要发布的文档？ → `projects/<项目>/`
2. 跨项目、会长期复用的解决方案？ → `shared/solutions/`
3. 过程留痕（计划/审计/状态/调研/归档/笔记）？ → `work/<归属>/<六类之一>/`
4. Hugo 构建输入？ → `site/`

归属规则：能明确归到单一项目（photomosaic / oa4rust / laiyipao / augmentor）就放对应目录；确实跨项目无法归属的才放 `cross/`。

## 修改时的检查清单

- 新增/移动 `projects/` 下文档：确认是否需要更新 `site/content/<项目>/_index.md` 导航。
- 移动过程文件：同步修正代码/测试里的 `docs/<旧路径>` 字面量（已在守卫测试中批量修正过）。
- laiyipao 逐轮审计排除规则：`projects/laiyipao` mount 的 `files` 列表里否定 glob 必须放在最前，才能短路包含规则。
- 仓库根目录的 `README.md`、`AGENTS.md` 保持在根，不进入 `docs/`。

## work/ 保留策略（C26 / 2026-12-15 用户授权更新）

- **当前事实（2026-12-15 用户授权后）**：受用户 11:28 明确授权，执行范围已扩大：旧 MkDocs 三件套与 `gh-pages` 已删除、2168 张 tracked 历史截图已从 HEAD 清理；根 lock 保留 `pnpm-lock.yaml`、删除过时的 `package-lock.json`。旧的「接受现状 / NO-GO」是授权前历史裁决，见 `work/cross/ops/2026-12-15-002-d4b-history-rewrite-verdict.md` §8。
- **历史重写已 dry-run 但未应用于主仓库**：`git filter-repo` 在临时副本验证通过（档案 10 文件逐字节不变），但会重写全部 7323 提交 SHA 并废掉 21 个远端 tag、使协作者 clone 失效；结论与备份见 `work/cross/ops/2026-12-15-003-filter-repo-dryrun-verdict.md`。
- **未来不新增截图**：`.gitignore` 已忽略 `docs/work/**/screenshots/` 与
  `*.png / *.jpg / *.jpeg / *.gif / *.webp`（见 `.gitignore` 对应行）；新轮次报告只提交
  `.md`，截图外置（对象存储 / 工单附件）或在报告里写清外置位置，必要时压缩后再外置。
- **决策档案例外**：`work/cross/research/2026-12-14-next-evolution/` 内 01–09 号文件与
  `README.md` 是决策档案，排除在任何清理之外；如需外置，归档到 `shared/solutions/` 或
  外部归档而非删除——否则第一批被删的正是路线图自己。
- **报告文本是证据**：审计/复核/状态/调研报告 `.md` 长期保留，截图只是附属证据；
  保留报告即可在需要时按报告描述重新取证，不应为"省空间"删掉报告正文。

## 例外

- `linux-7.1.3/` 只有未跟踪的 `__pycache__`，保持原样。
- `public/`、`resources/` 是 Hugo 产物，被 `.gitignore` 忽略。
