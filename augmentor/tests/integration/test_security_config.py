# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t164 默认安全配置：绑定回环、空白密钥、CORS 收紧、启动拒绝

三条判据各自的「改前」：

1. `WebConfig.host` 出厂默认 `0.0.0.0` ⇒ 零配置部署把写操作交给整个网卡。
2. `AUGMENTOR_API_KEY` 设成空白串时 `api_key_required()` 当「未设置」处理
   （`.strip()` 后为假）⇒ 一个手滑的 `AUGMENTOR_API_KEY=` 静默关掉鉴权。
3. `web.cors_origins: ["*"]` 被接受 ⇒ 任意站点可跨源读写本 API。
"""

import pytest

from augmentor.config import WebConfig, load_config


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
