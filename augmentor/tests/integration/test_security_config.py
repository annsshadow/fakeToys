# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t164 默认安全配置：绑定回环、空白密钥、CORS 收紧、启动拒绝

三条判据各自的「改前」：

1. `WebConfig.host` 出厂默认 `0.0.0.0` ⇒ 零配置部署把写操作交给整个网卡。
2. `AUGMENTOR_API_KEY` 设成空白串时 `api_key_required()` 当「未设置」处理
   （`.strip()` 后为假）⇒ 一个手滑的 `AUGMENTOR_API_KEY=` 静默关掉鉴权。
3. `web.cors_origins: ["*"]` 被接受 ⇒ 任意站点可跨源读写本 API。
"""

import json
import re
from pathlib import Path

import pytest
import yaml

from augmentor.config import WebConfig, load_config

AUGMENTOR_ROOT = Path(__file__).resolve().parents[2]


def _assert_compose_binding(path):
    """t316①：没有可断言的服务就显式 skip（不算通过）；有服务就断言端口与密钥口径"""
    text = path.read_text(encoding="utf-8")
    compose = yaml.safe_load(text) or {}
    api = (compose.get("services") or {}).get("api")
    if not isinstance(api, dict):
        pytest.skip(f"{path.name} 里没有 api 服务（只有注释/变量时守卫无从断言）⇒ 显式跳过，不算通过")
    ports = [str(p) for p in api.get("ports") or []]
    assert any(p.endswith(":8000") for p in ports), (
        f"api 服务必须把容器 8000 端口发布出去（uvicorn 的监听处），实际 ports={ports}")
    key_lines = [line.strip() for line in text.splitlines()
                 if not line.strip().startswith("#") and "AUGMENTOR_API_KEY" in line]
    for line in key_lines:
        assert re.search(r"AUGMENTOR_API_KEY:\s*\$\{AUGMENTOR_API_KEY:-\}", line) is None, (
            "空串默认值现在是启动错误：compose 不得默认注入空密钥")
    if not key_lines:
        # 出厂状态：密钥整行注释掉（空白密钥会拒启），但必须保留可取消注释的注入示例
        assert re.search(r"^\s*#\s*AUGMENTOR_API_KEY:", text, re.MULTILINE), (
            "compose 没传密钥时，必须保留一行可取消注释的 AUGMENTOR_API_KEY 注入示例")


class TestBindDefaults:
    def test_default_host_is_loopback(self):
        assert WebConfig().host == "127.0.0.1"

    def test_shipped_config_yaml_host_is_loopback(self):
        """config.yaml 是随包默认配置，必须与 dataclass 默认一致"""
        from api.deps import config_file_path

        assert load_config(str(config_file_path())).web.host == "127.0.0.1"


class TestCorsOrigins:
    def test_cors_wildcard_rejected(self):
        with pytest.raises(Exception) as info:
            WebConfig(cors_origins=["*"])
        assert "cors_origins" in str(info.value)

    def test_cors_non_http_origin_rejected(self):
        with pytest.raises(Exception) as info:
            WebConfig(cors_origins=["file:///etc/passwd"])
        assert "cors_origins" in str(info.value)

    def test_cors_explicit_origin_accepted(self):
        assert WebConfig(cors_origins=["https://ui.example"]).cors_origins == [
            "https://ui.example"
        ]

    def test_cors_empty_list_still_accepted(self):
        assert WebConfig().cors_origins == []


class TestStartupSecurity:
    def test_blank_key_is_config_error(self, monkeypatch):
        from api import deps

        monkeypatch.setenv(deps.API_KEY_ENV, "   ")
        with pytest.raises(deps.SecurityConfigError) as info:
            deps.api_key_value()
        assert deps.API_KEY_ENV in str(info.value)

    def test_absent_key_is_none(self, monkeypatch):
        from api import deps

        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        assert deps.api_key_value() is None

    def test_non_loopback_without_key_refuses_start(self, monkeypatch):
        from api.main import validate_bind_security

        monkeypatch.delenv("AUGMENTOR_API_KEY", raising=False)
        monkeypatch.delenv("AUGMENTOR_ALLOW_INSECURE", raising=False)
        with pytest.raises(RuntimeError) as info:
            validate_bind_security(WebConfig(host="0.0.0.0"))
        assert "AUGMENTOR_API_KEY" in str(info.value)

    def test_insecure_override_allows_start(self, monkeypatch):
        from api.main import validate_bind_security

        monkeypatch.delenv("AUGMENTOR_API_KEY", raising=False)
        monkeypatch.setenv("AUGMENTOR_ALLOW_INSECURE", "1")
        validate_bind_security(WebConfig(host="0.0.0.0"))

    def test_loopback_start_needs_nothing(self, monkeypatch):
        from api.main import validate_bind_security

        monkeypatch.delenv("AUGMENTOR_API_KEY", raising=False)
        monkeypatch.delenv("AUGMENTOR_ALLOW_INSECURE", raising=False)
        validate_bind_security(WebConfig(host="127.0.0.1"))

    def test_non_loopback_with_key_starts(self, monkeypatch):
        from api.main import validate_bind_security

        monkeypatch.setenv("AUGMENTOR_API_KEY", "s3cret")
        monkeypatch.delenv("AUGMENTOR_ALLOW_INSECURE", raising=False)
        validate_bind_security(WebConfig(host="0.0.0.0"))


class TestContainerBinding:
    """t251③：容器里 CMD 必须绑 0.0.0.0（端口映射才能到达），所以必须显式要求密钥

    不像 CLI 能拿到绑定地址，容器 CMD 是固定字符串；出厂 `web.host` 的回环默认
    进不到容器里。既然绑 0.0.0.0 不可避，就得把「容器部署必须注入
    AUGMENTOR_API_KEY」写成 Dockerfile 的显式要求，而不是靠启动告警。
    """

    def test_dockerfile_cmd_binds_all_interfaces_but_demands_the_key(self):
        text = (AUGMENTOR_ROOT / "docker" / "Dockerfile").read_text(encoding="utf-8")
        cmd = [line for line in text.splitlines() if line.startswith("CMD [")]
        assert cmd, "docker/Dockerfile 缺少 exec 形式的 CMD"
        argv = json.loads(cmd[0][len("CMD "):])
        assert "--host" in argv, f"CMD 必须显式给 --host，实际 {argv}"
        host = argv[argv.index("--host") + 1]
        # t316②：只钉字面值。IPv6 通配 `::` 也满足「有 --host 且不是 127.0.0.1」，
        # 但 docker 默认只发布 IPv4 端口映射，`--host ::` 会让发布端口不可达；
        # 若将来确实要双栈，必须同时改这里的基准、端口发布方式与上方 Dockerfile 注释。
        assert host == "0.0.0.0", (
            f"容器内必须绑 IPv4 通配 0.0.0.0 才能被端口映射到，实际 --host {host}")
        assert "AUGMENTOR_API_KEY" in text, (
            "CMD 绑 0.0.0.0 时，Dockerfile 必须显式要求容器部署注入 AUGMENTOR_API_KEY")

    def test_compose_api_service_exists_and_never_defaults_to_an_empty_key(self):
        _assert_compose_binding(AUGMENTOR_ROOT / "docker" / "docker-compose.yml")

    def test_compose_guard_skips_explicitly_without_a_service(self, tmp_path):
        only_comments = tmp_path / "docker-compose.yml"
        only_comments.write_text(
            "# 只有注释行的 compose\nname: ai-data-platform\n", encoding="utf-8")
        with pytest.raises(pytest.skip.Exception):
            _assert_compose_binding(only_comments)
