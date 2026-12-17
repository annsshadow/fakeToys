# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""T241：`ExperimentTracker` 的当前实验是内存快照，写回会抹掉别人记的指标。

`_current_experiment` 在 `start_experiment` 时读入，之后 `log_metric` /
`end_experiment` 都直接改它再整份写回。同一份存储上的第二只实例（CLI 与 API
并存、或 SDK 两只 tracker）记下指标后，本实例的旧快照会把对方那一格覆盖掉
—— 与 backup / version / trend / dependency 那几处同一族，只是这一处藏在一只
「把手」里而不是 `_index` 里。

旧实现上这两支必红；修法是写前在按路径的锁内重读，再改、再落盘。
"""

import json

from augmentor.tracker import ExperimentTracker


def _saved(tmp_path, run_id):
    return json.loads((tmp_path / f"{run_id}.json").read_text(encoding="utf-8"))


def test_metric_written_by_another_tracker_is_not_lost(tmp_path):
    primary = ExperimentTracker(storage_dir=str(tmp_path))
    primary.start_experiment("exp", "v1", "model")
    primary.log_metric("from_primary", 1.0)

    # 另一只实例（模拟同进程第二个 SDK 调用方，或另一个进程的 CLI）读盘后写入
    other = ExperimentTracker(storage_dir=str(tmp_path))
    other.log_metric("from_other", 2.0, experiment_id="exp")

    # 第一只实例的把手还是旧的：整份写回会把 from_other 抹掉
    primary.log_metric("after_other", 3.0)

    assert set(_saved(tmp_path, "exp")["metrics"]) == {
        "from_primary", "from_other", "after_other",
    }


def test_end_experiment_keeps_metrics_written_elsewhere(tmp_path):
    primary = ExperimentTracker(storage_dir=str(tmp_path))
    primary.start_experiment("exp", "v1", "model")
    primary.log_metric("loss", 0.5)

    other = ExperimentTracker(storage_dir=str(tmp_path))
    other.log_metric("accuracy", 0.9, experiment_id="exp")

    primary.end_experiment()

    saved = _saved(tmp_path, "exp")
    assert saved["metrics"] == {"loss": [0.5], "accuracy": [0.9]}
    assert saved["final_metrics"] == {"loss": 0.5, "accuracy": 0.9}
    assert primary._current_experiment is None
