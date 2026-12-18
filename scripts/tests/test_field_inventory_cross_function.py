# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""字段清单工具的归因判据回归（t325 + t328）。

每个判据都是 `--check` 变红的来源，因此各自带一个反向用例：
- 跨函数 from_row 归因：拆掉 shaper 的 DTO 信息后，同一生产者必须**不再**算已消费；
- 任何没有产出列的 scope 都必须留下带 reason 的 unparsed 记录（不许静默丢弃）；
- 路由解析必须能从 `.route(...)` 链里取出 handler 名；
- helper 的列参数位置与字面量列必须能对上；
- 转发函数只有在「恰好一个行生产者」时才被归因（多生产者不猜）。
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


def test_route_handler_names_from_route_chain():
    tokens = fi.tokenize(
        'fn routes() { Router::new()'
        '.route("/a", get(alpha).post(beta))'
        '.route("/b", put(u2::gamma)); }'
    )
    assert fi._route_handler_names(tokens) == {"alpha", "beta", "gamma"}


def test_row_param_positions_and_helper_call_columns():
    signature = fi.tokenize("fn u2_s(row: &Row, col: &str) -> String")
    body = fi.tokenize("row.get(col).unwrap_or_default()")
    assert fi._row_param_positions(signature, body) == {1}
    caller = fi.tokenize('let x = u2_s(row, "xdata");')
    assert fi._helper_call_columns(caller, {"u2_s": {1}}) == {"xdata"}


def test_forwarder_gets_attribution_from_single_producer():
    """无 SELECT 的转发函数：恰好一个生产者 + 一个消费者时两处都记已消费。"""
    merged = {
        "producer": fi.HandlerInventory(select_columns={"xid", "xname"}),
        "shaper": fi.HandlerInventory(row_columns={"xid"}),
        "forwarder": fi.HandlerInventory(),
    }
    fi._propagate_cross_function(merged, {"forwarder": {"producer", "shaper"}}, {}, {})
    assert merged["producer"].row_columns == {"xid"}
    assert merged["forwarder"].row_columns == {"xid"}


def test_forwarder_not_attributed_with_multiple_producers():
    merged = {
        "p1": fi.HandlerInventory(select_columns={"xid"}),
        "p2": fi.HandlerInventory(select_columns={"xid"}),
        "shaper": fi.HandlerInventory(row_columns={"xid"}),
        "forwarder": fi.HandlerInventory(),
    }
    fi._propagate_cross_function(merged, {"forwarder": {"p1", "p2", "shaper"}}, {}, {})
    assert merged["p1"].row_columns == set()
    assert merged["p2"].row_columns == set()
