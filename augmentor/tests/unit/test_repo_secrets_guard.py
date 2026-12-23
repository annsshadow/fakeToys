# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""仓库级秘密守卫（t292，依据 t290 落地卡）。

augmentor/tests/test_secrets_leak.py（t279）守的是 augmentor/ 子树；本文件守**整个仓库**：
真值（口令 / 域名 / DSN）与凭据形状一旦提交就是公开的。

规则（四项）：

1. **真值子串**：从 .local.keys（不入库）读键值原样比对；文件不存在 → 显式 skip，
   写明「0/1 条规则未执行」：**Skip 不等于通过**。
2. **PEM 私钥**：头 + base64 正文。
3. **root@IP 登录**。
4. **JWT 字面量**。

命中只打印「文件:行 ← 规则名」，**绝不打印值或片段**：片段本身可能就是真凭据，
而测试日志会被 CI 保存、被贴进 issue。

仓库根用 ``Path(__file__).resolve().parents[3]`` 推出（CI 的 cwd 是 augmentor/，
不能依赖当前目录）。
"""
import re
import subprocess
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[3]

# 真值的来源（不入库；存在几个读几个）。
SECRET_SOURCES = (
    "laiyipao/deploy/.local.keys",
    "augmentor/.local.keys",
    "augmentor/deploy/.local.keys",
)

# 文件级白名单：rel → {规则名: 理由}。只放行登记过的那条规则，同文件其它规则照样红。
FILE_ALLOW = {
    "oa4rust/backend/crates/auth/src/oidc.rs": {
        "JWT 字面量": "OIDC 测试夹具：VALID_TOKEN / EXPIRED_TOKEN 两个假 token（第 291-292 行）",
    },
    "oa4rust/backend/crates/signature/src/lib.rs": {
        "PEM 私钥": "签名测试夹具：TEST_PRIVATE_KEY 假密钥（第 823 行起，自签测试自证是夹具）",
    },
}

# 规则正则是自描述的：源码里这些写法本身不匹配自己（字符类不以 [ 开头等）。
CRED_RULES = [
    ("PEM 私钥", re.compile(r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----[\r\n]+[A-Za-z0-9+/=]{16,}")),
    ("root@IP 登录", re.compile(r"root@\d{1,3}\.\d{1,3}")),
    ("JWT 字面量", re.compile(r"eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}")),
]


def tracked_files() -> list[str]:
    """git 受跟踪文件的相对路径（POSIX 斜杠）。"""
    out = subprocess.run(
        ["git", "ls-files", "-z"], cwd=REPO_ROOT, capture_output=True, check=True,
        encoding="utf-8", errors="surrogateescape",
    ).stdout
    return [p for p in out.split("\0") if p]


def iter_tracked_text():
    """逐个产出 (rel, text)：跳过二进制与密钥来源本身。"""
    for rel in tracked_files():
        if rel.endswith(".local.keys"):
            continue
        p = REPO_ROOT / rel
        try:
            b = p.read_bytes()
        except OSError:
            continue
        if b"\0" in b[:8192]:
            continue
        yield rel, b.decode("utf-8", "replace")


def local_secrets() -> dict[str, str]:
    """从 .local.keys 读真值（键 → 值，原样）。没有文件/没解析出 → 空 dict。"""
    secrets: dict[str, str] = {}
    for rel in SECRET_SOURCES:
        p = REPO_ROOT / rel
        if not p.is_file():
            continue
        for line in p.read_text(encoding="utf-8", errors="replace").splitlines():
            line = line.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            k, v = line.split("=", 1)
            k, v = k.strip(), v.strip()
            if v:
                secrets[k] = v
    return secrets


def _line_of(text: str, off: int) -> int:
    return text.count("\n", 0, off) + 1


def _allowed(rel: str, rule: str) -> bool:
    return rule in FILE_ALLOW.get(rel, {})


def hits_in(rel: str, text: str) -> list[str]:
    """该文件的命中（每条规则每文件只报第一处「文件:行 ← 规则名」）。"""
    hits: list[str] = []
    for rule, rex in CRED_RULES:
        if _allowed(rel, rule):
            continue
        m = rex.search(text)
        if m:
            hits.append(f"{rel}:{_line_of(text, m.start())} ← {rule}")
    return hits


def test_no_secret_values_in_repo():
    secrets = local_secrets()
    if not secrets:
        pytest.skip(
            "[secrets-guard] 真值子串扫描 0/1 条规则未执行（Skip ≠ 通过）："
            "laiyipao/deploy/.local.keys 与 augmentor 的 .local.keys 都不存在或没解析出真值；"
            "CI 上就是这样。凭据形状规则不受影响，见 test_no_credential_shapes_in_repo。"
        )
    hits = []
    for rel, text in iter_tracked_text():
        for name, val in secrets.items():
            if len(val) >= 8 and val in text:
                hits.append(f"{rel} ← 含有 .local.keys 的 {name}")
    assert not hits, (
        f"仓库里有 {len(hits)} 处真值（口令 / 域名 / DSN 等）：\n  "
        + "\n  ".join(hits)
        + "\n这些值来自 .local.keys（不入库）。一旦推上去就是公开的，必须立刻轮换并清干净。"
    )


def test_no_credential_shapes_in_repo():
    hits: list[str] = []
    for rel, text in iter_tracked_text():
        hits += hits_in(rel, text)
    assert not hits, (
        f"仓库里有 {len(hits)} 处凭据形状：\n  "
        + "\n  ".join(hits)
        + "\n测试夹具请登记白名单并注明理由；真实凭据必须移除并轮换。"
    )


def test_file_allow_entries_are_live():
    """白名单不得过期：登记的文件必须存在，且确实命中该规则（否则删掉条目）。"""
    for rel, rules in FILE_ALLOW.items():
        p = REPO_ROOT / rel
        assert p.is_file(), f"白名单文件不存在：{rel}"
        text = p.read_bytes().decode("utf-8", "replace")
        for rule in rules:
            rex = dict(CRED_RULES)[rule]
            assert rex.search(text), f"白名单条目已过期（文件里不再命中该规则）：{rel} ← {rule}"
