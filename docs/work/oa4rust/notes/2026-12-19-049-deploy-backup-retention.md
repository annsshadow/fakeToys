# oa4rust 部署备份保留（测试服）

日期：2026-12-19
范围：`oa4rust/deploy/prune-backups.sh`（新）+ 测试服 `/usr/local/oa4rust/bin/prune-backups.sh`

## 背景
`/usr/local/oa4rust` 长期累积部署备份（后端二进制、web/h5 旧目录、t6 暂存），没有清理策略。2026-12-19 测试服磁盘一度 100%，虽然主因是其它项目（xgdBI/sbhacs/postgres WAL），本目录的备份也应当有界。

## 保留策略（按 mtime 新→旧）
| 组 | 匹配前缀（顶层） | 保留 |
|---|---|---|
| A 后端 | `oa4rust.bak*` | 3 |
| B web/h5 | `web.old*` `web.bak*` `h5.bak*` `.bak-web-*` `.deploy-backup*` | 合并后 2 |
| C 暂存 | `.t6-staging*` | 1 |

## 安全约束（脚本内实现）
- 只在 `/usr/local/oa4rust` 顶层匹配前缀；活跃文件（`oa4rust` 二进制、`backend/`、`web/`、`h5/`）不匹配任何前缀。
- `flock` 独占 `/usr/local/oa4rust/.prune-backups.lock`：与部署/其它清理互斥，拿不到锁安静退出（实测：持锁时输出「另一个清理/部署正在进行，跳过」）。
- 修改时间 15 分钟内的条目视为可能仍在写入，跳过（`--grace-min` 可调）。
- 默认预览；`--apply` 才删除。未匹配策略的条目只列出（`backup-*`、`web.incoming-*`、`*.tgz`、`web.prev-*` 等），交给运维决定。

## 部署流程接入
- 已安装 `/usr/local/oa4rust/bin/prune-backups.sh`，并加 cron 兜底：`17 * * * * .../prune-backups.sh --apply`（root crontab）。
- 部署脚本在仓库/服务器上都没有统一入口（历史部署为一次性命令），所以约定：每次部署完成后执行 `ssh oa4rust-test /usr/local/oa4rust/bin/prune-backups.sh --apply`；即使漏掉，cron 也会在下一小时收口。
- 若以后新增统一部署脚本，应在成功路径末尾调用该脚本（失败部署不要调用，以免删掉刚做的回滚备份）。

## 验证
- `bash -n` 通过；dry-run 与 `--apply` 在测试服实跑：删除 8 份旧备份，保留 3/2/1。
- 锁冲突实测跳过。
- 执行后 `/usr/local/oa4rust` 仅剩：`oa4rust.bak*` ×3、`web.bak-20261215-r661`、`h5.bak-20261215-r661`、`.t6-staging-20261209-213907`。
- 磁盘（xgdBI 停服释放已删除文件后）：46%（52G 可用）。
