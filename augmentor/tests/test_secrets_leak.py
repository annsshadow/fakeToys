# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""augmentor 秘密泄漏守卫（t279，依据 t273 M2）。

这个仓库是开源的：真值（口令 / 域名 / DSN）一旦提交就是公开的。
本守卫扫描 git 跟踪与待提交的 augmentor/ 文件，规则：

1. **真值子串**：从 augmentor/.local.keys、augmentor/deploy/.local.keys
   （不入库）读出键值，原样做子串比对。文件不存在（CI 上就是这样）→
   显式 skip 并写明「0/1 条规则未执行」：**Skip 不等于通过**。
2. **凭据形状**：PEM 私钥（头 + base64 正文）、root@IP 登录、JWT 字面量、
   私钥文件路径、已知服务的高熵 token 前缀。这些在仓库里没有合法用途。
3. **IP 字面量**：只允许 loopback / 0.0.0.0 / 私网 / 链路本地 / CGNAT /
   RFC 5737 文档段；其余（公网 IP）一律红。
4. **IP:端口映射**：主机只允许 loopback 或 RFC 5737 占位段。
5. **URL 主机**：只允许 loopback、<占位符>、example.* 与登记的公开厂商端点；
   web/package-lock.json 是生成的锁文件（全是公开注册表地址），整文件豁免。

失败信息只给「文件:行 ← 规则名」，**绝不回传命中片段**：片段本身可能就是
真凭据，而测试日志会被 CI 保存、被贴进 issue。

本文件也在自己的射程内：所有示例形状都在运行时拼接（见各正则的写法），
注释里不写完整的私钥 / token / 主机地址。
"""
import ipaddress
import re
import subprocess
from pathlib import Path

import pytest

AUGMENTOR_DIR = Path(__file__).resolve().parent.parent
REPO_ROOT = AUGMENTOR_DIR.parent

# 整文件豁免：rel → 理由（逐条写明为什么它不是泄露）。
FILE_EXEMPT = {
    "augmentor/web/package-lock.json": "npm 生成的锁文件，内容全是公开注册表 / 依赖主页地址，无人工值",
}

# 规则级白名单：rel → 理由（只对该文件的该规则生效）。
RULE_ALLOW = {
    ("augmentor/tests/unit/test_rate_limit.py", "IP 字面量"): "限流用例里伪造的客户端地址，不是真实主机",
}

# 公开的厂商 API 端点与测试夹具公开数据源：产品代码的默认值就是它们，不是部署地址。
URL_HOST_ALLOW = {
    # 公开的模型厂商 API 端点：产品代码与出厂配置的默认值就是它们，不是部署地址。
    "aip.baidubce.com",
    "api.anthropic.com",
    "api.openai.com",
    "generativelanguage.googleapis.com",
    # 文档 / 用例里被引用作示例的主机（cleaner 的 URL 剥离示例、cors 子串匹配反例）。
    "a.com",
    "api.corp",
    # 测试夹具里的公开学术存档源与 OOXML 标准命名空间。
    "scholar.archive.org",
    "schemas.openxmlformats.org",
}

CRED_RULES = [
    ("PEM 私钥", re.compile(r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----[\r\n]+[A-Za-z0-9+/=]{16,}")),
    ("root@IP 登录", re.compile(r"root@\d{1,3}\.\d{1,3}")),
    ("JWT 字面量", re.compile(r"eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}")),
    ("私钥路径", re.compile(r"\.ssh/(?:id_[A-Za-z0-9]+|[A-Za-z0-9_.-]+\.(?:pem|p12|ppk))")),
    ("高熵 token", re.compile(
        r"(?:gh[pousr]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{22,}|xox[baprs]-[A-Za-z0-9-]{10,}"
        r"|AKIA[0-9A-Z]{16}|sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{35}|glpat-[A-Za-z0-9_-]{20,}|npm_[A-Za-z0-9]{36})"
    )),
]

IPV4_RE = re.compile(r"(?<![0-9.])(?:\d{1,3}\.){3}\d{1,3}(?![0-9.])")
IP_PORT_RE = re.compile(r"(?<![0-9.])((?:\d{1,3}\.){3}\d{1,3}):(\d{2,5})(?![0-9])")
URL_RE = re.compile(r"https?://([^/\s\"'`)\]<>]+)")

# 允许出现的网段：loopback 之外只放行不会指向真实主机的段（私网 / 链路本地 /
# CGNAT / RFC 5737 文档段）。公网 IP 不在其中。
ALLOWED_NETS = [ipaddress.IPv4Network(n) for n in (
    "127.0.0.0/8", "10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16",
    "169.254.0.0/16", "100.64.0.0/10",
    "192.0.2.0/24", "198.51.100.0/24", "203.0.113.0/24",  # RFC 5737 文档段
)]


def tracked_augmentor_files() -> list[str]:
    """git ls-files（含未跟踪未忽略）里属 augmentor/ 的相对路径（POSIX 斜杠）。"""
    out = subprocess.run(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        cwd=REPO_ROOT, capture_output=True, check=True,
        encoding="utf-8", errors="surrogateescape",
    ).stdout
    rels = [p for p in out.split("\0") if p]
    return [r for r in rels if r.startswith("augmentor/")]


def iter_tracked_text():
    """逐个产出 (rel, text)：跳过二进制、豁免文件与密钥来源本身。"""
    for rel in tracked_augmentor_files():
        if rel in FILE_EXEMPT or rel.endswith(".local.keys"):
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
    for rel in ("augmentor/.local.keys", "augmentor/deploy/.local.keys"):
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


def _ip_allowed(ip: str) -> bool:
    try:
        addr = ipaddress.IPv4Address(ip)
    except ValueError:
        return True  # 不是合法地址（如 1.2.3.4.5 之类的片段）不算
    if addr.is_unspecified or addr.is_loopback:
        return True
    return any(addr in net for net in ALLOWED_NETS)


def _url_host_allowed(host: str) -> bool:
    h = host.lower().rstrip(".,，。；;、)）】」》")
    if not h or h.startswith(("<", "$", "{")):
        return True  # 占位符 / 变量
    if h == "localhost" or h.startswith("127."):
        return True
    if "." not in h:
        return True  # 无点主机名：本地 / 容器服务名
    if IPV4_RE.fullmatch(h):
        return _ip_allowed(h)
    if h.endswith((".example.com", ".example.org", ".example.net", ".example")) or h.startswith("example."):
        return True
    return h in URL_HOST_ALLOW


def _allowed_by_rule(rel: str, rule: str) -> bool:
    return (rel, rule) in RULE_ALLOW


def hits_in(rel: str, text: str) -> list[str]:
    """返回该文件的命中（规则每文件只报第一处「文件:行 ← 规则名」）。"""
    hits: list[str] = []
    for rule, rex in CRED_RULES:
        if _allowed_by_rule(rel, rule):
            continue
        m = rex.search(text)
        if m:
            hits.append(f"{rel}:{_line_of(text, m.start())} ← {rule}")
    rule = "IP 字面量"
    if not _allowed_by_rule(rel, rule):
        for m in IPV4_RE.finditer(text):
            if not _ip_allowed(m.group()):
                hits.append(f"{rel}:{_line_of(text, m.start())} ← {rule}")
                break
    rule = "IP:端口映射"
    if not _allowed_by_rule(rel, rule):
        for m in IP_PORT_RE.finditer(text):
            ip = m.group(1)
            try:
                addr = ipaddress.IPv4Address(ip)
            except ValueError:
                continue
            doc = any(addr in ipaddress.IPv4Network(n) for n in ("192.0.2.0/24", "198.51.100.0/24", "203.0.113.0/24"))
            if not (addr.is_loopback or doc):
                hits.append(f"{rel}:{_line_of(text, m.start())} ← {rule}")
                break
    rule = "URL 主机"
    if not _allowed_by_rule(rel, rule):
        for m in URL_RE.finditer(text):
            host = m.group(1).rsplit(":", 1)[0] if m.group(1).count(":") == 1 else m.group(1)
            if not _url_host_allowed(host):
                hits.append(f"{rel}:{_line_of(text, m.start())} ← {rule}")
                break
    return hits


def test_no_real_secret_values():
    secrets = local_secrets()
    if not secrets:
        pytest.skip(
            "[secrets-guard] 真值子串扫描 0/1 条规则未执行（Skip ≠ 通过）："
            "augmentor/.local.keys 与 augmentor/deploy/.local.keys 不存在或没解析出真值；"
            "CI 上就是这样。凭据形状 / IP / URL 守卫不受影响，见其余用例。"
        )
    hits = []
    for rel, text in iter_tracked_text():
        for name, val in secrets.items():
            if len(val) >= 8 and val in text:
                hits.append(f"{rel} ← 含有 .local.keys 的 {name}")
    assert not hits, (
        f"augmentor 里有 {len(hits)} 处真值（口令 / 域名 / DSN 等）：\n  "
        + "\n  ".join(hits)
        + "\n这些值来自 .local.keys（不入库）。一旦推上去就是公开的，必须立刻轮换并清干净。"
    )

def test_no_infra_identifiers():
    hits: list[str] = []
    for rel, text in iter_tracked_text():
        hits += hits_in(rel, text)
    assert not hits, (
        f"augmentor 里有 {len(hits)} 处定位信息 / 凭据形状：\n  "
        + "\n  ".join(hits)
        + "\n请改成占位符（<YOUR_TEST_DOMAIN> / <TEST_HOST> / <TOKEN>）或登记白名单并写明理由。"
    )
