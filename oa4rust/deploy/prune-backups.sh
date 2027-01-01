#!/usr/bin/env bash
# 部署后备份保留（测试服 /usr/local/oa4rust）。
#
# 保留策略（按 mtime 从新到旧）：
#   A 后端二进制   oa4rust.bak*                      保留 3
#   B web/h5 备份  web.old* web.bak* h5.bak* .bak-web-* .deploy-backup*   保留 2
#   C 暂存目录     .t6-staging*                      保留 1
#
# 安全约束：
#   - 只在 $ROOT 顶层匹配上述前缀；活跃文件（oa4rust 二进制、backend/、web/、h5/ 等）永不匹配。
#   - flock 独占：与正在进行的部署/其它清理互斥，拿不到锁就安静退出。
#   - 修改时间在 $GRACE_MIN 分钟内的条目视为可能仍在写入，一律跳过。
#   - 默认只报告；--apply 才删除。未匹配任何策略的条目只列出，不删除。
#
# 用法：prune-backups.sh [--apply] [--root DIR] [--grace-min N]
set -u -o pipefail

ROOT=/usr/local/oa4rust
APPLY=0
GRACE_MIN=15
while [ $# -gt 0 ]; do
  case "$1" in
    --apply) APPLY=1 ;;
    --root) ROOT=${2:?--root 需要目录}; shift ;;
    --grace-min) GRACE_MIN=${2:?--grace-min 需要数字}; shift ;;
    -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
    *) echo "未知参数: $1" >&2; exit 2 ;;
  esac
  shift
done
[ -d "$ROOT" ] || { echo "目录不存在: $ROOT" >&2; exit 2; }
# GRACE_MIN 必须是正整数，防止算术注入/无意义值
case "$GRACE_MIN" in
  ''|*[!0-9]*) echo "--grace-min 必须为正整数: $GRACE_MIN" >&2; exit 2 ;;
esac
[ "$GRACE_MIN" -gt 0 ] || { echo "--grace-min 必须 > 0: $GRACE_MIN" >&2; exit 2; }

exec 9>"$ROOT/.prune-backups.lock"
flock -n 9 || { echo "另一个清理/部署正在进行，跳过"; exit 0; }

LOCK_MTIME=$(stat -c %Y "$ROOT/.prune-backups.lock")
now=$(date +%s)

# 返回「组内按 mtime 新→旧、排除最近 GRACE_MIN 分钟」的条目，每行一个。
fresh_entries() {
  local pattern=$1
  local entry mtime
  for entry in "$ROOT"/$pattern; do
    [ -e "$entry" ] || [ -L "$entry" ] || continue
    mtime=$(stat -c %Y "$entry")
    if [ $((now - mtime)) -lt $((GRACE_MIN * 60)) ]; then
      echo "  [skip] 最近 ${GRACE_MIN} 分钟内修改，可能仍在写入: $entry" >&2
      continue
    fi
    printf '%s\t%s\n' "$mtime" "$entry"
  done
}

# 同一组可含多个前缀：合并后统一按 mtime 排序，再按组内保留数裁剪。
prune_multi() {
  local label=$1 keep=$2
  shift 2
  local pattern combined idx=0 entry
  for pattern in "$@"; do
    combined+=$(fresh_entries "$pattern")$'\n'
  done
  combined=$(printf '%s\n' "$combined" | grep -v '^$' | sort -rn | cut -f2-)
  [ -n "$combined" ] || return 0
  while IFS= read -r entry; do
    [ -n "$entry" ] || continue
    idx=$((idx + 1))
    if [ "$idx" -le "$keep" ]; then
      echo "[keep $idx/$keep] $label: $entry"
    elif [ "$APPLY" -eq 1 ]; then
      rm -rf -- "$entry" && echo "[del  ] $label: $entry"
    else
      echo "[would-del] $label: $entry"
    fi
  done <<< "$combined"
}

prune_multi A-backend 3 'oa4rust.bak*'
prune_multi B-web-h5 2 'web.old*' 'web.bak*' 'h5.bak*' '.bak-web-*' '.deploy-backup*'
prune_multi C-t6-staging 1 '.t6-staging*'

# 未被任何策略管理的条目：只报告（可能是旧命名/手工产物），交给运维决定。
echo "--- 未匹配策略、未处理 ---"
for entry in "$ROOT"/* "$ROOT"/.[!.]*; do
  [ -e "$entry" ] || [ -L "$entry" ] || continue
  base=$(basename -- "$entry")
  case "$base" in
    oa4rust.bak*|web.old*|web.bak*|h5.bak*|.bak-web-*|.deploy-backup*|.t6-staging*|.prune-backups.lock) ;;
    oa4rust|backend|web|h5|backups|cache|.deploy-staging|.deploy-secrets|.deploy-staging*) ;;
    *) echo "  $entry" ;;
  esac
done

[ "$APPLY" -eq 1 ] || echo "（预览模式，加 --apply 才会删除）"
exit 0
