# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""L231：备份那一族四条端点接进系统状态页之后，形状、判决、口径与那道越界闸都不许漂

**改前实测**（`git show HEAD:./web/src/services/api.ts` / 同 `pages/System.tsx`，L231 取证）：

| 事实 | 改前 | 改后 |
| --- | --- | --- |
| 前端调用 `/api/system/backups` 一族 | **0 处**（4 条全在 l224 的 `UNCONSUMED` 里） | `listBackups` / `createBackup` / `restoreBackup` / `deleteBackup` + 一张「数据备份」卡 |
| `name="../../escaped"` 打创建 | **200**，且真写到备份目录之外（探针量到 tmp 顶层多出 `escaped.json`） | **400**「备份名称不能指向备份目录之外: ../../escaped」，顶层零文件 |

**仓外探针量到的行为矩阵**（白名单根为临时目录，探针两支跑完即删）：

* 空目录列表 ⇒ **200** `{"backups": []}`，不是 404 也不是 null。
* 创建不给 `name` ⇒ 200，`backup_id` 是 `backup_<YYYYmmdd_HHMMSS>`（秒级），回执**八键**
  （`backup_id` / `timestamp` / `source_path` / `backup_path` / `item_count` / `file_size` /
  `checksum` / `name`，**`name` 是 A335 / L329 加的那一格**：没给名字时它是 `null`），
  `source_path` 与 `backup_path` 都是**服务端绝对路径**，`checksum` 是备份文件的
  sha256，实测 `item_count 5` / `file_size 231`。
* 同名创建两次（`name=mybak`）**改前实测**：列表回**三条**（时间戳 id 一条 + `mybak` 两条），
  磁盘上只有**一份** `mybak.json`，两条 `mybak` 的 `timestamp` 不同而 `backup_path` 逐字相同
  ⇒ **A298 已于 L250 收口**：`backup()` 落索引前按 `backup_id` 摘掉旧行，同名只留一行。
* 删一次 ⇒ 索引里**同 id 的行全部消失**（delete 按 id 过滤全部匹配项；L250 之后新建的同名备份
  本来也只有一行，多行只剩存量索引），之后再恢复 / 再删都是 **404**「备份不存在」。
* 恢复 ⇒ 回执三键 `{backup_id, output_path, item_count}`，落点键叫 **`output_path`**（同族其余
  五只写盘端点叫 `output_file`，`split` 叫 `output_dir`）；目标已存在时**整份覆盖**，不问。
* 把备份文件改坏再恢复 ⇒ **L231 当时是 200**，只在日志里留一句 `WARNING 备份文件校验和不匹配，
  文件可能已损坏`，交回来的就是改坏的内容（实测 `item_count 1`）⇒ checksum 算了、存了、比了，
  但**从不拦截**（**A299**）。**L243 已收这一格**：库里改成抛 `BackupIntegrityError`，端点回
  **409** 且**一个字节都不写**（闸在覆盖输出文件之前），下面那一支断言跟着重钉。
* 幽灵 id ⇒ 恢复与删除都 **404**「备份不存在」（同一个状态码、同一句文案）。
* 源文件不存在 ⇒ **404**「文件不存在」；`name=""` ⇒ **200** 且回时间戳 id（`name or …` 把空串
  读成没给）。
* `backup_dir` 四档：空串 ⇒ **400**「目录路径 不能为空」；`../outside` ⇒ **400**「路径包含非法
  组件」；白名单外绝对路径 ⇒ **403**「路径超出允许的数据目录范围」；白名单内绝对路径 ⇒ **200**。
* 源与恢复目标同受白名单管：源给白名单外绝对路径 ⇒ **403**，给 `../outside/secret.json` ⇒
  **400**；恢复目标给白名单外绝对路径 ⇒ **403**，给 `..` ⇒ **400**，给空串 ⇒ **400**「文件路径
  不能为空」。三档都**没有**任何文件落到白名单之外（探针跑完逐目录点过）。
* **L231 当时**`name="sub/deep"` ⇒ **200** 并建 `sub/`；**L277 收 A366 之后这一档改判 400**：
  含分隔符的名字建得出来却寻不了址（`{backup_id}` 只匹配一段），见 `TestTheTraversalGateDiscriminates`。
* `clean_old_backups` 与 `verify_backup_integrity` 在 SDK 里都存在且可调用，而
  `GET /api/system/backups/ck/verify` ⇒ **404**（没有这只端点）⇒ 页面上做不到「清理旧备份」与
  「单独校验一份备份」（**A300**）。**L243 已收**：契约面这两族从 4 只变 **6** 只，下面
  `TestTheEntriesThatAreStillMissing` 里那一支跟着从「没有入口」重钉成「入口的形状」。
* 「默认备份目录」在仓内原有**三份**：CLI 的 `--backup-dir` 默认 `.backups`（相对工作目录）、SDK
  四个模块级函数的形参默认也是 `.backups`、端点走 `default_backup_dir()`＝白名单首个根目录下的
  `.backups`（出厂 `data/.backups`）。端点总是显式传目录 ⇒ SDK 那份默认在 HTTP 面上不可达，
  而 CLI 与页面看的**不是同一个目录**（**A301**）。
  **L328 收口**（用户 2026-11-13 拍板①）：**CLI 的默认改成 `data/.backups`** ⇒ 与端点那一份
  **同源**（出厂数据根 `data` 下逐字相等）；**SDK 的库级默认不动**（那一层没有白名单概念
  ⇒ 保持 CWD 相对是库的惯例）。**留下的残留**：CLI 这一份按出厂数据根 `data` 写死 ⇒
  部署把 `web.data_roots` 改名时两份又会漂开 ⇒ 本支把这一格**钉成机器可查**
  （出厂数据根名一改 ⇒ 这一支当场红）。
* 写操作都挂 `Depends(verify_api_key)`，`GET` 那两只没挂；L231 当时是「三只写 / 四只端点」，
  **L243 加进 cleanup 之后是四只写 / 六只端点**（`test_three_write_ops_are_key_gated` 已重钉）。
  `AUGMENTOR_API_KEY` 一旦设上，页面上这几只写操作一律 401（**A302**）。当时量到「前端零通道」，
  **L233 已补上那条通道**。
* `backup()` 原先有**两次** `datetime.now()`（秒级 id 与微秒级 `timestamp` 跨秒对不上）⇒
  **A303 已于 L250 收口**：现在只取一次 `now()` 两处复用；`name` 仍不在回执里，它就是 `backup_id`。
* `/api/data/list` 默认只列根目录下名为 `train_data*.json` 的文件（探针放了 `p.json` /
  `train_data1.json` / `train_dataX.json` 三份，回执只有后两份）⇒ **A304 已于 L251 收口**：端点
  加了 `all_files=true` 那一档，系统页六处候选改走宽档，口径与白名单同宽（判据在 l251 那份守卫）。

跑法：`python -m pytest tests/unit/test_backup_wiring_l231.py -q --no-cov`
"""

import ast
import json
import pathlib
import re

import pytest
from tests.unit.test_transform_wiring_l229 import (
    fetcher_body,
    ts_interface_keys,
)
from tests.unit.test_wired_dropdown_choices_l226 import (
    needs_web_src,
    strip_comments,
)

from api.deps import default_backup_dir, verify_api_key
from api.routes.system_ops import (
    BackupInfoResponse,
    CreateBackupRequest,
    RestoreBackupRequest,
)
from api.routes.system_ops import BackupListResponse as PyBackupListResponse
from api.routes.system_ops import RestoreBackupResponse as PyRestoreBackupResponse
from api.schemas import SuccessResponse

ROOT = pathlib.Path(__file__).resolve().parents[2]
SRC = ROOT / "web" / "src"
PAGE_TSX = SRC / "pages" / "System.tsx"
API_TS = SRC / "services" / "api.ts"
BACKUP_PY = ROOT / "augmentor" / "backup.py"
PARSER_PY = ROOT / "augmentor" / "cli" / "parser.py"

#: 探针用的 5 条语料：`item_count 5` / `file_size 231` 两个读数都来自这份内容
ITEMS = [{"instruction": f"q{i}", "input": "", "output": f"a{i}"} for i in range(5)]

#: 四条操作 ⇒ 服务层里那条 fetcher 的名字
FETCHERS = {
    ("GET", "/api/system/backups"): "listBackups",
    ("POST", "/api/system/backups"): "createBackup",
    ("POST", "/api/system/backups/{}/restore"): "restoreBackup",
    ("DELETE", "/api/system/backups/{}"): "deleteBackup",
}


def _page() -> str:
    assert PAGE_TSX.is_file(), "前端源码不在场 ⇒ 本文件的判据全部失效"
    return strip_comments(PAGE_TSX.read_text(encoding="utf-8"))


def _api_ts() -> str:
    return strip_comments(API_TS.read_text(encoding="utf-8"))


@pytest.fixture
def http_with_backups(tmp_path, monkeypatch):
    """白名单数据根：`p.json`(5 条) + 两份 `train_data*.json`；根**外**另有 `outside/`"""
    root = tmp_path / "ds"
    root.mkdir()
    outside = tmp_path / "outside"
    outside.mkdir()
    (root / "p.json").write_text(json.dumps(ITEMS, ensure_ascii=False), encoding="utf-8")
    (root / "train_data1.json").write_text("[]", encoding="utf-8")
    (root / "train_dataX.json").write_text("[]", encoding="utf-8")
    (outside / "secret.json").write_text("[]", encoding="utf-8")
    monkeypatch.setenv("AUGMENTOR_DATA_ROOTS", str(root))
    monkeypatch.setenv("AUGMENTOR_API_KEY", "")
    monkeypatch.chdir(tmp_path)
    from fastapi.testclient import TestClient
    from api.main import app

    return TestClient(app), root, outside, tmp_path


def _shipped_first_data_root() -> str:
    """**出厂** `config.yaml` 里 `web.data_roots` 的第一项（出厂即 `data`）

    读的是**出厂配置**，不是夹具那份临时数据根 —— 夹具把数据根换到 tmp 目录下，
    那是测试的安排、不是出厂形状；而「CLI 默认与端点默认同源」这句话说的是**出厂形状**。
    """
    import yaml

    config = yaml.safe_load((ROOT / "config.yaml").read_text(encoding="utf-8"))
    roots = config["web"]["data_roots"]
    assert isinstance(roots, list) and roots, roots
    return roots[0]

class TestTheFourFetchersMatchTheContract:
    """服务层那四条：动词、路径、body 与 query 的分工逐个对上契约"""

    def test_the_four_fetchers_hit_the_four_paths(self):
        for (verb, path), name in FETCHERS.items():
            body = fetcher_body(name)
            # 服务层的路径不带 `/api` 前缀（那一份住在 `baseURL` 里，l224 从源码读它）
            # L277（A366）：路径段改走 `encodeURIComponent`（存量名字里可能有 `#`，裸插值会被当
            # fragment 丢掉 ⇒ restore 405 / delete 404；A361① 之后 405 由路由表部分匹配给出），
            # 所以这里找的是编码后的那一种插值
            literal = path.replace("{}", "${encodeURIComponent(backupId)}").removeprefix("/api")
            assert f"api.{verb.lower()}(" in body, f"{name} 不是 {verb} 调用"
            assert literal in body, f"{name} 里没有 {path}（找的是 {literal}）"

    def test_nothing_else_in_the_service_layer_touches_the_backup_family(self):
        hits = re.findall(r"api\.(?:get|post|put|delete|patch)\([^)]*?/system/backups",
                          _api_ts().replace("\n", " "))
        # L231 收四员（list/create/restore/delete），L243 再加两员（verify/cleanup）⇒ 现量 6
        assert len(hits) == 6, f"备份一族的调用现量 6 处，实得 {len(hits)}：{hits}"

    def test_backup_dir_is_a_query_param_and_never_a_body_key(self):
        for name in ("listBackups", "createBackup", "restoreBackup", "deleteBackup"):
            body = fetcher_body(name)
            assert "params: { backup_dir:" in body, f"{name} 没把 backup_dir 当 query 发"
        for name in ("createBackup", "restoreBackup"):
            body = fetcher_body(name)
            json_body = re.search(r"(?:const body = |,\s*)(\{[^{}]*\})", body)
            assert json_body, f"{name} 的请求体形状变了 ⇒ 判据要跟着换"
            assert "backup_dir" not in json_body.group(1), f"{name} 把 backup_dir 塞进了请求体"

    def test_request_bodies_carry_exactly_the_contract_keys(self):
        create = fetcher_body("createBackup")
        assert "input_file: inputFile" in create
        assert "name: opts.name || undefined" in create
        assert set(CreateBackupRequest.model_fields) == {"input_file", "name"}
        restore = fetcher_body("restoreBackup")
        assert "output_file: outputFile" in restore
        assert set(RestoreBackupRequest.model_fields) == {"output_file"}

    def test_the_service_layer_writes_no_second_default_for_the_backup_dir(self):
        """`.backups` 这个字面量只许住在后端（`api/deps.py` 与 SDK 形参），服务层**代码**里一份都不写

        页面正文里出现 `.backups` 是**诚实口径**（告诉用户缺省落点是哪、CLI 那份默认不是同一个
        目录，A301），不是第二份默认值 —— 判据只看代码面：`strip_comments` 之后的服务层。
        """
        assert ".backups" not in _api_ts(), "服务层代码里出现了第二份备份目录默认值"
        page = _page()
        assert not re.search(r"backup_?[Dd]ir\w*\s*[:=]\s*['\"]", page), \
            "页面上给 backup_dir 写死了值 ⇒ 那就是第二份默认"


class TestTsFaceMatchesThePydanticModels:
    """TS 侧三个接口与线上响应模型逐键相等（含 DELETE 复用的 `MutationResponse`）"""

    def test_backup_info_keys(self):
        assert set(ts_interface_keys("BackupInfo")) == set(BackupInfoResponse.model_fields)
        # A335 / L329：七键 → **八键**（多的是 `name` 那一格）
        assert len(ts_interface_keys("BackupInfo")) == 8
        assert "name" in ts_interface_keys("BackupInfo")

    def test_backup_list_keys(self):
        assert set(ts_interface_keys("BackupListResponse")) == set(PyBackupListResponse.model_fields)

    def test_restore_receipt_keys(self):
        assert set(ts_interface_keys("RestoreBackupResponse")) == set(
            PyRestoreBackupResponse.model_fields)
        # 落点键叫 output_path 而不是同族其余五只的 output_file（A277 当年订正过文档）
        assert "output_path" in ts_interface_keys("RestoreBackupResponse")
        assert "output_file" not in ts_interface_keys("RestoreBackupResponse")

    def test_delete_reuses_the_shared_success_shape(self):
        assert set(ts_interface_keys("MutationResponse")) == set(SuccessResponse.model_fields)
        assert "MutationResponse" in fetcher_body("deleteBackup")


@needs_web_src
class TestThePageCarriesTheFourOperations:
    """页面那一面：四条都真被调到，且实测过的口径写在卡上"""

    def test_the_card_calls_all_four(self):
        page = _page()
        for name in FETCHERS.values():
            assert f"{name}(" in page, f"System.tsx 里没有调用 {name}"

    def test_candidates_come_from_the_data_list_endpoint(self):
        """L251 换了名：候选面改走 `all_files=true` 那一档（A304 收口），判据跟着换 fetcher"""
        assert "getBackupSourceCandidates(" in _page()

    def test_the_row_key_still_hedges_for_legacy_duplicate_ids(self):
        """**A298 已于 L250 收口**，但行键继续拼时间戳：收口只改写边，存量索引里那些同名多行
        仍然存在（`index.json` 不迁移），读取面照旧会把它们交给页面。
        """
        page = _page()
        found = re.search(r"rowKey=\{(.*?)\}\n", page)
        assert found, "备份表没有 rowKey ⇒ 同 id 两行会撞 React key"
        expr = found.group(1)
        if re.fullmatch(r"[A-Za-z_$][\w$]*", expr):
            helper = re.search(
                rf"const {re.escape(expr)} = \(row: BackupInfo\) => `([^`]*)`", page
            )
            assert helper, f"rowKey 引用了 {expr}，但没找到它的定义"
            expr = helper.group(1)
        assert "backup_id" in expr and "timestamp" in expr, expr

    def test_the_measured_caveats_stay_on_the_card(self):
        page = _page()
        for phrase in (
            "覆盖同一份文件",           # A298：同名覆盖
            "一次全清",                 # A298（L250 收口后）：删除按 id 清全部匹配行
            "它现在**会拦**",           # A299：L243 把「不拦截恢复」收成 409（这句原话已不在页面上）
            "output_path",              # 回执落点键名
            "现已有 HTTP 入口",         # A300：L243 给两员加了端点，口径从「没有入口」翻面
            "与备份这一族端点同一份",   # A301 / L328：CLI 默认已与端点那一份同源
            "X-API-Key",                # A302：设了 key 就 401
            "路径包含非法组件",         # 白名单三档之一
            "train_data*.json",         # A304：候选口径
        ):
            assert phrase in page, f"页面上少了这句口径：{phrase}"

    def test_the_page_offers_no_backup_dir_input(self):
        """页面刻意不送 `backup_dir`：那一格一送就要在服务层写第二份默认（见 A301）"""
        assert "backupDir" not in _page()


class TestMeasuredEndpointBehavior:
    """端点上的判决：逐格是探针量到的读数，不是从源码推的想象"""

    def test_empty_dir_lists_an_empty_array(self, http_with_backups):
        http, *_ = http_with_backups
        r = http.get("/api/system/backups")
        assert r.status_code == 200 and r.json() == {"backups": []}

    def test_create_receipt_has_the_eight_keys(self, http_with_backups):
        """回执八键（A335 / L329 加了 `name`）：`name` 说清「这个 id 是谁起的」"""
        http, root, *_ = http_with_backups
        r = http.post("/api/system/backups", json={"input_file": "p.json"})
        assert r.status_code == 200, r.text
        got = r.json()
        assert set(got) == set(BackupInfoResponse.model_fields)
        assert got["item_count"] == 5
        assert got["file_size"] == 231
        assert re.fullmatch(r"backup_\d{8}_\d{6}", got["backup_id"]), got["backup_id"]
        assert pathlib.Path(got["source_path"]).is_absolute()
        assert pathlib.Path(got["backup_path"]).is_absolute()
        assert (root / ".backups" / f"{got['backup_id']}.json").is_file()
        # 没给名字 ⇒ `name` 是 `null`（不是空串、也不是那个服务端编的 id）
        assert got["name"] is None, got

    def test_the_receipt_name_is_the_name_the_caller_gave(self, http_with_backups):
        """给了名字 ⇒ `name` 就是它，而 `backup_id` 恰好等于它（寻址仍只认 id）"""
        http, root, *_ = http_with_backups
        got = http.post("/api/system/backups",
                        json={"input_file": "p.json", "name": "mybak"}).json()
        assert got["name"] == "mybak", got
        assert got["backup_id"] == "mybak", got
        assert (root / ".backups" / "mybak.json").is_file()

    def test_same_name_twice_leaves_one_index_row_and_one_file(self, http_with_backups):
        """A298 的前半（**L250 收成 ①**）：文件按名覆盖，索引那一行跟着更新 ⇒ 两面数得上

        改前这一支断言的是「索引按次追加、列表出两行」，而磁盘只有一份文件——那两行里旧的一条
        指向已被覆盖的内容，它的 `checksum` 从此对不上，是一行死账。
        """
        http, root, *_ = http_with_backups
        first = http.post(
            "/api/system/backups", json={"input_file": "p.json", "name": "mybak"}
        ).json()
        (root / "big.json").write_text(json.dumps(ITEMS * 2, ensure_ascii=False), encoding="utf-8")
        second = http.post(
            "/api/system/backups", json={"input_file": "big.json", "name": "mybak"}
        ).json()

        rows = http.get("/api/system/backups").json()["backups"]
        named = [b for b in rows if b["backup_id"] == "mybak"]
        assert len(named) == 1, rows
        assert named[0] == second, "留下的那一行不是最新的那份备份"
        assert named[0]["backup_path"] == first["backup_path"]
        assert named[0]["item_count"] == 10 and first["item_count"] == 5
        assert sorted(p.name for p in (root / ".backups").glob("*.json")) == [
            "index.json", "mybak.json"]
        # 行数与磁盘份数一一对应（本轮立的不变量：索引不再谎报份数）
        assert len(rows) == len([p for p in (root / ".backups").rglob("*.json")
                                 if p.name != "index.json"])

    def test_one_delete_clears_every_row_with_that_id(self, http_with_backups):
        """A298 的后半：删一次把同 id 的行清干净，之后恢复与删除都是 404

        L250 之后端点上造不出「同名两行」（写侧已收敛），存量索引里的多行由
        `tests/unit/test_backup_index_collapse_l250.py` 手工塞进去再量「全清」那一格。
        """
        http, root, *_ = http_with_backups
        for _ in range(2):
            http.post("/api/system/backups", json={"input_file": "p.json", "name": "mybak"})
        assert http.delete("/api/system/backups/mybak").json() == {"success": True}
        assert http.get("/api/system/backups").json()["backups"] == []
        assert not (root / ".backups" / "mybak.json").exists()
        for r in (http.post("/api/system/backups/mybak/restore", json={"output_file": "r.json"}),
                  http.delete("/api/system/backups/mybak")):
            assert r.status_code == 404 and r.json()["detail"] == "备份不存在", r.text

    def test_ghost_id_is_404_on_both_write_ops(self, http_with_backups):
        http, *_ = http_with_backups
        for r in (http.post("/api/system/backups/v_ghost/restore", json={"output_file": "r.json"}),
                  http.delete("/api/system/backups/v_ghost")):
            assert r.status_code == 404 and r.json()["detail"] == "备份不存在", r.text

    def test_restore_receipt_and_silent_overwrite(self, http_with_backups):
        http, root, *_ = http_with_backups
        http.post("/api/system/backups", json={"input_file": "p.json", "name": "b1"})
        (root / "r.json").write_text(json.dumps([{"instruction": "被覆盖前的内容"}]),
                                     encoding="utf-8")
        r = http.post("/api/system/backups/b1/restore", json={"output_file": "r.json"})
        assert r.status_code == 200, r.text
        assert set(r.json()) == {"backup_id", "output_path", "item_count"}
        assert r.json()["item_count"] == 5
        assert json.loads((root / "r.json").read_text(encoding="utf-8")) == ITEMS

    def test_a_corrupted_backup_is_refused_with_409_and_writes_nothing(self, http_with_backups):
        """A299 已于 **L243** 收口：checksum 不匹配 ⇒ 409，输出路径一个字节都不写

        这一支原先是 `test_a_corrupted_backup_still_restores_200`，断言的是「改了坏内容照样
        恢复成功、交回来的就是坏的那份」。库里那道闸现在在**覆盖输出文件之前**抛
        `BackupIntegrityError`，所以判据换成两维：判决是 409，且目标文件根本没被创建。
        """
        http, root, *_ = http_with_backups
        http.post("/api/system/backups", json={"input_file": "p.json", "name": "ck"})
        (root / ".backups" / "ck.json").write_text(
            json.dumps([{"instruction": "被改坏的内容"}], ensure_ascii=False), encoding="utf-8")
        r = http.post("/api/system/backups/ck/restore", json={"output_file": "r4.json"})
        assert r.status_code == 409, r.text
        assert "校验和不匹配" in r.json()["detail"] and "ck" in r.json()["detail"], r.text
        assert not (root / "r4.json").exists(), "拦下了还落盘 ⇒ 409 只是装饰"

    def test_missing_source_is_404_and_empty_name_is_ignored(self, http_with_backups):
        http, *_ = http_with_backups
        r = http.post("/api/system/backups", json={"input_file": "nope.json"})
        assert r.status_code == 404 and r.json()["detail"] == "文件不存在", r.text
        r = http.post("/api/system/backups", json={"input_file": "p.json", "name": ""})
        assert r.status_code == 200 and r.json()["backup_id"].startswith("backup_"), r.text

    def test_backup_dir_four_ways(self, http_with_backups):
        http, root, outside, _ = http_with_backups
        cases = [
            ({"backup_dir": ""}, 400, "目录路径 不能为空"),
            ({"backup_dir": "../outside"}, 400, "路径包含非法组件"),
            ({"backup_dir": str(outside)}, 403, "路径超出允许的数据目录范围"),
        ]
        for params, code, detail in cases:
            r = http.get("/api/system/backups", params=params)
            assert (r.status_code, r.json()["detail"]) == (code, detail), r.text
        r = http.get("/api/system/backups", params={"backup_dir": str(root / ".backups")})
        assert r.status_code == 200, r.text

    def test_source_and_target_are_both_whitelisted(self, http_with_backups):
        """四个越界档一个都不写盘：白名单外绝对路径 403、带 `..` 400、空目标 400"""
        http, root, outside, tmp_path = http_with_backups
        http.post("/api/system/backups", json={"input_file": "p.json", "name": "b1"})
        assert http.post("/api/system/backups",
                         json={"input_file": str(outside / "secret.json")}).status_code == 403
        assert http.post("/api/system/backups",
                         json={"input_file": "../outside/secret.json"}).status_code == 400
        for payload, code, detail in (
            ({"output_file": str(outside / "leak.json")}, 403, "路径超出允许的数据目录范围"),
            ({"output_file": "../outside/leak2.json"}, 400, "路径包含非法组件"),
            ({"output_file": ""}, 400, "文件路径 不能为空"),
        ):
            r = http.post("/api/system/backups/b1/restore", json=payload)
            assert (r.status_code, r.json()["detail"]) == (code, detail), r.text
        assert sorted(p.name for p in outside.iterdir()) == ["secret.json"]
        assert sorted(p.name for p in tmp_path.glob("*.json")) == []
        assert not (root / "leak.json").exists()


class TestTheTraversalGateDiscriminates:
    """`name` 越出备份目录被拒（L231 那一格）；**L277 起分隔符整族被拒**（A366，理由见下）"""

    def test_traversal_name_is_400_and_writes_nothing_outside(self, http_with_backups):
        http, root, _, tmp_path = http_with_backups
        r = http.post("/api/system/backups",
                      json={"input_file": "p.json", "name": "../../escaped"},
                      params={"backup_dir": str(root / ".backups")})
        assert r.status_code == 400, r.text
        # L277（A366）：`..` 里必然含 `/`，先被「单一路径段」那道门点名；判决档位与落盘副作用
        # 与 L231 完全一致（400、目录外零文件），换的只是文案指出的是更靠前的那一格闸。
        assert r.json()["detail"] == "备份名称不能含路径分隔符，否则寻不了址: ../../escaped"
        assert sorted(p.name for p in tmp_path.glob("*.json")) == []
        assert not list(tmp_path.rglob("escaped.json")), "越界文件还是落盘了"

    def test_a_name_with_a_separator_is_now_400(self, http_with_backups):
        """L231 曾放行 `sub/deep`（落在根内就不算越界）；**L277 反过来了**

        翻的理由不是「更安全」这种口号，而是一条实测形状：`.backups/sub/deep.json` 建得出来、
        索引登记得上、`GET /api/system/backups` 列得出它，可 HTTP 面把 id 放在**一个路径段**里
        （`/api/system/backups/{backup_id}` 的 `backup_id` 只匹配 `[^/]+`），于是 restore / delete
        恒 404 —— 数据不是被拒，是失踪。宁可创建时 400。
        """
        http, root, _, tmp_path = http_with_backups
        r = http.post("/api/system/backups", json={"input_file": "p.json", "name": "sub/deep"})
        assert r.status_code == 400, r.text
        assert "路径分隔符" in r.json()["detail"]
        assert not (root / ".backups" / "sub").exists(), "400 却不落文件是判据，落了就是假判决"
        assert sorted(p.name for p in tmp_path.glob("*.json")) == []

    def test_the_gate_raises_the_type_that_maps_to_400(self):
        """闸抛的是 `DataValidationError`（`ValueError` 子类）⇒ `to_http_error` 读成 400 而不是 500"""
        src = BACKUP_PY.read_text(encoding="utf-8")
        assert "raise DataValidationError(f\"备份名称不能指向备份目录之外: {name}\")" in src
        from augmentor.exceptions import DataError, DataValidationError
        assert issubclass(DataValidationError, DataError)
        assert issubclass(DataValidationError, ValueError)

    def test_the_sdk_rejects_the_escape_before_touching_the_disk(self, tmp_path):
        """直接打 SDK 也是同一档判决：闸住在库里，不只住在 HTTP 面"""
        from augmentor.backup import DatasetBackup
        from augmentor.exceptions import DataValidationError

        root = tmp_path / "ds"
        root.mkdir()
        source = root / "p.json"
        source.write_text(json.dumps(ITEMS, ensure_ascii=False), encoding="utf-8")
        manager = DatasetBackup(str(root / ".backups"))
        with pytest.raises(DataValidationError) as exc:
            manager.backup(str(source), name="../../escaped")
        assert "../../escaped" in str(exc.value)
        assert sorted(p.name for p in tmp_path.glob("*.json")) == []


class TestTheEntriesThatAreStillMissing:
    """A300 / A301 / A302 / A303 / A304：五条缺口各自的**现量**形状钉在这里

    **A300 已于 L243 收口**，那一支从「契约面一个都不认」重钉成「入口的形状」；名字仍叫
    `TestTheEntriesThatAreStillMissing` 不改，因为 A301 到 A304 这四条**至今仍在**，改类名会把
    这段历史从 pytest 的输出里抹掉。
    """

    def test_two_sdk_functions_now_have_http_entries(self):
        """A300（**L243 已收**）：两员进了契约面，判决与形状由 `test_backup_integrity_l243` 钉

        判据读 `app.openapi()` 而不是 `app.routes`：这版 Starlette 的 `app.routes` 不展平
        （included router 是占位对象），拿它当语料会得到一份空名单，尺子就瞎了。
        """
        import augmentor.backup as bk
        from api.main import app

        assert callable(bk.clean_old_backups) and callable(bk.verify_backup_integrity)
        paths = app.openapi()["paths"]
        assert "/api/system/backups" in paths, "语料本身没读到备份面 ⇒ 判据空转"
        # 只数备份面这一族：早先写成「全契约里不许出现 verify / clean 字样」，实测被
        # `/api/quality/clean` 判红 —— 那是一条与备份无关的端点，尺子量错了范围。
        ops = {(m.upper(), p) for p, ms in paths.items()
               if p.startswith("/api/system/backups") for m in ms}
        assert ops == {
            ("GET", "/api/system/backups"), ("POST", "/api/system/backups"),
            ("POST", "/api/system/backups/{backup_id}/restore"),
            ("DELETE", "/api/system/backups/{backup_id}"),
            ("GET", "/api/system/backups/verify"),
            ("POST", "/api/system/backups/cleanup"),
        }, sorted(ops)

    def test_the_cli_and_the_endpoint_share_one_default(self, http_with_backups):
        """A301：**L328 收口**（用户 2026-11-13 拍板①）—— CLI 与端点那一份**同源**了

        **改前**：三份默认各说各话 —— CLI `--backup-dir` 默认 `.backups`（CWD 相对）、
        SDK 四个模块级函数的形参默认也是 `.backups`、端点走 `default_backup_dir()`
        （白名单首个根目录下的 `.backups`，出厂 `data/.backups`）⇒ **CLI 建的备份在页面上
        看不见**（反之亦然）。

        **改后**：**CLI 的默认改成 `data/.backups`** ⇒ 与端点那一份**同源**；
        **SDK 的库级默认不动**（它没有白名单概念 ⇒ CWD 相对是库的惯例）。
        """
        _, root, *_ = http_with_backups
        cli = re.search(r'add_argument\("--backup-dir"[^)]*default="([^"]+)"',
                        PARSER_PY.read_text(encoding="utf-8"))
        assert cli and cli.group(1) == "data/.backups", (
            "CLI 的默认目录换了 ⇒ 这条缺口要重新量")
        assert default_backup_dir() == root / ".backups"
        assert str(default_backup_dir()) != ".backups"

    def test_the_sdk_default_is_untouched(self):
        """决策的另一半：**SDK 的库级默认不动**（它没有白名单概念）"""
        sdk = re.findall(r'def \w+\([^)]*backup_dir: str = "([^"]+)"',
                         BACKUP_PY.read_text(encoding="utf-8"))
        assert sdk and set(sdk) == {".backups"}, sdk

    def test_the_cli_default_follows_the_shipped_data_root(self, http_with_backups):
        """**同源那一格**：CLI 那份的默认 == **出厂配置**第一个数据根下的那一份

        比的是**出厂 `config.yaml`** 的数据根（不是夹具那份临时目录 —— 夹具把数据根换到
        tmp 目录下，那是测试的安排、不是出厂形状）⇒ 断言把「CLI 默认的父目录名 == 出厂数据根名」
        **钉成机器可查的一格**：哪天有人把 `web.data_roots` 的第一项改了名而没同步 CLI 默认，
        **这一支当场红** ⇒ 那条「残留」从此不靠人记着。
        """
        _, root, *_ = http_with_backups
        cli = re.search(r'add_argument\("--backup-dir"[^)]*default="([^"]+)"',
                        PARSER_PY.read_text(encoding="utf-8"))
        cli_default = pathlib.Path(cli.group(1))
        shipped_root = _shipped_first_data_root()
        assert cli_default == pathlib.Path(shipped_root) / ".backups", (
            "CLI 默认 %r 与出厂数据根 %r 下的那一份对不上 ⇒ 两份又漂开了"
            % (str(cli_default), shipped_root))

    def test_four_write_ops_are_key_gated(self):
        """A302 的**后端那一半**：写操作挂 `verify_api_key`，两只 `GET` 没挂

        L231 钉的是「四只端点 / 三只写」，**L243 加进 `POST /cleanup` 之后是六只 / 四只写**，
        两个集合都按现量重钉；`verify` 是只读，刻意不挂鉴权（页面进卡就能查，不必先存 key）。

        这一支原先还钉着「前端没有送 key 的通道」两维（提到该头名的文件恰好一处、带引号的
        字面量全文零处）。**L233 把那个前提改掉了**：用户拍板「先补 key 通道，再继续接线」，
        `services/api.ts` 现在有一个请求拦截器，把「配置管理」页存进 localStorage 的那份 key
        挂到 `X-API-Key` 上 ⇒「零处」那一维当场成了假话。通道本身改由
        `test_api_key_channel_l233.py`（规模与形状）与 `web/src/services/api.test.ts`（行为）
        钉，这里只留后端事实，不各钉一份。
        """
        from api.routes.system_ops import router

        gated = set()
        seen = set()
        for route in router.routes:
            path = getattr(route, "path", "")
            if not path.startswith("/api/system/backups"):
                continue
            seen.add((sorted(route.methods)[0], path))
            for dep in route.dependant.dependencies:
                if dep.call is verify_api_key:
                    gated.add((sorted(route.methods)[0], path))
        assert seen == {
            ("GET", "/api/system/backups"),
            ("POST", "/api/system/backups"),
            ("POST", "/api/system/backups/{backup_id}/restore"),
            ("DELETE", "/api/system/backups/{backup_id}"),
            ("GET", "/api/system/backups/verify"),
            ("POST", "/api/system/backups/cleanup"),
        }, sorted(seen)
        assert gated == {p for p in seen if p[0] != "GET"}, sorted(gated)

    def test_the_id_and_the_receipt_timestamp_come_from_one_clock_read(self):
        """A303（**L250 收成 ①**）：`backup()` 只取一次 `datetime.now()`，id 与 timestamp 同源

        这一支只钉 AST 那一维（改前现量 2，收成 1）；AST 单独会被绕过去——把那次读数挪进
        被调用的 helper 里，`backup()` 体内照样只剩 1 次调用而跨秒对不上又回来了，所以同处
        另有一支 `test_a_second_clock_read_would_change_the_answer` 用假钟跑真备份。
        """
        tree = ast.parse(BACKUP_PY.read_text(encoding="utf-8"))
        fn = next(n for n in tree.body if isinstance(n, ast.ClassDef) and n.name == "DatasetBackup")
        backup_fn = next(n for n in fn.body if isinstance(n, ast.FunctionDef) and n.name == "backup")
        calls = [n for n in ast.walk(backup_fn)
                 if isinstance(n, ast.Call) and isinstance(n.func, ast.Attribute)
                 and n.func.attr == "now"]
        assert len(calls) == 1, f"backup() 里 datetime.now() 现量 1 次，实得 {len(calls)}"
        assert "%Y%m%d_%H%M%S" in BACKUP_PY.read_text(encoding="utf-8")

    def test_a_second_clock_read_would_change_the_answer(self, tmp_path, monkeypatch):
        """行为面：假钟只许被读一次，读第二次当场响；id 里的秒与 `timestamp` 必须对齐"""
        import augmentor.backup as bk

        real = bk.datetime
        frozen = real(2026, 10, 11, 17, 58, 59, 900000)
        read = []

        class OnceOnly:
            @classmethod
            def now(cls):
                read.append(len(read))
                assert len(read) == 1, f"`now()` 被读了 {len(read)} 次 ⇒ 秒级 id 与 timestamp 不同源"
                return frozen

        source = tmp_path / "s.json"
        source.write_text(json.dumps(ITEMS, ensure_ascii=False), encoding="utf-8")
        monkeypatch.setattr(bk, "datetime", OnceOnly)
        info = bk.DatasetBackup(str(tmp_path / "b")).backup(str(source))

        assert info.backup_id == "backup_20261011_175859", info.backup_id
        assert info.timestamp == "2026-10-11T17:58:59.900000", info.timestamp
        assert info.backup_id[-6:] == info.timestamp[11:19].replace(":", "")
        assert len(read) == 1

    def test_the_default_candidate_list_is_narrower_than_the_whitelist(self, http_with_backups):
        """A304 的**默认档**：根目录里三份 json，不带参数只回两份 `train_data*.json`

        L251 收了 A304，收法是**加档不改默认**：这一格仍是 L231 立账时那份现量，
        其余 8 处页面选择器读的就是它（宽档那一支见下一格与 `test_data_list_all_files_l251.py`）。
        """
        http, *_ = http_with_backups
        names = [f["name"] for f in http.get("/api/data/list").json()["files"]]
        assert names == ["train_data1.json", "train_dataX.json"], names
        assert "p.json" not in names

    def test_the_wide_candidate_list_is_as_wide_as_the_whitelist(self, http_with_backups):
        """A304 收口那一档：`all_files=true` 把 `p.json` 端出来，而根外的 `secret.json` 进不来"""
        http, *_ = http_with_backups
        names = [f["name"] for f in http.get("/api/data/list?all_files=true").json()["files"]]
        assert names == ["p.json", "train_data1.json", "train_dataX.json"], names
        assert "secret.json" not in names
