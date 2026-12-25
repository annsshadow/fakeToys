# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""L277 安全审计轮：本轮收口的八族缺陷各留一把守卫

每族都带一支「摘掉修复就红」的取向，能纯函数判的不走 HTTP：

1. `WriteTransportGate`（A347）：未配密钥时非回环监听地址上的匿名写被 403。
2. `save_config` 的占位符回写名单含 `base_url`（改前占位符被解析后的真值顶替落盘）。
3. `load_config` 顶层非映射 ⇒ 可行动的 `ConfigError`，不是 `TypeError` / `AttributeError`。
4. `logging.file` 含 NUL 的路径 ⇒ `DataValidationError`，不是裸 `ValueError`。
5. `require_*` 对超大整数不抛 `OverflowError`（经 API 就是 500）。
6. `sample` 的 `ratio` 判在 0-1。
7. `AugmentProgressResponse` 两形都能过校验（改前任务态缺 `status` ⇒ 恒 500）。
8. `DiskCache` 多线程、空数据集导出、空格式清单语义、清洗跨批等价。
"""

import asyncio
import json
import threading
from concurrent.futures import ThreadPoolExecutor

import pytest

from api import deps
from api.middleware.write_auth_gate import (
    WRITE_METHODS,
    WriteTransportGate,
    is_allowed_origin,
    is_trusted_client,
)
from augmentor.cache import DiskCache
from augmentor.cleaner import clean_batch_optimized, clean_dataset
from augmentor.export import Exporter
from augmentor.config import AppConfig, load_config, save_config
from augmentor.dataset_ops import DatasetOperations, SampleConfig
from augmentor.exceptions import ConfigError, DataValidationError
from augmentor.logging_setup import _open_file_handler
from augmentor.validation import require_positive, require_ratio, require_seconds


async def _send_json(send, status, payload):
    body = json.dumps(payload).encode()
    await send({"type": "http.response.start", "status": status,
                "headers": [(b"content-type", b"application/json")]})
    await send({"type": "http.response.body", "body": body})


def _drive(gate_cls, method, path, server=None, client=None, headers=(), app_status=200):
    """用纯 ASGI 消息驱动一次闸：TestClient 给不出任意的 `scope["server"]` / `scope["client"]`"""
    seen = {"down": False, "status": None}

    async def downstream(scope, receive, send):
        seen["down"] = True
        await _send_json(send, app_status, {"ok": True})

    async def receive():
        return {"type": "http.request", "body": b"", "more_body": False}

    async def send(message):
        if message["type"] == "http.response.start":
            seen["status"] = message["status"]

    scope = {"type": "http", "method": method, "path": path, "scheme": "http",
             "headers": [(k.lower().encode(), v.encode()) for k, v in headers],
             "server": server, "client": client, "query_string": b"", "root_path": ""}
    gate = gate_cls(downstream) if isinstance(gate_cls, type) else gate_cls
    if not isinstance(gate_cls, type):
        gate.app = downstream
    asyncio.run(gate(scope, receive, send))
    return seen["down"], seen["status"]


class TestWriteTransportGate:
    REMOTE = ("192.0.2.1", 8000)      # 监听地址（本地侧）：反代/Docker 会把它变成回环
    LOOPBACK = ("127.0.0.1", 8000)
    REMOTE_CLIENT = ("203.0.113.9", 51000)   # 连接对端（真实客户端）
    LOOPBACK_CLIENT = ("127.0.0.1", 51000)

    def test_anonymous_remote_write_is_refused_before_the_app(self, monkeypatch):
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        for method in sorted(WRITE_METHODS):
            down, status = _drive(WriteTransportGate, method, "/api/config",
                                  server=self.LOOPBACK, client=self.REMOTE_CLIENT)
            assert (down, status) == (False, 403), method

    def test_remote_client_behind_a_loopback_proxy_is_still_refused(self, monkeypatch):
        """同机反代：本地侧是回环，但对端不是 ⇒ 仍 403（改前按 server 判会误放行）"""
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        down, status = _drive(WriteTransportGate, "POST", "/api/config",
                              server=self.LOOPBACK, client=self.REMOTE_CLIENT)
        assert (down, status) == (False, 403)

    def test_forwarded_header_is_not_trusted_by_app(self, monkeypatch):
        """X-Forwarded-For 是自报的：应用不自己解析，交给 uvicorn --proxy-headers"""
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        down, status = _drive(WriteTransportGate, "POST", "/api/config",
                              server=self.LOOPBACK, client=self.REMOTE_CLIENT,
                              headers=[("x-forwarded-for", "127.0.0.1")])
        assert (down, status) == (False, 403)

    def test_local_write_still_works_with_zero_config(self, monkeypatch):
        """零配置可用是既有契约：本闸只把它的范围收回本机，不取消它

        ``client=None`` 自 t251 起不可判定即不信任（fail-closed），不再列在这里。
        """
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        for client in [self.LOOPBACK_CLIENT, ("127.0.0.2", 80), ("::1", 8000),
                       ("", 80), ("testclient", 50000)]:
            assert _drive(WriteTransportGate, "POST", "/api/config",
                          client=client) == (True, 200)

    def test_reads_are_never_touched(self, monkeypatch):
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        assert _drive(WriteTransportGate, "GET", "/api/data/list",
                      client=self.REMOTE_CLIENT) == (True, 200)

    def test_non_api_paths_are_out_of_scope(self, monkeypatch):
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        assert _drive(WriteTransportGate, "POST", "/docs",
                      client=self.REMOTE_CLIENT) == (True, 200)

    def test_with_a_key_a_remote_write_needs_the_key_at_the_gate(self, monkeypatch):
        """设了密钥 ⇒ 非回环对端即使路由漏挂依赖，闸也自己验 key（401 契约同文案）"""
        monkeypatch.setenv(deps.API_KEY_ENV, "s3cret")
        assert _drive(WriteTransportGate, "POST", "/api/config",
                      client=self.REMOTE_CLIENT) == (False, 401)
        assert _drive(WriteTransportGate, "POST", "/api/config", client=self.REMOTE_CLIENT,
                      headers=[("x-api-key", "s3cret")]) == (True, 200)
        assert _drive(WriteTransportGate, "POST", "/api/config", client=self.REMOTE_CLIENT,
                      headers=[("x-api-key", "wrong")]) == (False, 401)
        # 本机对端：路由那层的依赖负责 401，闸不重复判
        assert _drive(WriteTransportGate, "POST", "/api/config",
                      client=self.LOOPBACK_CLIENT) == (True, 200)

    def test_removal_reopens_the_hole(self, monkeypatch):
        """把闸换成直通 ⇒ 同一句请求打到应用；证明 403 是本闸发的，不是别人"""
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)

        class Passthrough:
            def __init__(self, app):
                self.app = app

            async def __call__(self, scope, receive, send):
                await self.app(scope, receive, send)

        assert _drive(Passthrough, "POST", "/api/config",
                      client=self.REMOTE_CLIENT) == (True, 200)

    def test_trusted_client_table(self):
        assert is_trusted_client(("127.0.0.1", 80)) is True
        assert is_trusted_client(("127.0.0.2", 80)) is True
        assert is_trusted_client(("::1", 80)) is True
        assert is_trusted_client(("192.0.2.1", 80)) is False
        assert is_trusted_client(("0.0.0.0", 80)) is False
        assert is_trusted_client(("unix.socket", 80)) is False
        assert is_trusted_client(("testclient", 50000)) is True
        # t251：不可判定（无对端地址）时 fail-closed，不按本机放行
        assert is_trusted_client(None) is False

    def test_the_real_app_has_the_gate_installed(self):
        from api.main import app
        assert any(m.cls is WriteTransportGate for m in app.user_middleware)


class TestWriteOriginGuard:
    """④ CSRF / DNS rebinding：Host 与 Origin/Referer 判据"""

    LOOPBACK_CLIENT = ("127.0.0.1", 51000)

    def _drive(self, headers, client=None, method="POST", path="/api/config"):
        return _drive(WriteTransportGate, method, path,
                      client=client or self.LOOPBACK_CLIENT, headers=headers)

    def test_evil_origin_on_a_bodyless_post_is_refused(self, monkeypatch):
        """跨站表单/XHR 打无 body POST（回滚、清缓存）：Origin 不是同源也不是白名单 ⇒ 403"""
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        assert self._drive([("host", "localhost:8000"),
                            ("origin", "http://evil.example")]) == (False, 403)

    def test_same_origin_write_is_allowed(self, monkeypatch):
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        assert self._drive([("host", "localhost:8000"),
                            ("origin", "http://localhost:8000")]) == (True, 200)

    def test_configured_cors_origin_is_allowed(self, monkeypatch):
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        from augmentor.config import WebConfig
        gate = WriteTransportGate(None, config=WebConfig(cors_origins=["https://ui.example"]))
        assert _drive(gate, "POST", "/api/config", client=self.LOOPBACK_CLIENT,
                      headers=[("host", "localhost:8000"),
                               ("origin", "https://ui.example")]) == (True, 200)

    def test_origin_null_is_refused(self, monkeypatch):
        """沙箱 iframe / file:// 的 Origin 是字面量 null"""
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        assert self._drive([("host", "localhost:8000"),
                            ("origin", "null")]) == (False, 403)

    def test_evil_referer_without_origin_is_refused(self, monkeypatch):
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        assert self._drive([("host", "localhost:8000"),
                            ("referer", "http://evil.example/page.html")]) == (False, 403)

    def test_dns_rebinding_host_with_loopback_client_is_refused(self, monkeypatch):
        """DNS rebinding：页面在 evil.com，重新解析到 127.0.0.1 ⇒ Host 仍 evil.com"""
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        assert self._drive([("host", "evil.example:8000"),
                            ("origin", "http://evil.example:8000")]) == (False, 403)

    def test_multipart_upload_with_evil_origin_is_refused(self, monkeypatch):
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        assert self._drive([("host", "localhost:8000"),
                            ("origin", "http://evil.example")],
                           path="/api/data/upload") == (False, 403)

    def test_cross_site_without_origin_or_referer_is_refused(self, monkeypatch):
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        assert self._drive([("host", "localhost:8000"),
                            ("sec-fetch-site", "cross-site")]) == (False, 403)

    def test_custom_header_mode(self, monkeypatch):
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        monkeypatch.setenv("AUGMENTOR_REQUIRE_CUSTOM_HEADER", "1")
        assert self._drive([("host", "localhost:8000")]) == (False, 403)
        assert self._drive([("host", "localhost:8000"),
                            ("x-requested-with", "XMLHttpRequest")]) == (True, 200)

    def test_real_app_refuses_evil_origin(self, monkeypatch):
        """整装应用上的同一判据（闸确实装在了 on-ramp 上）"""
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        from fastapi.testclient import TestClient
        from api.main import app
        client = TestClient(app)
        resp = client.post("/api/cache/response/clear",
                           headers={"origin": "http://evil.example"})
        assert resp.status_code == 403
        resp = client.post("/api/cache/response/clear",
                           headers={"origin": "http://localhost:8000"})
        assert resp.status_code == 200


class TestT251RemainingAuthItems:
    """t251：同源判定要比 scheme+host+port；对端不可判定时不信任"""

    LOOPBACK_CLIENT = ("127.0.0.1", 51000)

    def _drive(self, headers, client=None, method="POST", path="/api/config"):
        return _drive(WriteTransportGate, method, path,
                      client=self.LOOPBACK_CLIENT if client is None else client,
                      headers=headers)

    def test_none_client_write_is_refused_without_key(self, monkeypatch):
        """scope 里没有对端地址（手工构造 / 套接字）：不可判定 ⇒ 不按本机放行"""
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        assert _drive(WriteTransportGate, "POST", "/api/config",
                      client=None) == (False, 403)

    def test_none_client_write_with_key_still_needs_the_key(self, monkeypatch):
        monkeypatch.setenv(deps.API_KEY_ENV, "s3cret")
        assert _drive(WriteTransportGate, "POST", "/api/config",
                      client=None) == (False, 401)
        assert _drive(WriteTransportGate, "POST", "/api/config", client=None,
                      headers=[("x-api-key", "s3cret")]) == (True, 200)

    def test_origin_with_wrong_port_is_refused(self, monkeypatch):
        """Origin 与 Host 同主机但端口不同 ⇒ 不是同源（t248 遗留：只比了主机名）"""
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        assert self._drive([("host", "127.0.0.1:8000"),
                            ("origin", "http://127.0.0.1:9999")]) == (False, 403)

    def test_origin_with_matching_port_is_allowed(self, monkeypatch):
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        assert self._drive([("host", "127.0.0.1:8000"),
                            ("origin", "http://127.0.0.1:8000")]) == (True, 200)

    def test_origin_default_port_does_not_match_explicit_host_port(self, monkeypatch):
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        assert self._drive([("host", "127.0.0.1:8000"),
                            ("origin", "http://127.0.0.1")]) == (False, 403)

    def test_origin_scheme_must_match_the_request_scheme(self, monkeypatch):
        """scope scheme 是 http（_drive 构造）：https 源不能冒充"""
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        assert self._drive([("host", "127.0.0.1:8000"),
                            ("origin", "https://127.0.0.1:8000")]) == (False, 403)


class TestCrossHostOriginLoopbackOnly:
    """跨主机 Origin 例外只放行回环源，局域网页面不得借简单请求绕过写门"""

    LOOPBACK_CLIENT = ("127.0.0.1", 51000)

    def _drive(self, headers, method="POST", path="/api/config"):
        return _drive(WriteTransportGate, method, path,
                      client=self.LOOPBACK_CLIENT, headers=headers)

    def test_cross_host_loopback_origin_is_still_allowed(self):
        assert is_allowed_origin("http://localhost:5173", "127.0.0.1:8000") is True
        assert is_allowed_origin("http://127.0.0.1:5173", "localhost:8000") is True

    def test_lan_origin_to_loopback_host_is_refused(self):
        for origin in ("http://192.0.2.10:5173", "http://10.0.0.5", "http://169.254.1.2"):
            assert is_allowed_origin(origin, "127.0.0.1:8000") is False

    @pytest.mark.parametrize("origin", [
        "http://192.0.2.10:5173",
        "http://10.0.0.5",
        "http://169.254.1.2",
    ])
    def test_lan_multipart_upload_to_loopback_host_is_refused(self, monkeypatch, origin):
        """无密钥时局域网页面可用无需预检的 multipart/form-data 表单 POST 打回环 Host"""
        monkeypatch.delenv(deps.API_KEY_ENV, raising=False)
        assert self._drive([("host", "127.0.0.1:8000"),
                            ("origin", origin)],
                           path="/api/data/upload") == (False, 403)


class TestConfigFamily:
    def test_base_url_placeholder_survives_save(self, tmp_path, monkeypatch):
        monkeypatch.setenv("AUDIT_BASE_URL", "https://internal.example/v1")
        monkeypatch.setenv("AUDIT_API_KEY", "REALKEY")
        p = tmp_path / "config.yaml"
        p.write_text(
            "models:\n  default: b1\n  b1:\n    type: baidu\n"
            "    base_url: ${AUDIT_BASE_URL}\n    api_key: ${AUDIT_API_KEY}\n",
            encoding="utf-8")
        save_config(load_config(str(p)), str(p))
        text = p.read_text(encoding="utf-8")
        assert "${AUDIT_BASE_URL}" in text
        assert "${AUDIT_API_KEY}" in text
        # 解析后的真值不许落盘（改前 `base_url` 那一格就是把内网 URL 写回磁盘）
        assert "https://internal.example/v1" not in text
        assert "REALKEY" not in text

    def test_plaintext_secret_still_dropped(self, tmp_path):
        """既有的「明文密钥不落盘」不许因为名单换成常量而被放宽"""
        p = tmp_path / "config.yaml"
        p.write_text("models:\n  default: b1\n  b1:\n    type: baidu\n"
                     "    api_key: hard-coded-secret\n", encoding="utf-8")
        save_config(load_config(str(p)), str(p))
        assert "hard-coded-secret" not in p.read_text(encoding="utf-8")

    @pytest.mark.parametrize("body", ["- a\n- b\n", "42\n", "hello\n", "true\n"])
    def test_top_level_non_mapping_is_actionable(self, tmp_path, body):
        p = tmp_path / "config.yaml"
        p.write_text(body, encoding="utf-8")
        with pytest.raises(ConfigError) as exc:
            load_config(str(p))
        assert "映射" in str(exc.value)

    def test_comment_only_config_still_means_defaults(self, tmp_path):
        """「什么都没写」= 全默认，这条既有语义不许被新判据误伤"""
        p = tmp_path / "config.yaml"
        p.write_text("# 只有注释\n", encoding="utf-8")
        assert load_config(str(p)).web.port == AppConfig().web.port

    def test_nul_in_logging_path_is_a_validation_error(self):
        with pytest.raises(DataValidationError):
            _open_file_handler("a" + chr(0) + "b.log")

    @pytest.mark.parametrize("fn, kwargs", [
        (require_seconds, {"name": "s", "value": 10 ** 400, "maximum": 300}),
        (require_seconds, {"name": "s", "value": 10 ** 400}),
        (require_positive, {"name": "p", "value": 10 ** 400}),
        (require_ratio, {"name": "r", "value": 10 ** 400}),
        (require_ratio, {"name": "r", "value": -(10 ** 400)}),
    ])
    def test_huge_int_never_raises_overflow(self, fn, kwargs):
        try:
            fn(**kwargs)
        except DataValidationError:
            pass  # 判负是对的，500 族的裸异常不是
        except OverflowError as exc:
            pytest.fail("裸 OverflowError 经 API 就是 500：" + str(exc))

    @pytest.mark.parametrize("ratio", [2.0, -1.0, 1.5])
    def test_sample_ratio_out_of_zero_one_is_refused(self, ratio):
        items = [{"instruction": "i" + str(i), "output": "o" + str(i)}
                 for i in range(20)]
        with pytest.raises(DataValidationError):
            DatasetOperations().sample(items, SampleConfig(ratio=ratio))

    def test_sample_ratio_in_range_unchanged(self):
        items = [{"instruction": "i" + str(i), "output": "o" + str(i)}
                 for i in range(20)]
        assert len(DatasetOperations().sample(items, SampleConfig(ratio=0.5))) == 10
        assert DatasetOperations().sample(items, SampleConfig(ratio=0.0)) == []


class TestProgressContract:
    EMPTY = {"status": "no_checkpoint"}
    TASK = {"task_id": "t1", "total_items": 10, "processed_items": 4,
            "failed_items": 0, "progress": 0.4, "progress_percent": "40.0%",
            "elapsed_time": "1s", "remaining_time": "2s", "start_time": "now",
            "last_update": "now", "avg_quality_score": 0.8}

    def test_both_shapes_validate(self):
        """任务态不含 `status`：从前该键声明成必填 ⇒ 响应校验当场失败 ⇒ 恒 500"""
        from api.routes.augment import AugmentProgressResponse

        assert AugmentProgressResponse(**self.EMPTY).model_dump(
            exclude_none=True) == self.EMPTY
        parsed = AugmentProgressResponse(**self.TASK).model_dump(exclude_none=True)
        assert parsed == self.TASK
        assert "status" not in parsed

    def test_status_is_optional_on_the_model(self):
        """一个键都不给也必须建得出来：`status` 是可选，不是必填"""
        from api.routes.augment import AugmentProgressResponse

        assert AugmentProgressResponse().model_dump(exclude_none=True) == {}


class TestDiskCacheConcurrency:
    def test_parallel_sets_do_not_raise(self, tmp_path):
        """8 线程共写同一目录：从前淘汰旧键时后到的那次 `del` 当场 KeyError，
        而它不是 `OSError`，穿透 `models/base.py` 的降级捕获，把成功的生成记成失败"""
        cache = DiskCache(cache_dir=str(tmp_path), max_bytes=4096)
        errors = []

        def worker(n):
            try:
                for i in range(60):
                    cache.set("k" + str(n) + "_" + str(i), {"blob": "x" * 200})
                    cache.get("k" + str(n) + "_" + str(i))
            except Exception as exc:
                errors.append(type(exc).__name__ + ": " + str(exc))

        with ThreadPoolExecutor(max_workers=8) as pool:
            for n in range(8):
                pool.submit(worker, n)
        assert errors == []

    def test_lock_is_reentrant_for_nested_paths(self, tmp_path):
        """`get` 的过期分支会调 `delete`：非重入锁会自己死锁"""
        cache = DiskCache(cache_dir=str(tmp_path))
        cache.set("k", 1, ttl=-1)
        assert cache.get("k") is None
        assert isinstance(cache._lock, type(threading.RLock()))


class TestEmptyOutputs:
    def test_empty_csv_still_creates_the_file(self, tmp_path):
        out = tmp_path / "empty.csv"
        Exporter().export([], str(out), format="csv")
        assert out.exists()

    def test_empty_format_list_exports_nothing(self, tmp_path):
        """空清单 = 一个都不导；只有不表态才走默认全格式"""
        from augmentor.pipeline import AugmentorPipeline

        src = tmp_path / "in.json"
        src.write_text(json.dumps([{"instruction": "a", "output": "b"}]),
                       encoding="utf-8")
        out = tmp_path / "out"

        class Stub:
            exporter = Exporter()

        assert AugmentorPipeline.export_dataset(Stub(), str(src), str(out), []) == {}
        assert not out.exists() or list(out.iterdir()) == []
        # 不表态那一支照旧要写出文件（否则这一格是恒真的）
        written = AugmentorPipeline.export_dataset(Stub(), str(src), str(out), None)
        assert written

    def test_cleaner_reports_rules_actually_applied(self):
        items = [{"instruction": "same", "output": "x"},
                 {"instruction": "same", "output": "x"},
                 {"instruction": "other", "output": "y"}]
        _, result = clean_batch_optimized(items, batch_size=2)
        assert "remove_duplicates" in result.rules_applied

    def test_cleaner_is_batch_size_invariant(self):
        items = [{"instruction": "i" + str(i % 4), "output": "o" + str(i)}
                 for i in range(12)]
        single, r1 = clean_dataset(list(items))
        batched, r2 = clean_batch_optimized(list(items), batch_size=3)
        assert len(batched) == len(single)
        assert r2.removed_count == r1.removed_count
        assert r2.rules_applied == r1.rules_applied
