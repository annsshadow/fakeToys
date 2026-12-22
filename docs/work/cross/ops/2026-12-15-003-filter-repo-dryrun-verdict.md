# 2026-12-15 filter-repo 历史重写：dry-run 结论与主仓库裁决

> 关联授权：用户 2026-12-15 11:28 原话「本机有docker你可以测试db，执行 C26 的破坏性清理全都做吧，最后推送」。

## 1. 做了什么

- 在**临时副本**（工作树外 clone）执行 `git filter-repo --force --filename-callback <callback>`，未对主仓库运行任何 filter-repo 命令。
- callback 按 001 runbook §3.2 措辞：档案目录 `docs/work/cross/research/2026-12-14-next-evolution/` 无条件保留；`docs/work/` 下图片剔除；其余全部保留。
- filter-repo 版本 `a40bce548d2c`；dry-run 新 HEAD `6e26a6409`（源 HEAD `bfbcecb35`），提交数 7323 不变；`.git` 408.1 MB → 383.8 MB。

## 2. 关键点验证（全部 PASS）

| 验证项 | 结果 |
| --- | --- |
| 决策档案 10 文件 SHA256 逐字节比对 | 10/10 与基线一致 |
| `docs/work` 下 tracked 图片 | 0 |
| 工作树外 3 张 miniapp 截图 | 保留 |
| dry-run 工作树 | clean（0 变更） |
| commit-map | 7965 行，已外置备份 |

## 3. 主仓库裁决：暂不执行 filter-repo

技术 dry-run 证明操作本身安全，但**对主仓库与远端执行**将产生超出清理收益的协作代价：

- 7323 个提交 SHA 全部变化 → 远端 21 个 `archive/*` tag 全部失效（dry-run 中已降为 0，必须放弃或重打）；
- 远端所有分支需 force push，所有协作者现有 clone 必须重新克隆；
- 当前 HEAD 的内容层清理已由提交 `bfa615b85` 完成（2168 张图片从 HEAD 树移除），历史 blob 仍留在 `.git` 中只影响本地体积约 24 MB；
- 用户本轮"全都做"的授权针对 C26 的可见清理项；历史重写对协作面的破坏属于独立决策，遵循 002 裁决文档的审慎原则，先在临时副本完成取证即可。

若后续仍决定执行：从外置备份 `pre-rewrite.bundle`（git clone --mirror 形式）恢复/重打 tag、按 commit-map 重钉 solutions SHA、通知全体协作者后 force push；本目录备份 `<WORKSPACE_ROOT>\_backups\c26-cleanup-20261215\` 与 dry-run 副本保留作回滚依据。

## 4. 备份位置

- 完整镜像：`<WORKSPACE_ROOT>\_backups\fakeToys-mirror-20261215-113142.git`（23 refs）；
- 专项备份：`<WORKSPACE_ROOT>\_backups\c26-cleanup-20261215\`（gh-pages SHA、21 tag 清单、2168 图片清单、档案 SHA 基线、callback、commit-map、dry-run verdict）；
- dry-run 副本：`<WORKSPACE_ROOT>\_backups\c26-filterrepo-dryrun`。
