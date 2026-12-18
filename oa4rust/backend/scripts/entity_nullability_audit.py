#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""SeaORM 实体字段 Option<T> × DDL 列可空性对齐扫描（路线图 P2-2）。

背景：oa4rust 后端有 36 个 `#[derive(DeriveEntityModel)]` 实体。字段与 DDL 的
可空性不一致时**不会 panic**（t259：SeaORM 返回 `DbErr`），但错误会拖到运行期
才暴露：
  * 列可空、字段非 `Option<T>` → 读到 NULL 行即解码失败（列表/详情整段报错）；
  * 列非空、字段 `Option<T>` → 不致命，但会让「这列到底可不可空」在代码里失真
    （插入时传 None 会被 DB 拒绝，而不是类型层面提前拦住）。

本脚本只做**词法级**交叉扫描（不依赖 cargo/宏展开），不改业务代码：

  * 从 `crates/**/src/**/*.rs`（跳过测试目录）找出 `derive(... DeriveEntityModel /
    FromQueryResult ...)` 的结构体，解析 `#[sea_orm(table_name = "...")]`、
    `#[sea_orm(column_name = "...")]`、`#[sea_orm(primary_key)]`、字段类型
    （`Option<T>` 判定可空）；
  * 复用 `scripts/row_type_audit.py` 的 `parse_migrations`（同一套 DDL 口径：
    跳过 `_rollback.sql` 与 `archive/`，按 ALTER 演进类型/NOT NULL/DEFAULT），
    并补上表级 `PRIMARY KEY (...)`（PG 里 PK 隐含 NOT NULL，行类型解析器只认
    行内 `PRIMARY KEY`）；
  * 输出不一致清单，并**永远**打印「扫描到 N 个实体 / M 个字段」，避免用
    「0 条」冒充「什么都没扫」。

分类（kind）：
  A `nullable_column_non_option`：列可空、字段非 Option（优先处理）；
  B `not_null_column_option`：列非空、字段 Option（可能是有意表达，单独归类）；
  ? `missing_column`：实体字段在迁移里找不到同名/同别名的列（表或列缺失）。

用法（在 oa4rust/backend 下）：
  python scripts/entity_nullability_audit.py                 # 打印清单
  python scripts/entity_nullability_audit.py --write         # 写基线快照
  python scripts/entity_nullability_audit.py --check         # 门禁：漂移即 exit 1
  python scripts/entity_nullability_audit.py --self-test     # 注入夹具证伪
  python scripts/entity_nullability_audit.py --check --snapshot PATH --source DIR --migrations DIR
"""
from __future__ import annotations

import argparse
import json
import re
import sys
import tempfile
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
BACKEND_ROOT = SCRIPT_DIR.parent
DEFAULT_SOURCE = BACKEND_ROOT / "crates"
DEFAULT_MIGRATIONS = BACKEND_ROOT / "migrations"
DEFAULT_SNAPSHOT = SCRIPT_DIR / "entity_nullability_audit.snapshot.json"

SCHEMA_VERSION = 1
TOOL_NAME = "scripts/entity_nullability_audit.py"
ENTITY_DERIVES = ("DeriveEntityModel", "FromQueryResult")

# 与 row_type_audit 共用同一套 DDL 解析口径（不另起一套）。
sys.path.insert(0, str(SCRIPT_DIR))
from row_type_audit import (  # noqa: E402
    CONSTRAINT_KW,
    COLTYPE_RE,
    CREATE_RE,
    KNOWN_TYPE,
    _norm_type,
    parse_migrations,
)


# ─────────────────────────── Rust 源码解析 ───────────────────────────

def strip_rust_comments(src: str) -> str:
    """去掉行注释与块注释。

    注释里的 `#[derive(DeriveEntityModel)]` 示例（crates/orm/src/lib.rs 就有一段）
    不能算真实体；字符串里的 `//`（URL）用前一个字符不是 `:` 规避。
    """
    src = re.sub(r"/\*.*?\*/", "", src, flags=re.S)
    src = re.sub(r"(^|[^:])//[^\n]*", lambda m: m.group(1), src)
    return src


DERIVE_RE = re.compile(r"#\[derive\(([^\]]*)\)\]\s*((?:#\[[^\]]*\]\s*)*)pub\s+struct\s+(\w+)\s*\{", re.S)
FIELD_RE = re.compile(r"((?:#\[[^\]]*\]\s*)*)pub\s+(\w+)\s*:\s*([^,]+),", re.S)
TABLE_NAME_RE = re.compile(r'table_name\s*=\s*"([A-Za-z0-9_]+)"')
COLUMN_NAME_RE = re.compile(r'column_name\s*=\s*"([A-Za-z0-9_]+)"')


def sea_column(field_name: str) -> str:
    """字段名 → SeaORM 默认列名。

    sea-orm-macros 的 entity_model 在字段名不等于「CamelCase 再转 snake_case」
    时用 `to_snake_case(field)`，它会去掉首尾下划线：`type_`（Rust 关键字转义）
    实际映射到列 `type`（migrations/043 就是按这个口径把 `type_` 改名成 `type`）。
    其它普通字段名保持原样。
    """
    if field_name.startswith("_") or field_name.endswith("_"):
        return field_name.strip("_")
    return field_name


def _brace_body(src: str, open_idx: int) -> str:
    """从 `{` 起按花括号配对取出结构体体（字符串里的括号不处理，实体字段没有）。"""
    depth = 0
    for i in range(open_idx, len(src)):
        ch = src[i]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0:
                return src[open_idx + 1:i]
    return src[open_idx + 1:]


def _is_test_path(path: Path) -> bool:
    parts = [p.lower() for p in path.parts]
    if "tests" in parts:
        return True
    name = path.name.lower()
    return name.startswith("tests") or "_test" in name or name.endswith("_tests.rs")


def parse_entities(source: Path) -> list[dict]:
    """返回 [{crate, file, struct, table, fields:[{name, type, optional, column, primary_key}]}]。"""
    entities: list[dict] = []
    for path in sorted(source.glob("*/src/**/*.rs")):
        if _is_test_path(path):
            continue
        text = strip_rust_comments(path.read_text(encoding="utf-8", errors="ignore"))
        rel = path.relative_to(source)
        crate = rel.parts[0]
        for m in DERIVE_RE.finditer(text):
            derives = m.group(1)
            if not any(d in derives for d in ENTITY_DERIVES):
                continue
            struct = m.group(3)
            attrs = m.group(2) or ""
            body_open = text.index("{", m.end() - 1)
            body = _brace_body(text, body_open)
            tm = TABLE_NAME_RE.search(attrs)
            table = tm.group(1).lower() if tm else None
            fields = []
            for fm in FIELD_RE.finditer(body):
                f_attrs, f_name, f_type = fm.group(1) or "", fm.group(2), fm.group(3).strip()
                if "ignore" in f_attrs or "skip" in f_attrs:
                    continue
                cm = COLUMN_NAME_RE.search(f_attrs)
                fields.append({
                    "name": f_name,
                    "type": f_type,
                    "optional": bool(re.match(r"Option\s*<", f_type)),
                    "column": (cm.group(1) if cm else sea_column(f_name)).lower(),
                    "primary_key": "primary_key" in f_attrs,
                })
            entities.append({
                "crate": crate,
                "file": str(path.relative_to(source.parent.parent)),
                "struct": struct,
                "table": table,
                "fields": fields,
            })
    return entities


# ─────────────────────────── DDL ───────────────────────────

def apply_table_level_primary_keys(tables: dict, mig_dir: Path) -> int:
    """把表级 `PRIMARY KEY (a, b)` 的列标成 NOT NULL（PG 语义），返回标记数。

    `row_type_audit.parse_migrations` 只认行内 `PRIMARY KEY`；行级约束写法
    （`id BIGINT, PRIMARY KEY (id)`）会漏，导致「实体非 Option、DDL 判可空」的假阳性。
    """
    marked = 0
    files = sorted(p for p in mig_dir.glob("*.sql") if not p.name.endswith("_rollback.sql"))
    for path in files:
        txt = path.read_text(encoding="utf-8", errors="ignore")
        for m in CREATE_RE.finditer(txt):
            table = m.group(2).lower()
            for pk in re.finditer(r"PRIMARY\s+KEY\s*\(([^)]*)\)", m.group(3), re.I):
                for raw in pk.group(1).split(","):
                    col = raw.strip().strip('"').split()[0].lower()
                    if not col or table not in tables or col not in tables[table]:
                        continue
                    ty, not_null, default = tables[table][col]
                    if not not_null:
                        tables[table][col] = (ty, True, default)
                        marked += 1
    return marked


def backfill_tables_pre_created_by_alter(tables: dict, mig_dir: Path) -> int:
    """修 `parse_migrations` 的一个建模假象：条件 ALTER 会把表「提前建成」。

    例：012 先 `IF EXISTS (...) THEN ALTER TABLE x_script ADD COLUMN ...`，
    解析器据此建出 `x_script={creator_person}`；029 的
    `CREATE TABLE IF NOT EXISTS x_script (...)` 于是被整条跳过，id/name/alias/
    validated 全丢 → 实体字段被误报「列不在迁移中」。

    判据刻意很窄：按文件顺序，某张表**第一次**出现 CREATE 时，若解析结果里
    已经有它（只可能来自更早的 ALTER），就把 CREATE 里缺的列补进去；已有
    CREATE 之后的 `CREATE TABLE IF NOT EXISTS` 一律不补，避免把后来被
    RENAME/DROP 的旧列复活。
    """
    filled = 0
    seen_create: set[str] = set()
    files = sorted(p for p in mig_dir.glob("*.sql") if not p.name.endswith("_rollback.sql"))
    for path in files:
        txt = path.read_text(encoding="utf-8", errors="ignore")
        for m in CREATE_RE.finditer(txt):
            table = m.group(2).lower()
            first_create = table not in seen_create
            seen_create.add(table)
            entry = tables.get(table)
            if entry is None or not first_create:
                continue
            cols: dict[str, tuple[str, bool, bool]] = {}
            for line in m.group(3).split(","):
                mm = COLTYPE_RE.match(line)
                if not mm or CONSTRAINT_KW.match(line.strip()):
                    continue
                if not KNOWN_TYPE.match(mm.group(2).strip()):
                    continue
                tail = mm.group(3).upper()
                cols[mm.group(1).lower()] = (
                    _norm_type(mm.group(2)),
                    "NOT NULL" in tail or "PRIMARY KEY" in tail,
                    "DEFAULT" in tail,
                )
            if not cols:
                continue
            for col, val in cols.items():
                if col not in entry:
                    entry[col] = val
                    filled += 1
    return filled

# ─────────────────────────── 扫描 ───────────────────────────

KIND_A = "nullable_column_non_option"
KIND_B = "not_null_column_option"
KIND_MISSING = "missing_column"


def scan(source: Path, migrations: Path) -> dict:
    tables = parse_migrations(migrations)
    pk_marked = apply_table_level_primary_keys(tables, migrations)
    backfilled = backfill_tables_pre_created_by_alter(tables, migrations)
    entities = parse_entities(source)

    findings: list[dict] = []
    field_count = 0
    mapped = 0
    no_table = 0
    for ent in entities:
        for f in ent["fields"]:
            field_count += 1
            if not ent["table"]:
                no_table += 1
                continue
            ddl = tables.get(ent["table"], {}).get(f["column"])
            base = {
                "crate": ent["crate"],
                "struct": ent["struct"],
                "field": f["name"],
                "column": f["column"],
                "table": ent["table"],
                "rust_type": f["type"],
                "rust_optional": f["optional"],
                "file": ent["file"],
            }
            if ddl is None:
                findings.append({**base, "kind": KIND_MISSING, "ddl_type": None, "ddl_not_null": None,
                                 "ddl_has_default": None})
                continue
            mapped += 1
            ty, not_null, default = ddl
            if not not_null and not f["optional"]:
                findings.append({**base, "kind": KIND_A, "ddl_type": ty, "ddl_not_null": False,
                                 "ddl_has_default": default})
            elif not_null and f["optional"]:
                findings.append({**base, "kind": KIND_B, "ddl_type": ty, "ddl_not_null": True,
                                 "ddl_has_default": default})
    return {
        "entities": len(entities),
        "fields": field_count,
        "mapped": mapped,
        "no_table": no_table,
        "pk_marked": pk_marked,
        "backfilled": backfilled,
        "tables": len(tables),
        "findings": findings,
    }


def finding_key(f: dict) -> str:
    return f"{f['kind']}|{f['crate']}|{f['struct']}|{f['field']}|{f['column']}"


def pretty(f: dict) -> str:
    tag = {KIND_A: "[A]", KIND_B: "[B]", KIND_MISSING: "[?]"}.get(f["kind"], "[!]")
    ddl = "列不在迁移中" if f["ddl_type"] is None else (
        f"ddl={f['ddl_type']} {'NOT NULL' if f['ddl_not_null'] else 'NULLABLE'}"
        + (" DEFAULT" if f["ddl_has_default"] else ""))
    return (
        f"{tag} {f['kind']}  crate={f['crate']} struct={f['struct']} field={f['field']} "
        f"col={f['column']} table={f['table']} {ddl} rust={f['rust_type']} "
        f"({f['file']})"
    )


def print_scan(res: dict) -> None:
    for f in sorted(res["findings"], key=finding_key):
        print(pretty(f))
    counts = {k: 0 for k in (KIND_A, KIND_B, KIND_MISSING)}
    for f in res["findings"]:
        counts[f["kind"]] += 1
    print(
        f"# 扫描到 {res['entities']} 个实体 / {res['fields']} 个字段"
        f"（可映射列 {res['mapped']}，无 table_name {res['no_table']}；"
        f"DDL 表 {res['tables']}，表级 PK 补标 NOT NULL {res['pk_marked']}，"
        f"前置 ALTER 预建表补列 {res['backfilled']}）",
        file=sys.stderr,
    )
    print(
        f"# 不一致：A 可空列/非 Option {counts[KIND_A]}，B 非空列/Option {counts[KIND_B]}，"
        f"缺列 {counts[KIND_MISSING]}，合计 {len(res['findings'])}",
        file=sys.stderr,
    )


# ─────────────────────────── 基线与门禁 ───────────────────────────

def load_snapshot(path: Path) -> dict:
    if not path.exists():
        return {"schema_version": SCHEMA_VERSION, "tool": TOOL_NAME, "findings": [], "exemptions": {}}
    return json.loads(path.read_text(encoding="utf-8"))


def write_snapshot(path: Path, res: dict, exemptions: dict[str, str]) -> None:
    payload = {
        "schema_version": SCHEMA_VERSION,
        "tool": TOOL_NAME,
        "note": "基线：已知不一致的 key 列表；exemptions 只放已人工定性、带理由的项。",
        "findings": sorted(finding_key(f) for f in res["findings"]),
        "exemptions": dict(sorted(exemptions.items())),
    }
    path.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def check(snapshot_path: Path, res: dict) -> int:
    snap = load_snapshot(snapshot_path)
    current = {finding_key(f) for f in res["findings"]}
    baseline = set(snap.get("findings", []))
    exemptions = dict(snap.get("exemptions", {}))

    stale_exempt = sorted(k for k in exemptions if k not in current)
    no_reason = sorted(k for k, v in exemptions.items() if not str(v).strip())
    new = sorted(current - baseline - set(exemptions))
    gone = sorted(baseline - current)

    for k in new:
        print(f"[NEW] {k}", file=sys.stderr)
    for k in gone:
        print(f"[GONE] {k}（基线里的不一致消失了：要么修好了要么扫描退化了，必须更新基线）", file=sys.stderr)
    for k in stale_exempt:
        print(f"[STALE-EXEMPT] {k}（豁免项已不是当前不一致，请删除豁免）", file=sys.stderr)
    for k in no_reason:
        print(f"[NO-REASON] {k}（豁免必须带理由）", file=sys.stderr)

    if new or gone or stale_exempt or no_reason:
        print(
            f"# 基线漂移：新增 {len(new)} / 消失 {len(gone)} / 过期豁免 {len(stale_exempt)} / "
            f"无理由豁免 {len(no_reason)}；"
            f"基线与当前不一致 {len(current ^ baseline)} 条",
            file=sys.stderr,
        )
        return 1
    print(
        f"# --check OK：与基线一致（当前 {len(current)} 条不一致，已豁免 {len(exemptions)} 条）",
        file=sys.stderr,
    )
    return 0


# ─────────────────────────── 自检（注入夹具） ───────────────────────────

DEMO_ENTITY = """\
use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "x_demo")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    pub note: String,
    pub amount: Option<i64>,
    #[sea_orm(column_name = "legacy_col")]
    pub renamed: Option<String>,
}
"""

DEMO_MIGRATION = """\
CREATE TABLE x_demo (
  id BIGINT,
  note TEXT,
  amount BIGINT NOT NULL,
  legacy_col TEXT,
  PRIMARY KEY (id)
);
"""


def self_test() -> int:
    ok = True

    def expect(cond: bool, msg: str) -> None:
        nonlocal ok
        print(("PASS " if cond else "FAIL ") + msg)
        ok = ok and cond

    with tempfile.TemporaryDirectory(prefix="entity-nullability-") as tmp:
        root = Path(tmp)
        src = root / "crates"
        mig = root / "migrations"
        ent_dir = src / "demo_crate" / "src" / "entities"
        ent_dir.mkdir(parents=True)
        mig.mkdir()
        ent = ent_dir / "demo.rs"
        ent.write_text(DEMO_ENTITY, encoding="utf-8")
        (mig / "001_demo.sql").write_text(DEMO_MIGRATION, encoding="utf-8")

        res = scan(src, mig)
        keys = {finding_key(f) for f in res["findings"]}
        expect(res["entities"] == 1, f"扫描器看见 1 个实体（实际 {res['entities']}）")
        expect(res["fields"] == 4, f"扫描器看见 4 个字段（实际 {res['fields']}）")
        expect(
            f"{KIND_A}|demo_crate|Model|note|note" in keys,
            "可空列 note + 非 Option 字段被点名（A）",
        )
        expect(
            f"{KIND_B}|demo_crate|Model|amount|amount" in keys,
            "非空列 amount + Option 字段被点名（B）",
        )
        expect(
            not any(k.startswith((KIND_A, KIND_B)) and "|renamed|legacy_col" in k for k in keys),
            "column_name 别名 legacy_col 正确映射，不误报",
        )
        expect(
            not any("|id|id" in k for k in keys),
            "表级 PRIMARY KEY (id) 被视为 NOT NULL，不误报 id",
        )

        snap = root / "snapshot.json"
        write_snapshot(snap, res, {})
        expect(check(snap, res) == 0, "基线写入后 --check 通过（exit 0）")

        # 豁免机制：带理由的豁免允许已知不一致；无理由 / 过期豁免必须报错。
        a_key = f"{KIND_A}|demo_crate|Model|note|note"
        all_keys = sorted(finding_key(f) for f in res["findings"])
        rest = [k for k in all_keys if k != a_key]
        custom = root / "snapshot_exempt.json"

        def write_custom(findings: list[str], exemptions: dict[str, str]) -> None:
            custom.write_text(json.dumps({
                "schema_version": SCHEMA_VERSION,
                "tool": TOOL_NAME,
                "findings": findings,
                "exemptions": exemptions,
            }), encoding="utf-8")

        write_custom(rest, {a_key: "演示：已人工定性为有意"})
        expect(check(custom, res) == 0, "带理由的豁免允许已知不一致（exit 0）")
        write_custom(rest, {a_key: "  "})
        expect(check(custom, res) == 1, "无理由的豁免必须被拒（exit 1）")
        write_custom(all_keys, {"bogus|key": "演示"})
        expect(check(custom, res) == 1, "过期豁免（已不是当前不一致）必须报错")

        # 注入一条已知不一致：新列 DDL 可空，实体字段却是非 Option。
        with ent.open("a", encoding="utf-8") as fh:
            fh.write("")
        text = ent.read_text(encoding="utf-8").replace(
            "    pub note: String,", "    pub note: String,\n    pub raw_count: i64,"
        )
        ent.write_text(text, encoding="utf-8")
        (mig / "002_inject.sql").write_text(
            "ALTER TABLE x_demo ADD COLUMN raw_count TEXT;\n", encoding="utf-8"
        )
        injected = scan(src, mig)
        inj_keys = {finding_key(f) for f in injected["findings"]}
        target = f"{KIND_A}|demo_crate|Model|raw_count|raw_count"
        expect(target in inj_keys, f"注入的不一致被点名：{target}")
        expect(check(snap, injected) == 1, "注入后 --check 变红（exit 1）")

    print("# self-test OK" if ok else "# self-test FAILED", file=sys.stderr)
    return 0 if ok else 1


# ─────────────────────────── CLI ───────────────────────────

def main() -> int:
    ap = argparse.ArgumentParser(description="SeaORM 实体 Option<T> × DDL 可空性对齐扫描（P2-2）")
    mode = ap.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true", help="与基线比对，漂移即 exit 1")
    mode.add_argument("--write", action="store_true", help="写基线快照")
    mode.add_argument("--self-test", action="store_true", help="注入夹具自检")
    ap.add_argument("--source", type=Path, default=DEFAULT_SOURCE)
    ap.add_argument("--migrations", type=Path, default=DEFAULT_MIGRATIONS)
    ap.add_argument("--snapshot", type=Path, default=DEFAULT_SNAPSHOT)
    args = ap.parse_args()

    if args.self_test:
        return self_test()

    res = scan(args.source, args.migrations)
    print_scan(res)

    if args.write:
        snap = load_snapshot(args.snapshot)
        write_snapshot(args.snapshot, res, snap.get("exemptions", {}))
        print(f"# 已写基线：{args.snapshot}", file=sys.stderr)
        return 0
    if args.check:
        return check(args.snapshot, res)
    return 0


if __name__ == "__main__":
    sys.exit(main())
