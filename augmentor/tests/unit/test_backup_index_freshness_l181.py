# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""T181：备份索引的**读侧**必须看到别的写者刚落下的那一份。

`DatasetBackup.backup()` / `delete_backup()` 都在 `path_lock` 里重读索引再改，
但 `restore()` / `list_backups()` / `get_backup_info()` 拿的是构造那一刻的
`self._index` 快照。长 lived 的管理器（SDK 调用方复用一只实例）在别人建完 /
删完备份之后：

* `list_backups()` 报得出已删的幽灵备份、看不到新建的备份；
* `restore()` 对新备份报「备份不存在」，对已删备份则照旧快照去读，错判成因；
* `get_backup_info()` 交出过期元数据。

这里用「同一备份目录上两只管理器」把窗口钉住：旧实现必红，修复后必绿。
"""

import json

import pytest

from augmentor.backup import DatasetBackup, create_backup, delete_backup
from augmentor.exceptions import BackupError


def _source(tmp_path, items):
    path = tmp_path / "dataset.json"
    path.write_text(json.dumps(items, ensure_ascii=False), encoding="utf-8")
    return str(path)


def test_held_manager_sees_backup_created_by_another_manager(tmp_path):
    """写侧重读不会顺手更新别人的内存账：读侧必须自己重读。"""
    backup_dir = str(tmp_path / "backups")
    held = DatasetBackup(backup_dir)
    assert held.list_backups() == []

    other = DatasetBackup(backup_dir)
    info = other.backup(_source(tmp_path, [{"instruction": "a"}]), name="fresh")

    assert [row["backup_id"] for row in held.list_backups()] == [info.backup_id]
    row = held.get_backup_info(info.backup_id)
    assert row is not None and row["item_count"] == 1

    restored = tmp_path / "restored.json"
    result = held.restore(info.backup_id, str(restored))
    assert result["item_count"] == 1
    assert json.loads(restored.read_text(encoding="utf-8")) == [{"instruction": "a"}]


def test_held_manager_does_not_resurrect_deleted_backup(tmp_path):
    """索引行已经摘掉的备份，旧管理器的读侧不许再报它还在。"""
    backup_dir = str(tmp_path / "backups")
    info = create_backup(_source(tmp_path, [{"instruction": "b"}]), backup_dir, name="gone")
    held = DatasetBackup(backup_dir)
    assert [row["backup_id"] for row in held.list_backups()] == [info.backup_id]

    assert delete_backup(info.backup_id, backup_dir) is True

    assert held.list_backups() == []
    assert held.get_backup_info(info.backup_id) is None
    with pytest.raises(BackupError, match="备份不存在"):
        held.restore(info.backup_id, str(tmp_path / "out.json"))
