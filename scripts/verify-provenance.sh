#!/usr/bin/env bash
# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# SLSA provenance 验证入口（P2-2 的 verify 侧）。
#
# 生成侧：.github/workflows/ai-platform-cd.yml 的 tag 发布轨用
# `actions/attest-build-provenance` 给推送的镜像 digest 出 GitHub 原生 attestation
# （见 docs/work/oa4rust/notes/2026-12-19-009-slsa-provenance.md）。
#
# 本脚本只做验证，不改任何产物：
#   scripts/verify-provenance.sh --image ghcr.io/<owner>/ai-data-platform@sha256:<digest>
#   scripts/verify-provenance.sh --file dist/oa4rust-release.tar.gz
#   scripts/verify-provenance.sh --dry-run --image ...
#
# 校验内容（gh attestation verify）：
#   - attestation 的签名者必须是本仓库的 workflow（--repo 绑定身份）；
#   - subject 的 digest 与传入的镜像/文件一致。
# 需要：gh（已登录 repo 权限）与网络；CI 里用 `GH_TOKEN`。
set -euo pipefail

repo="${GITHUB_REPOSITORY:-}"
subject=""
kind=""
dry_run=0

usage() {
  sed -n '2,26p' "$0" | sed 's/^# \{0,1\}//'
  exit "${1:-0}"
}

while [ $# -gt 0 ]; do
  case "$1" in
    --image) kind="image"; subject="${2:-}"; shift 2 ;;
    --file) kind="file"; subject="${2:-}"; shift 2 ;;
    --repo) repo="${2:-}"; shift 2 ;;
    --dry-run) dry_run=1; shift ;;
    -h|--help) usage 0 ;;
    *) echo "未知参数：$1" >&2; usage 1 ;;
  esac
done

if [ -z "$kind" ] || [ -z "$subject" ]; then
  echo "必须给 --image <ref@digest> 或 --file <path>" >&2
  exit 1
fi
if [ -z "$repo" ]; then
  echo "缺少仓库身份：设 GITHUB_REPOSITORY=<owner>/<repo> 或传 --repo" >&2
  exit 1
fi

if [ "$kind" = "image" ]; then
  case "$subject" in
    *@sha256:*) : ;;
    *) echo "镜像必须是 digest 形式（tag 可变，attestation 绑的是 digest）：$subject" >&2; exit 1 ;;
  esac
  cmd=(gh attestation verify "oci://${subject}" --repo "$repo")
else
  cmd=(gh attestation verify "$subject" --repo "$repo")
fi

if [ "$dry_run" = "1" ]; then
  echo "[dry-run] ${cmd[*]}"
  exit 0
fi

command -v gh >/dev/null 2>&1 || { echo "未安装 gh（https://cli.github.com/）" >&2; exit 1; }
gh auth status >/dev/null 2>&1 || { echo "gh 未登录：先 gh auth login（或设 GH_TOKEN）" >&2; exit 1; }

echo "验证 ${kind} 的 provenance：${subject}（repo=${repo}）"
"${cmd[@]}"
echo "OK：attestation 签名者与 subject digest 均匹配"
