# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t325 最小回归：跨函数 from_row 归因 + 「无列 scope 不静默丢弃」。

注入式判据：同一个 from_row 归因，去掉 shaper 的 DTO 信息后必须**不再**算已消费
（等价于把追踪拆掉会红）；并且任何没有产出列的 scope 都必须留下带 reason 的
unparsed 记录。
"""
import sys
from pathlib import Path

_SCRIPTS = (
    Path(__file__).resolve().parents[2] / "oa4rust" / "backend" / "scripts"
)
sys.path.insert(0, str(_SCRIPTS))

import field_inventory_snapshot as fi


def test_callee_names_only_counts_known_functions():
    tokens = fi.tokenize(
        "fn f() { u2_snap_list_offset(&p, 1, 2, None).await?; other(1); }"
    )
    assert fi._callee_names(tokens, {"u2_snap_list_offset"}) == {"u2_snap_list_offset"}


def test_from_row_types_reads_path_calls():
    tokens = fi.tokenize(
        "let data: Vec<SnapRow> = rows.iter().map(SnapRow::from_row).collect();"
    )
    assert fi._from_row_types(tokens) == {"SnapRow"}


def _snap_row_struct() -> fi.SerializedStruct:
    return fi.SerializedStruct(
        name="SnapRow",
        keys={"id", "name"},
        field_keys={"xid": "id", "xname": "name"},
        field_rows={"xid": {"xid"}, "xname": {"xname", "xother"}},
    )


def test_propagate_marks_producer_columns_consumed():
    merged = {
        "u2_snap_list_offset": fi.HandlerInventory(
            select_columns={"xid", "xname", "xother", "xunused"}
        ),
        "u2_snap_page_json": fi.HandlerInventory(),
        "snap_list_my": fi.HandlerInventory(),
    }
    fn_calls = {
        "snap_list_my": {"u2_snap_list_offset", "u2_snap_page_json"},
        "u2_snap_page_json": set(),
    }
    fn_from_row = {"u2_snap_page_json": {"SnapRow"}}
    fi._propagate_cross_function(merged, fn_calls, fn_from_row, {"SnapRow": _snap_row_struct()})
    producer = merged["u2_snap_list_offset"]
    assert producer.row_columns == {"xid", "xname", "xother"}
    assert producer.backed_keys == {"id", "name"}
    # 不在任何 DTO 字段候选里的列仍未被消费（归因只算交集）。
    assert "xunused" not in producer.row_columns


def test_propagate_is_the_only_reason_columns_are_consumed():
    """注入反证：拆掉 shaper 的 DTO 信息 → 同一生产者不再算已消费（工具会红）。"""
    merged = {"u2_snap_list_offset": fi.HandlerInventory(select_columns={"xid", "xname"})}
    fn_calls = {"snap_list_my": {"u2_snap_list_offset", "u2_snap_page_json"}}
    fi._propagate_cross_function(merged, fn_calls, {}, {"SnapRow": _snap_row_struct()})
    assert merged["u2_snap_list_offset"].row_columns == set()


def test_scope_without_columns_is_recorded_not_dropped(tmp_path: Path):
    src = tmp_path / "src"
    src.mkdir()
    (src / "lib.rs").write_text("pub fn helper() -> i32 { 1 }\n", encoding="utf-8")
    snap = fi.inventory_tree(src, "probe")
    scopes = {u["scope"] for u in snap["unparsed"]}
    assert "helper" in scopes, snap["unparsed"]
    assert all(u["reason"].strip() for u in snap["unparsed"])
