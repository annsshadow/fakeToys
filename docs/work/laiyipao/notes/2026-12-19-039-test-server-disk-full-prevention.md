# 测试服磁盘占满：根因排查方案与日志防线（t493）

- 日期：2026-12-19
- 状态：**受阻**。本执行环境**没有测试服务器的访问权限**（无 SSH/凭据，且任务要求不打印真实地址），所以 `du/find/df`、`nginx -t`、`systemd-analyze verify`、reload 后写入验证都**只能在服务器侧执行**。本文交付：仓库侧证据、逐项排查命令、最小防线配置与水位检查脚本；服务器侧事实需由有权限的人补跑。

## 1. 仓库侧证据（可核查的配置）

| 文件 | 事实 | 风险 |
|---|---|---|
| `laiyipao/deploy/systemd/laiyipao.service:17-18` | `StandardOutput=append:/usr/local/laiyipao/logs/stdout.log`、`StandardError=append:.../stderr.log` | **高**：unit 自带无限追加，若没有 logrotate 就会一直长 |
| `laiyipao/deploy/nginx/laiyipao-test.conf:30,49` | `access_log off;` | 低（access 不落盘）；`error_log` 仍未配 → 默认路径 |
| `augmentor/deploy/nginx/augmentor-test.conf:28` | `access_log off;` | 低（同上） |
| `oa4rust/backend/deploy/nginx.conf:22,35` | `error_log /var/log/nginx/error.log warn;`、`access_log /var/log/nginx/access.log main;` | 中：依赖系统 logrotate（通常已有） |

## 2. 服务器侧只读排查（请有权限的人执行，输出贴回）

```bash
# 0) 基线
df -h /

# 1) 目录级 Top（不跟随挂载点、不跨文件系统）
du -x -h -d 2 / 2>/dev/null | sort -rh | head -30

# 2) 任务点名的路径：大小 + 最近修改（判断是否仍在增长）
for p in /usr/local/xgdBI/logs <ROOT_HOME>/dbbackup /data/LLMAsst/log /usr/local/oa4rust /usr/local/laiyipao/logs /var/log/nginx /var/lib/pgsql /var/lib/postgresql; do
  [ -e "$p" ] && { echo "== $p"; du -sh "$p"; find "$p" -xdev -type f -printf '%TY-%Tm-%Td %TH:%TM %s %p\n' 2>/dev/null | sort -r | head -10; }
done

# 3) 已删除但被进程占用的文件（重启前不释放）
lsof +L1 2>/dev/null | head -30

# 4) 谁在写（最近 10 分钟仍在增长的文件）
find / -xdev -type f -mmin -10 -size +10M -printf '%s %p\n' 2>/dev/null | sort -rn | head -20

# 5) journal 大小
journalctl --disk-usage
```

判断口径：`du` 大且最近修改时间在新 → **仍在增长**；`lsof +L1` 有行 → 截断/重启对应服务才释放。

## 3. 我们自己的服务：最小防线（建议，未在服务器上执行）

### 3.1 laiyipao 的 systemd 日志（最高风险项）

`/etc/logrotate.d/laiyipao`：

```
/usr/local/laiyipao/logs/*.log {
    daily
    rotate 7
    maxsize 200M
    compress
    delaycompress
    missingok
    notifempty
    copytruncate
}
```

- `copytruncate`：服务不重启、不 reload 也能继续追加（`logrotate -d` 只演练，`logrotate -f` 立即切一次）。
- 语法检查：`logrotate -d /etc/logrotate.d/laiyipao`（dry-run，无错误即语法有效）。
- 验证：`logrotate -f /etc/logrotate.d/laiyipao` 后 `ls -l /usr/local/laiyipao/logs/`，并 `tail -c 200 /usr/local/laiyipao/logs/stdout.log` 确认服务仍在写。

### 3.2 nginx

- `laiyipao/deploy/nginx/laiyipao-test.conf` / `augmentor-test.conf`：access 已 `off`，给 `error_log /var/log/nginx/error.log warn;`（显式路径便于统一 logrotate）。
- `oa4rust/backend/deploy/nginx.conf`：沿用 `/var/log/nginx/*`，确认系统 logrotate 已有该条目（`grep -r nginx /etc/logrotate.d/`）。
- 语法：`nginx -t`；生效：`systemctl reload nginx`（不重启）。

### 3.3 journald 上限

`/etc/systemd/journald.conf.d/size-limit.conf`：

```
[Journal]
SystemMaxUse=2G
SystemKeepFree=2G
MaxRetentionSec=14day
```

- 校验：`systemd-analyze verify` 不适用于 conf.d；用 `journalctl --disk-usage` 前后对比 + `systemctl restart systemd-journald`（或 `journalctl --vacuum-size=2G` 立即回收）。

## 4. 其它项目的日志（只列证据与建议，交给用户决定）

| 路径 | 已知/待测 | 建议（不擅自删） |
|---|---|---|
| `/usr/local/xgdBI/logs` | captain 提到单个 8.3G 旧日志 | 用户确认后可 `truncate -s 0 <file>`（先确认无进程持有）或归档到外部存储；长期需 logrotate |
| `<ROOT_HOME>/dbbackup` | 备份目录（pgbackrest/pg_dump？） | 按保留策略清理旧备份；先确认最新一份可用 |
| `/data/LLMAsst/log/app.log` | 单文件日志 | 先 `du -sh` + `lsof` 看谁持有，再 truncate 或轮转 |
| `/usr/local/oa4rust` 备份目录 | 部署备份 | 保留最近 N 份，其余归档 |

**不要**直接 `rm` 正在被进程写的文件（空间不释放，且丢日志）；用 `truncate -s 0` 或 logrotate。

## 5. 可执行的磁盘水位检查（建议进 cron / 监控）

```bash
#!/usr/bin/env bash
# 磁盘水位守卫：根分区 >=90% 告警，>=95% 且关键日志超限时输出最该清理的 Top 项。
set -euo pipefail
THRESHOLD_WARN=90
THRESHOLD_CRIT=95
USE=$(df -P / | awk 'NR==2{gsub("%","",$5); print $5}')
echo "root usage: ${USE}%"
BIG=$(du -x -h -d 1 / 2>/dev/null | sort -rh | head -8)
if [ "$USE" -ge "$THRESHOLD_CRIT" ]; then
  echo "::error::根分区 ${USE}% (>= ${THRESHOLD_CRIT}%)"; echo "$BIG"; exit 2
elif [ "$USE" -ge "$THRESHOLD_WARN" ]; then
  echo "::warning::根分区 ${USE}% (>= ${THRESHOLD_WARN}%)"; echo "$BIG"; exit 1
fi
# 关键日志单项上限
for f in /usr/local/laiyipao/logs/stdout.log /usr/local/laiyipao/logs/stderr.log /data/LLMAsst/log/app.log; do
  [ -f "$f" ] || continue
  SZ=$(stat -c %s "$f")
  if [ "$SZ" -gt $((1024*1024*1024)) ]; then echo "::warning::$f = $((SZ/1024/1024))MB > 1G"; fi
done
```

建议 cron：`*/30 * * * * /usr/local/bin/disk-waterline.sh >> /var/log/disk-waterline.log 2>&1`（脚本自身日志也要 logrotate）。

## 6. 未完成（需服务器权限）

- `df -h` 前后对比、各目录实际大小与 mtime、增长源判定。
- `nginx -t`、`systemd-analyze verify`、`logrotate -d` 的实际输出。
- reload 后「日志仍正常写入」的实测。

有权限的人按 §2 采集数据后，我可以据此补全根因结论并给出最终配置。


## 7. 服务器实测证据与根因判定（2026-12-19，captain 采集）

> 采集原始数据（不打印地址/密钥）：`df -h /` → /dev/vda1 99G，82G used，13G avail，87%（清理前 97%，仅回收 3.1G）；
> `journalctl --disk-usage` → 38.4M（journal 不是大头）；
> `du` Top：/ 58G；/usr 31G（/usr/local 25G）；/data 8.7G（/data/postgres 7.6G）；/root 4.3G；/var 3.0G（/var/log 927M）；/www/pigsty 1.1G。
> 关键日志：/usr/local/laiyipao/logs 100K；/var/log/nginx 13M。

### 根因判定

1. **本次占满的主因不在 laiyipao/oa4rust**，而是其它项目无上限日志：
   - `Xgd_amd64` 进程仍持有**约 25G 已删除文件**（fd1/fd2 各 8.95G 指向已 rm 的 xgdBI 旧日志；fd3 16.8G 指向 `<ROOT_HOME>/logs/app-2026-08-05T08-24-03.320.log`）。
     **`df` 只有重启该进程后才释放这 25G** —— 这是当前 87% 占用里最大的一块，需用户/运维决定何时重启。
   - 最近 10 分钟仍在增长：`/data/etcd` WAL、`/data/postgres/pg-meta-17`（base + pgbouncer.log）、
     `/usr/local/sbhacs/logs/{stdout,sbhacs}.log`、`/usr/local/xgdBI/logs/xgd_service_check.log`、`/var/log/messages`。
2. **laiyipao 侧（这次没占满，但确实无上限）**：`laiyipao.service:17-18` 把 stdout/stderr append 到
   `/usr/local/laiyipao/logs/*.log`，没有 logrotate 上限（当前 100K，只是还没长）。这正是本单要加防线的原因。

### 需用户/运维决定（未擅自处理）

- 重启 `Xgd_amd64` 释放 ~25G；
- sbhacs / xgdBI 日志加轮转（先确认 owner）；
- `<ROOT_HOME>/dbbackup` 保留策略、`/data/LLMAsst/log/app.log` 与 `/usr/local/oa4rust` 备份的清理。

### 已入库的防线配置（服务器侧部署由运维执行）

- `laiyipao/deploy/logrotate/laiyipao`：`/usr/local/laiyipao/logs/*.log` 每日/200M 上限，保留 7 份，`copytruncate`（不重启服务）。
  校验命令（服务器）：`logrotate -d /etc/logrotate.d/laiyipao`。
- `laiyipao/deploy/journald/10-size-limit.conf`：`SystemMaxUse=2G`、`SystemKeepFree=2G`、`MaxRetentionSec=14day`。
  校验（服务器）：放到 `/etc/systemd/journald.conf.d/` 后 `systemctl restart systemd-journald && journalctl --disk-usage`。
- `laiyipao/deploy/scripts/disk-waterline.sh`：df 阈值（90 warn / 95 crit）+ du Top + 关键日志单项 1G 告警。
  本机可校验的部分已做：脚本为纯 bash；服务器侧建议 `bash -n` 后挂 cron。

### 未验证（仍是环境限制）

本执行环境是 Windows 开发机，无 logrotate/nginx/systemd，也无测试服务器访问权限：
`logrotate -d`、`nginx -t`、`systemd-analyze verify` 与 reload 后写入验证都只能在服务器上执行。
