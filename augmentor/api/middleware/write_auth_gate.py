# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""写请求的传输与来源判据（A347 / t164）

`api/deps.py::verify_api_key` 的既有约定是：没设 ``AUGMENTOR_API_KEY`` 就不校验，
零配置可用（A347）。出厂 ``web.host`` 改前默认 ``0.0.0.0``，容器 CMD 也显式
``--host 0.0.0.0`` ⇒ 「改配置 / 删数据 / 清备份 / 回滚版本 / 发起增强」这一族写操作
在默认部署上是**全网卡匿名可达**，只有一条启动告警守着。

这一层不取消零配置可用，而是把它**收回到本地**，并按「谁真的在连」判定：

- **连接对端**（ASGI ``scope["client"]``）是回环地址 / ASGI 测试夹具 ⇒ 本机；
  其余地址（含同机反代的另一侧、Docker 发布的端口）都按远端处理。
  改前判的是 ``scope["server"]``（连接**本地侧**地址）⇒ 同机 nginx 反代时本地侧
  恒为回环，远端客户端被误当成本机。
- **不自己解析 X-Forwarded-For**：那条头是自报的，换值就能伪造来源。跑在反代后面
  请用 uvicorn ``--proxy-headers --forwarded-allow-ips=...``，由服务器在信任的代理上
  改写 ``scope["client"]``（默认只信任 127.0.0.1 的代理）。
- 未设密钥时，远端匿名写一律 ``403``（文案给出两条出路）；设了密钥时，远端写请求
  即使某条路由漏挂依赖，本层也自己验 ``X-API-Key``（``401``），兜住挂载盲区。

同一层还管**来源**（CSRF / DNS rebinding）：本 API 不用 cookie，防护不靠 SameSite，
而是：

- ``Host`` 必须是本机名（localhost / 回环 / 私有网段 IP 字面量 / 显式配置）——
  DNS rebinding 的攻击页无论怎么重新解析，浏览器发出的 Host 仍是攻击者的域名；
- 带 ``Origin`` 时必须是同源（scheme+host+port 全等，t251）、跨主机的回环开发源
  或 ``web.cors_origins`` 白名单（字面量 ``null`` 拒绝）；没有 ``Origin`` 但有
  ``Referer`` 时按其源判；
- 两者都没有且 ``Sec-Fetch-Site: cross-site`` ⇒ 拒；
- 可选 ``AUGMENTOR_REQUIRE_CUSTOM_HEADER=1`` 强制 ``X-Requested-With: XMLHttpRequest``。

反代域名请加进 ``web.cors_origins``（前端源），或直接同源访问。TLS 在反代处终止时
请求的 scheme 由代理头决定：请开 uvicorn ``--proxy-headers``，否则 https 页面的
同源写会被判成「协议不同」而拒绝。
"""

import ipaddress
import os
from typing import Iterable, Optional, Tuple
from urllib.parse import urlsplit

from starlette.datastructures import Headers
from starlette.responses import JSONResponse

from api import deps

WRITE_METHODS = frozenset({"POST", "PUT", "PATCH", "DELETE"})

# ASGI 测试夹具（httpx/TestClient）写进 `scope["client"]` 的固定主机名。
_TEST_CLIENT_HOSTS = frozenset({"", "testclient", "localhost", "testserver"})

# 允许的 Host 名字（不带端口、小写）。空串 = 请求没带 Host（HTTP/1.0 或测试夹具）。
_LOOPBACK_HOSTNAMES = frozenset({"", "localhost", "testserver", "127.0.0.1", "::1"})

# Origin 省略端口时的协议默认端口（t251：同源判定要比端口，不能只比主机名）
_DEFAULT_PORTS = {"http": 80, "https": 443}

API_PREFIX = "/api/"

#: 强制自定义头的开关与取值（防跨站「简单请求」表单提交）
CUSTOM_HEADER_ENV = "AUGMENTOR_REQUIRE_CUSTOM_HEADER"
CUSTOM_HEADER_NAME = "x-requested-with"
CUSTOM_HEADER_VALUE = "XMLHttpRequest"


def is_trusted_client(client: Optional[Tuple[str, int]]) -> bool:
    """请求是不是从「只有本机才够得着」的一侧发起的

    ``scope["client"]`` 是**连接对端地址**，由 ASGI 服务器写。它不能由请求头伪造：
    uvicorn 只在 ``--proxy-headers`` 且对端在 ``--forwarded-allow-ips`` 内时才按
    ``X-Forwarded-For`` 改写它（默认只信任 127.0.0.1 的代理）。

    与改前判 ``scope["server"]`` 的差别（本轮的核心）：同一个请求
    「nginx(127.0.0.1) 反代一个公网客户端」，本地侧是回环、对端是公网 ⇒
    旧判据放行、新判据拒绝。

    Args:
        client: ``scope.get("client")``，形如 ``(host, port)``；None 表示 ASGI
            服务器没有给出对端地址（Unix 套接字、手工构造的 scope）⇒ 不可判定
            即不信任（t251 fail-closed），套接字部署需要设密钥

    Returns:
        是否按本机来源放行
    """
    if client is None:
        return False
    host = str(client[0] if client else "")
    if host in _TEST_CLIENT_HOSTS:
        return True
    try:
        return ipaddress.ip_address(host.strip("[]")).is_loopback
    except ValueError:
        # 主机名而不是 IP（unix 套接字名等）：认不出就是不可信，放行等于把这一层
        # 变成装饰。
        return False


def split_host_port(host_header: Optional[str]) -> Tuple[str, Optional[int]]:
    """``Host`` 头拆成 ``(主机名, 端口)``

    Args:
        host_header: 原始 ``Host`` 头（``host``、``host:port``、``[::1]:port``）

    Returns:
        ``(小写主机名, 端口)``；没有端口或端口不是数字时端口为 None
    """
    raw = (host_header or "").strip().lower()
    if raw.startswith("["):
        end = raw.find("]")
        if end == -1:
            return raw, None
        rest = raw[end + 1:]
        port = int(rest[1:]) if rest.startswith(":") and rest[1:].isdigit() else None
        return raw[1:end], port
    if raw.count(":") == 1:
        name, _, maybe = raw.partition(":")
        return name, int(maybe) if maybe.isdigit() else None
    return raw, None


def host_name(host_header: Optional[str]) -> str:
    """``Host`` 头的主机部分（去端口、去 IPv6 方括号、小写）

    Args:
        host_header: 原始 ``Host`` 头

    Returns:
        主机名；空头返回空串
    """
    return split_host_port(host_header)[0]


def is_local_hostname(name: str) -> bool:
    """主机名是不是「本机可达」的那一类：本机名，或回环 / 私有 / 链路本地 IP 字面量

    DNS rebinding 的攻击者只能控制一个**域名**：浏览器发出的 Host 永远是那个域名，
    重新解析只改它此刻指向的 IP。所以「只认 IP 字面量与 localhost」就足以把攻击页
挡在门外，而局域网用户直接访问 ``http://192.0.2.10:8000``（文档示例地址，IP 字面量）照常。

    Args:
        name: `host_name` 归一化后的主机名

    Returns:
        是否按本机/局域网主机名放行
    """
    if name in _LOOPBACK_HOSTNAMES:
        return True
    try:
        ip = ipaddress.ip_address(name)
    except ValueError:
        return False
    return ip.is_loopback or ip.is_private or ip.is_link_local


def is_loopback_hostname(name: str) -> bool:
    """主机名是不是回环/本机名（用于跨主机 Origin 例外，不含私网/链路本地 IP）

    Host 白名单允许局域网 IP 字面量直访，但 Origin 的跨主机例外不能照搬：
    同局域网的攻击页（如 ``http://192.0.2.10``）可发无需预检的简单表单 POST
    到 ``Host: 127.0.0.1``，绕过匿名写门。跨主机开发只放行回环源。

    Args:
        name: `host_name` / `origin_host` 归一化后的主机名

    Returns:
        是否属于回环主机名或本机名
    """
    if name in _LOOPBACK_HOSTNAMES:
        return True
    try:
        return ipaddress.ip_address(name).is_loopback
    except ValueError:
        return False


def allowed_host_names(extra_hosts: Iterable[str] = ()) -> frozenset:
    """Host 白名单 = 本机名族 ∪ 显式配置的主机名

    Args:
        extra_hosts: ``web.host`` 与 ``web.cors_origins`` 里的主机名

    Returns:
        归一化后的主机名集合
    """
    return frozenset(
        name
        for name in (host_name(h) for h in extra_hosts)
        if name
    )


def is_allowed_host(host_header: Optional[str], extra_hosts: Iterable[str] = ()) -> bool:
    """``Host`` 头是否在白名单内（DNS rebinding 的核心判据）

    Args:
        host_header: 原始 ``Host`` 头
        extra_hosts: 额外允许的主机名（部署显式声明的反代域名等）

    Returns:
        是否放行
    """
    name = host_name(host_header)
    return is_local_hostname(name) or name in allowed_host_names(extra_hosts)


def origin_parts(origin: Optional[str]) -> Optional[Tuple[str, str, int]]:
    """``Origin`` 拆成 ``(协议, 主机名, 端口)``；省略端口时按协议补默认值

    Args:
        origin: 形如 ``http://host:port`` 的源（Referer 是完整 URL）

    Returns:
        ``(scheme, host, port)``；解析不出 http(s) 源时返回 None（含字面量 ``null``）
    """
    raw = (origin or "").strip()
    if not raw or raw.lower() == "null":
        return None
    try:
        parts = urlsplit(raw)
        port = parts.port
    except ValueError:
        return None
    if parts.scheme not in _DEFAULT_PORTS or not parts.hostname:
        return None
    if port is None:
        port = _DEFAULT_PORTS[parts.scheme]
    return parts.scheme, parts.hostname.lower(), port


def origin_host(origin: Optional[str]) -> Optional[str]:
    """``Origin`` / ``Referer`` 的主机部分

    Args:
        origin: 形如 ``http://host:port`` 的源（Referer 是完整 URL）

    Returns:
        小写主机名；解析不出 http(s) 源时返回 None（含字面量 ``null``）
    """
    parts = origin_parts(origin)
    return parts[1] if parts is not None else None


def is_allowed_origin(
    origin: Optional[str],
    host_header: Optional[str],
    extra_origins: Iterable[str] = (),
    scheme: Optional[str] = None,
) -> bool:
    """来源是否可信：白名单、跨主机的回环开发源、或与 Host 完整同源

    同源按 **scheme + host + port** 三项全等判（t251）：只比主机名会放过
    ``Origin: http://127.0.0.1:9999`` 配 ``Host: 127.0.0.1:8000`` 的错端口组合。

    Args:
        origin: ``Origin`` 头（或由 ``Referer`` 推出的源）
        host_header: 同一请求的 ``Host`` 头
        extra_origins: ``web.cors_origins`` 白名单
        scheme: 请求自身的协议（``scope["scheme"]``）；None 时同源判定只比主机+端口

    Returns:
        是否放行
    """
    parts = origin_parts(origin)
    if parts is None:
        return False
    o_scheme, o_host, o_port = parts
    normalized = (origin or "").strip().rstrip("/").lower()
    if normalized in {o.strip().rstrip("/").lower() for o in extra_origins}:
        return True
    h_host, h_port = split_host_port(host_header)
    if o_host == h_host:
        if h_port is None:
            h_port = _DEFAULT_PORTS.get(scheme or o_scheme)
        if o_port != h_port:
            return False
        return scheme is None or o_scheme == scheme
    # 主机不同：只保留「两边都是回环/本机名」的开发组合（vite 5173 经反代改 Host 到 8000）。
    # 私网/链路本地 IP 不得走这条例外：局域网页面可用简单表单 POST 打回环 Host（CSRF）。
    # 端口是否相等不在此判：跨主机的回环开发本来就不同端口；残余风险见台账 §5。
    return is_loopback_hostname(o_host) and is_loopback_hostname(h_host)


def _referer_origin(referer: Optional[str]) -> Optional[str]:
    """把 ``Referer`` 折成 ``scheme://netloc`` 形式的源"""
    raw = (referer or "").strip()
    try:
        parts = urlsplit(raw)
    except ValueError:
        return None
    if parts.scheme not in ("http", "https") or not parts.netloc:
        return None
    return f"{parts.scheme}://{parts.netloc}"


class WriteTransportGate:
    """写请求的传输、密钥与来源闸（装在 CORS 之内、限流之外）"""

    def __init__(self, app, config=None):
        """初始化中间件

        Args:
            app: 下游 ASGI 应用
            config: ``WebConfig``（读 ``host`` 与 ``cors_origins``）；None 时只认本机名
        """
        self.app = app
        self.config = config

    def _extra_hosts(self) -> list:
        if self.config is None:
            return []
        hosts = [self.config.host]
        hosts += [urlsplit(o).hostname or "" for o in self.config.cors_origins]
        return hosts

    def _extra_origins(self) -> list:
        return list(self.config.cors_origins) if self.config is not None else []

    def _rejection(self, scope, headers: Headers):
        """判一次写请求

        Returns:
            None 表示放行；否则 ``(status, detail)``
        """
        client = scope.get("client")
        trusted = is_trusted_client(client)
        host = headers.get("host")

        if not deps.api_key_required():
            if not trusted:
                return 403, (
                    f"未设置 {deps.API_KEY_ENV}：写操作只允许从本机（回环）访问，"
                    f"而本连接的对端地址是 {client}。"
                    "请设置该环境变量后由客户端携带 X-API-Key，"
                    "或把服务绑到回环地址（web.host: 127.0.0.1）。"
                )
        elif not trusted:
            # 路由依赖之外的第二道：某条写路由漏挂 verify_api_key 时仍然 401。
            # 对端不是本机时才验，避免本机开发（依赖负责 401）被重复判。
            supplied = headers.get("x-api-key")
            if not deps.api_key_matches(supplied):
                return 401, "缺少或无效的 X-API-Key"

        if not is_allowed_host(host, self._extra_hosts()):
            return 403, (
                f"Host {host!r} 不在允许的主机名列表内：写请求只接受本机名 / "
                "私有网段 IP 字面量，或 web.cors_origins 里显式声明的域名"
                "（防 DNS rebinding）。"
            )

        origin = headers.get("origin")
        referer = headers.get("referer")
        scheme = scope.get("scheme")
        if origin is not None:
            if not is_allowed_origin(origin, host, self._extra_origins(), scheme):
                return 403, (
                    f"来源 {origin!r} 不是同源、不是本机源，也不在 web.cors_origins "
                    "白名单内（防跨站请求伪造）。"
                )
        elif referer:
            derived = _referer_origin(referer)
            if not is_allowed_origin(derived, host, self._extra_origins(), scheme):
                return 403, (
                    f"Referer 来源 {derived!r} 不是同源、不是本机源，也不在 "
                    "web.cors_origins 白名单内（防跨站请求伪造）。"
                )
        elif (headers.get("sec-fetch-site") or "").lower() == "cross-site":
            return 403, "跨站写请求既没有 Origin 也没有 Referer，无法核验来源。"

        if os.environ.get(CUSTOM_HEADER_ENV) == "1" and (
            headers.get(CUSTOM_HEADER_NAME) != CUSTOM_HEADER_VALUE
        ):
            return 403, (
                f"本服务要求自定义头 {CUSTOM_HEADER_NAME}: {CUSTOM_HEADER_VALUE}"
                f"（{CUSTOM_HEADER_ENV}=1）。"
            )

        return None

    async def __call__(self, scope, receive, send):
        """写请求先过本闸，其余原样下传

        Args:
            scope: ASGI 连接范围
            receive: 接收消息的可等待函数
            send: 发送消息的可等待函数
        """
        if not (
            scope["type"] == "http"
            and scope["method"] in WRITE_METHODS
            and str(scope.get("path", "")).startswith(API_PREFIX)
        ):
            await self.app(scope, receive, send)
            return

        rejection = self._rejection(scope, Headers(scope=scope))
        if rejection is None:
            await self.app(scope, receive, send)
            return

        status, detail = rejection
        await JSONResponse(status_code=status, content={"detail": detail})(
            scope, receive, send
        )


__all__ = [
    "API_PREFIX",
    "CUSTOM_HEADER_ENV",
    "WRITE_METHODS",
    "WriteTransportGate",
    "allowed_host_names",
    "host_name",
    "is_allowed_host",
    "is_allowed_origin",
    "is_local_hostname",
    "is_loopback_hostname",
    "is_trusted_client",
    "origin_host",
    "origin_parts",
    "split_host_port",
]
