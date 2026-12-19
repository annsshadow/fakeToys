#!/usr/bin/env bash
# 磁盘水位守卫（t493）：根分区 90% 告警 / 95% 严重，并给出最该清理的 Top 项。
# 只读，不删除任何文件。建议 cron：*/30 * * * * /usr/local/bin/disk-waterline.sh
set -euo pipefail
THRESHOLD_WARN=90
THRESHOLD_CRIT=95

USE=$(df -P / | awk 'NR==2{gsub("%","",$5); print $5}')
echo "root usage: ${USE}%"
BIG=$(du -x -h -d 1 / 2>/dev/null | sort -rh | head -8)

if [ "${USE}" -ge "${THRESHOLD_CRIT}" ]; then
  echo "::error::根分区 ${USE}% (>= ${THRESHOLD_CRIT}%)"
  echo "${BIG}"
  exit 2
elif [ "${USE}" -ge "${THRESHOLD_WARN}" ]; then
  echo "::warning::根分区 ${USE}% (>= ${THRESHOLD_WARN}%)"
  echo "${BIG}"
  exit 1
fi

# 已删除但仍被进程占用的空间（重启对应进程才会释放）。
DELETED=$(lsof +L1 2>/dev/null | awk 'NR>1 && $7+0 > 1073741824 {print $7, $1, $10}' | head -5 || true)
if [ -n "${DELETED}" ]; then
  echo "::warning::有 >1G 的已删除文件仍被进程占用（需重启对应进程释放）："
  echo "${DELETED}"
fi

# 关键日志单项上限。
for f in /usr/local/laiyipao/logs/stdout.log /usr/local/laiyipao/logs/stderr.log; do
  [ -f "${f}" ] || continue
  SZ=$(stat -c %s "${f}")
  if [ "${SZ}" -gt $((1024*1024*1024)) ]; then
    echo "::warning::${f} = $((SZ/1024/1024))MB > 1G"
  fi
done
