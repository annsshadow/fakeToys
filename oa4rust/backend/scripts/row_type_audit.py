#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""行读取类型审计：migrations 列类型/可空性 × `row.get::<_, T>` 目标类型。

背景：tokio-postgres 的 `Row::get::<_, T>` 在两类情况下 panic → 请求 500：
  1. 列为 NULL 而 T 非 `Option<_>`：在 NULL 上解码直接 panic
     （已修历史缺陷：general_assemble_control worktime `minutes`(t168)、
     message `xconsumer`(t174)）。
  2. 列的物理类型与 T 的 FromSql 不兼容（如 TIMESTAMP/INTEGER/NUMERIC 列按
     `String`/`Option<String>` 读，且 SELECT 未 `::text` 转换）。

本脚本对 Rust 源码与 SQL migrations 做**词法级**交叉扫描（不依赖 cargo/宏展开）：

  * 从正向 migrations（跳过 `_rollback.sql` 与 `archive/`，与运行时
    `shared::migrate::run_migrations` 口径一致）提取每个表每列的类型与
    NOT NULL / PRIMARY KEY / DEFAULT 信息，并按 ALTER 语句演进；`CREATE VIEW`
    的投影列同样并入（底层列继承，JOIN/表达式/聚合推不出时保守按可空）；
  * 从每个 `row.get::<_, T>("col")`（含 `Option<T>`）与带类型标注的
    `let x: T = row.get("col")` 提取读取目标类型与可空性；
  * 上下文推断读法（窄口径）：`match row { Some(r) => (<tuple>), None => (<tuple>) }`
    两臂同构时，若 Some 臂某下标是无 turbofish、无标注的 `r.get("col")`，
    None 臂同下标是类型明确的字面量（true/false、500i64、\"x\"），则按该类型计；
  * 把每个读取关联到其最近的字面量 SELECT 的投影表达式与 FROM 表；
    写语句的 `RETURNING` 返回行按同一口径关联（投影 = RETURNING 列，
    表 = 最近的 INSERT INTO / UPDATE / DELETE FROM 目标）；
    * 派生两类候选（failing candidates）：
       [A] 可空列（无 NOT NULL / PK）读成非 Option<T>。DEFAULT 不豁免：
           DEFAULT 只作用于省略该列的 INSERT，显式写 NULL 仍可落库
           （历史缺陷 x_cms_commend.create_time 就是 DEFAULT 列上的 NULL 行）。
       [T] DDL 类型族与 Rust 目标类型族不兼容，且投影未做 `::text` 转换
           （聚合 COALESCE/COUNT 等隐式非空，`::text`/CAST/to_char 视为已转换）
   * 测试代码排除（成体系假阳性）：测试夹具里的 `row.get` 是「刚写入已知
     非 NULL 值后读回断言」，非 Option 读不构成生产 500 风险。以下视为测试
     代码并跳过：路径含 `tests/` 目录、文件名 `tests*.rs` / `*_tests*.rs`、
     以及内联 `#[cfg(test)] mod name { ... }` 块范围内的读取。

fail-loud：DDL 无法解析直接报错；读取无法关联到 SELECT/表时静默跳过
（动态 SQL 很多，属正常），但候选清单按规范化 key 写入快照，任何新增/消失
都算漂移、`--check` 退出 1。

豁免：已人工定性为误报的候选可写进快照的 `exemptions`（key → 理由），
`--check` 仍会把它当作已知基线，但会校验每个豁免项仍是当前候选（候选消失
即报错，要求删除过期豁免），避免「静默丢弃」或「理由与代码脱节」。

用法（在 oa4rust/backend 下）：
  python scripts/row_type_audit.py                    # 打印当前候选
  python scripts/row_type_audit.py --write            # 写基线快照
  python scripts/row_type_audit.py --check            # CI 门禁：漂移即 exit 1
  python scripts/row_type_audit.py --self-test        # 自检：注入历史缺陷/词法边界必须被点名，
                                                      # 并在真实源码副本上注入一处可空列非 Option 读，
                                                      # 证明 --check 的比对逻辑必红
  python scripts/row_type_audit.py --check --snapshot PATH --source DIR --migrations DIR
"""
from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import sys
import tempfile
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
BACKEND_ROOT = SCRIPT_DIR.parent
DEFAULT_SOURCE = BACKEND_ROOT / "crates"
DEFAULT_MIGRATIONS = BACKEND_ROOT / "migrations"
DEFAULT_SNAPSHOT = SCRIPT_DIR / "row_type_audit.snapshot.json"

SCHEMA_VERSION = 1
TOOL_NAME = "scripts/row_type_audit.py"


# ─────────────────────────── DDL 解析 ───────────────────────────

TYPE_TOK = r'([A-Za-z][A-Za-z0-9_]*(?:\([^)]*\))?(?:\[\])?)'
CREATE_RE = re.compile(
    r'CREATE\s+TABLE\s+(IF\s+NOT\s+EXISTS\s+)?(?:[A-Za-z0-9_]+\.)?"?([A-Za-z0-9_]+)"?\s*\((.*?)\)\s*;',
    re.I | re.S,
)
ALTER_ADD_RE = re.compile(
    r'ALTER\s+TABLE\s+(?:[A-Za-z0-9_]+\.)?"?([A-Za-z0-9_]+)"?\s+ADD\s+COLUMN\s+'
    r'(IF\s+NOT\s+EXISTS\s+)?(?:[A-Za-z0-9_]+\.)?"?([A-Za-z0-9_]+)"?\s+'
    + TYPE_TOK + r'([^,;]*)',
    re.I,
)
ALTER_TYPE_RE = re.compile(
    r'ALTER\s+TABLE\s+(?:[A-Za-z0-9_]+\.)?"?([A-Za-z0-9_]+)"?\s+ALTER\s+COLUMN\s+'
    r'(?:[A-Za-z0-9_]+\.)?"?([A-Za-z0-9_]+)"?\s+TYPE\s+' + TYPE_TOK,
    re.I,
)
ALTER_SETNN_RE = re.compile(
    r'ALTER\s+TABLE\s+(?:[A-Za-z0-9_]+\.)?"?([A-Za-z0-9_]+)"?\s+ALTER\s+COLUMN\s+'
    r'(?:[A-Za-z0-9_]+\.)?"?([A-Za-z0-9_]+)"?\s+SET\s+NOT\s+NULL',
    re.I,
)
ALTER_DROP_RE = re.compile(
    r'ALTER\s+TABLE\s+(?:[A-Za-z0-9_]+\.)?"?([A-Za-z0-9_]+)"?\s+DROP\s+COLUMN\s+'
    r'(?:IF\s+EXISTS\s+)?(?:[A-Za-z0-9_]+\.)?"?([A-Za-z0-9_]+)"?',
    re.I,
)
ALTER_RENAME_RE = re.compile(
    r'ALTER\s+TABLE\s+(?:[A-Za-z0-9_]+\.)?"?([A-Za-z0-9_]+)"?\s+RENAME\s+COLUMN\s+'
    r'(?:[A-Za-z0-9_]+\.)?"?([A-Za-z0-9_]+)"?\s+TO\s+'
    r'(?:[A-Za-z0-9_]+\.)?"?([A-Za-z0-9_]+)"?',
    re.I,
)
CREATE_VIEW_RE = re.compile(
    r'CREATE\s+(?:OR\s+REPLACE\s+)?VIEW\s+(?:[A-Za-z0-9_]+\.)?"?([A-Za-z0-9_]+)"?\s+AS\s+(.*?);',
    re.I | re.S,
)
COLTYPE_RE = re.compile(r'^\s*"?([A-Za-z0-9_]+)"?\s+' + TYPE_TOK + r'(.*)$', re.I)
CONSTRAINT_KW = re.compile(r'^(CONSTRAINT|PRIMARY|FOREIGN|UNIQUE|CHECK|INDEX|EXCLUDE|LIKE)', re.I)
KNOWN_TYPE = re.compile(
    r'^(TEXT|VARCHAR|CHARACTER|CHAR|INTEGER|INT|BIGINT|SMALLINT|SERIAL|BIGSERIAL|'
    r'TIMESTAMP|TIMESTAMPTZ|DATE|TIME|NUMERIC|DECIMAL|REAL|DOUBLE|BOOLEAN|BOOL|'
    r'FLOAT|JSON|JSONB|UUID|BYTEA)',
    re.I,
)


def _norm_type(t: str) -> str:
    return " ".join(t.upper().replace('"', "").split())


def parse_migrations(mig_dir: Path) -> dict[str, dict[str, tuple[str, bool, bool]]]:
    """返回 {table_lower: {col_lower: (type, not_null, has_default)}}。

    按 PG 语义演进 DDL：`CREATE TABLE IF NOT EXISTS` 在表已存在时整条跳过
    （不覆盖已有列类型）；`ADD COLUMN IF NOT EXISTS` 在列已存在时跳过。
    否则会出现「后建的同名表覆盖先建表列类型」的假阳性（如 029/034 的
    x_msg_message：真实 xcreateTime 由 035 定为 TEXT，而非 034 的 TIMESTAMPTZ）。
    """
    tables: dict[str, dict[str, tuple[str, bool, bool]]] = {}

    def setcol(tbl: str, col: str, ty: str, nn: bool, default: bool) -> None:
        d = tables.setdefault(tbl.lower(), {})
        prev = d.get(col.lower())
        d[col.lower()] = (
            _norm_type(ty),
            nn or (prev[1] if prev else False),
            default or (prev[2] if prev else False),
        )

    files = sorted(p for p in mig_dir.glob("*.sql") if not p.name.endswith("_rollback.sql"))
    if not files:
        raise RuntimeError(f"migrations 目录无正向 SQL: {mig_dir}")
    for path in files:
        txt = path.read_text(encoding="utf-8", errors="ignore")
        for m in CREATE_RE.finditer(txt):
            ine_create = bool(m.group(1))
            table = m.group(2)
            if ine_create and table.lower() in tables:
                continue  # 表已存在：CREATE TABLE IF NOT EXISTS 整条跳过
            for line in m.group(3).split(","):
                mm = COLTYPE_RE.match(line)
                if not mm or CONSTRAINT_KW.match(line.strip()):
                    continue
                if not KNOWN_TYPE.match(mm.group(2).strip()):
                    continue
                tail = mm.group(3).upper()
                setcol(
                    table,
                    mm.group(1),
                    mm.group(2),
                    "NOT NULL" in tail or "PRIMARY KEY" in tail,
                    "DEFAULT" in tail,
                )
        for m in ALTER_ADD_RE.finditer(txt):
            tbl_add, ine_add = m.group(1).lower(), bool(m.group(2))
            col_add, ty_add = m.group(3), m.group(4)
            if ine_add and col_add.lower() in tables.get(tbl_add, {}):
                continue  # 列已存在：ADD COLUMN IF NOT EXISTS 不覆盖
            tail = m.group(5).upper()
            setcol(
                tbl_add,
                col_add,
                ty_add,
                "NOT NULL" in tail or "PRIMARY KEY" in tail,
                "DEFAULT" in tail,
            )
        for m in ALTER_TYPE_RE.finditer(txt):
            tbl, col, ty = m.group(1).lower(), m.group(2).lower(), _norm_type(m.group(3))
            if tbl in tables and col in tables[tbl]:
                _, _, default = tables[tbl][col]
                tables[tbl][col] = (ty, tables[tbl][col][1], default)
        for m in ALTER_SETNN_RE.finditer(txt):
            tbl, col = m.group(1).lower(), m.group(2).lower()
            if tbl in tables and col in tables[tbl]:
                ty, _, default = tables[tbl][col]
                tables[tbl][col] = (ty, True, default)
        for m in ALTER_DROP_RE.finditer(txt):
            tbl, col = m.group(1).lower(), m.group(2).lower()
            if tbl in tables:
                tables[tbl].pop(col, None)
        for m in ALTER_RENAME_RE.finditer(txt):
            tbl, old, new = m.group(1).lower(), m.group(2).lower(), m.group(3).lower()
            d = tables.get(tbl, {})
            # 列重命名继承原列的类型/NOT NULL/DEFAULT（如 043 person_unique→person_id）
            if old in d and new not in d:
                d[new] = d.pop(old)
        # CREATE VIEW：把投影列并入列类型表。视图名与底层表可能同名（本仓
        # PP_E_APPLICATION 就是 pp_e_application 的视图），所以逐列 setdefault，
        # 不覆盖已有的表定义。
        for m in CREATE_VIEW_RE.finditer(txt):
            view, body = m.group(1), m.group(2)
            sf = SELECT_FROM_RE.search(body)
            if not sf:
                continue
            under = tables.get(_table_of(sf).lower(), {})
            # 保守方向：JOIN 可能让任一侧整行为 NULL；转换/表达式也可能产出
            # NULL。推不出精确可空性时宁可标「可空」（多报候选），不标非空（漏报）。
            join_present = bool(re.search(r'\bJOIN\b', body, re.I))
            d = tables.setdefault(view.lower(), {})
            for part in _split_projections(sf.group(1)):
                p = part.strip()
                if not p:
                    continue
                am = re.search(r'\bAS\s+"?([A-Za-z0-9_]+)"?\s*$', p, re.I)
                alias = am.group(1) if am else None
                core = p[: am.start()].strip() if am else p
                cast_m = re.search(r'::\s*([A-Za-z][A-Za-z0-9_ ]*)$', core)
                cast_ty = cast_m.group(1).strip() if cast_m else None
                core_no_cast = core[: cast_m.start()].strip() if cast_m else core
                base_m = re.fullmatch(r'(?:[A-Za-z0-9_]+\.)?"?([A-Za-z0-9_]+)"?', core_no_cast)
                out_name = alias or (base_m.group(1) if base_m else None)
                if not out_name:
                    # 无别名的表达式列：PG 自行命名，词法无法可靠得到列名 → 跳过。
                    continue
                ci = under.get(base_m.group(1).lower()) if base_m else None
                if ci:
                    ty, nn, dflt = ci
                    if cast_ty:
                        ty = _norm_type(cast_ty)
                    # JOIN / 显式转换后不再保证非空。
                    nn = nn and not join_present and not cast_ty
                    d.setdefault(out_name.lower(), (ty, nn, dflt))
                    continue
                agg = re.search(r'\b(COUNT|SUM|AVG|MAX|MIN|COALESCE|NOW)\s*\(', core, re.I)
                if agg and agg.group(1).upper() == "COUNT":
                    d.setdefault(out_name.lower(), ("BIGINT", False, False))
                    continue
                # 其它表达式：若只引用一个底层列，继承其类型但按可空处理；
                # 多列/未知时无法定类型，跳过（写入文档限制）。
                refs = {
                    c.lower()
                    for c in re.findall(r'\b([A-Za-z_][A-Za-z0-9_]*)\b', core)
                    if c.lower() in under
                }
                if len(refs) == 1:
                    ty = under[refs.pop()][0]
                    d.setdefault(out_name.lower(), (ty, False, False))
    return tables


DDL_FAMILY = (
    (re.compile(r'^(TEXT|VARCHAR|CHARACTER|CHAR|JSON|JSONB|UUID|BYTEA)'), "text"),
    # 整数按宽度分族：tokio-postgres 的 FromSql 是严格对应的
    # （i16 ← INT2、i32 ← INT4、i64 ← INT8），INTEGER 列读成 i64 会运行期 panic。
    # 顺序重要：BIGINT/BIGSERIAL 必须先于 INT 前缀，SMALLINT 先于 INT。
    (re.compile(r'^(BIGINT|INT8|BIGSERIAL)\b'), "int8"),
    (re.compile(r'^(INTEGER|INT4|INT)\b'), "int4"),
    (re.compile(r'^(SMALLINT|INT2|SMALLSERIAL)\b'), "int2"),
    (re.compile(r'^(REAL|DOUBLE|FLOAT|NUMERIC|DECIMAL)'), "float"),
    (re.compile(r'^(BOOL)'), "bool"),
    (re.compile(r'^(TIMESTAMP|TIMESTAMPTZ|DATE|TIME)'), "time"),
)


def ddl_family(ty: str):
    for rx, fam in DDL_FAMILY:
        if rx.match(ty):
            return fam
    return None


RUST_FAMILY = {
    "string": "text",
    "str": "text",
    "char": "text",
    "i16": "int2",
    "i32": "int4",
    "i64": "int8",
    # 无符号/平台宽度类型没有一一对应的 SQL 宽度，保持「任意整数」旧口径。
    "u32": "anyint",
    "u64": "anyint",
    "usize": "anyint",
    "f32": "float",
    "f64": "float",
    "bool": "bool",
    "systemtime": "time",
    "naivedatetime": "time",
    "naivedate": "time",
    "primitivedatetime": "time",
}


INT_WIDTHS = {"int2", "int4", "int8"}


def families_mismatch(ddl_fam: str, rust_fam: str) -> bool:
    """DDL 类型族与 Rust 类型族是否不兼容。

    整数宽度逐一对应（int2/int4/int8）；`anyint`（u32/u64/usize）保持
    旧的「任意整数都行」口径，避免这次收紧引入无关噪声。
    """
    if ddl_fam == rust_fam:
        return False
    if rust_fam == "anyint" and ddl_fam in INT_WIDTHS:
        return False
    return True


# ─────────────────── 嵌套泛型：剥到最内层元素类型 ───────────────────

# 只剥「透明容器」：Option / Vec 的 FromSql 语义就是透传内层元素类型，
# 所以真正参与解码的是最内层。HashMap<K,V> / Result<T,E> / 元组 / 自定义 DTO
# 无法确定该看哪个参数，一律返回 None（保守：宁可不报，也不臆断）。
TRANSPARENT_WRAPPERS = ("option", "vec")


def _split_top_level(s: str, sep: str = ",") -> list[str]:
    """按顶层分隔符切分（忽略 <> () [] 内的分隔符）。"""
    parts: list[str] = []
    depth = 0
    cur: list[str] = []
    for ch in s:
        if ch in "<([":
            depth += 1
        elif ch in ">)]":
            depth -= 1
        if ch == sep and depth == 0:
            parts.append("".join(cur))
            cur = []
        else:
            cur.append(ch)
    parts.append("".join(cur))
    return parts


def _split_outer_option(ty: str) -> tuple[bool, str]:
    """`Option<T>` → (True, T)；其它 → (False, ty)。只看最外层。"""
    m = re.fullmatch(r"\s*Option\s*<\s*(.*?)\s*>\s*", ty, re.S)
    if m:
        return True, m.group(1).strip()
    return False, ty.strip()


def innermost_element_type(ty: str) -> str | None:
    """把 Option<T> / Vec<T> / Vec<Option<T>> 逐层剥到最内层元素类型。

    返回 None 表示「形态复杂、不知道」：多参数泛型、非透明容器或超过深度上限。
    非泛型类型返回去掉路径前缀的最后一段（chrono::NaiveDateTime → NaiveDateTime），
    与 RUST_FAMILY 的键口径一致。
    """
    s = ty.strip()
    for _ in range(8):  # 病态深度保护
        m = re.fullmatch(r"(?:[A-Za-z0-9_]+::)*([A-Za-z0-9_]+)\s*<\s*(.*?)\s*>", s, re.S)
        if not m:
            return s.split("::")[-1].strip() or None
        name, args = m.group(1).lower(), m.group(2)
        if name not in TRANSPARENT_WRAPPERS:
            return None
        parts = _split_top_level(args)
        if len(parts) != 1:
            return None
        s = parts[0].strip()
    return None


# ─────────────────────────── Rust 词法 ───────────────────────────

# re.S：Rust 字符串可用 `\` + 换行续行，`.` 必须跨行才算转义对，
# 否则这类多行 SQL 字面量整体匹配失败，其后的字面量还会被错配到更早的 SELECT。
STR_LIT_RE = re.compile(r'"((?:[^"\\]|\\.)*)"', re.S)
# raw string：r"..." / r#"..."# / r##"..."##（可带 b 前缀）。多行 SQL 常用它
# 避免反斜杠转义；内容按原样取，不处理转义。
RAW_STR_RE = re.compile(r'\b(?:b?r)(#*)"(.*?)"\1', re.S)


def sql_literals(txt: str):
    """返回 [(pos, text)]：普通字符串 + raw string 里的可读文本。

    raw string 范围先从普通字符串匹配里屏蔽掉（等长空格），否则 raw 内容里的
    引号会和相邻代码配对出假字面量。
    """
    items: list[tuple[int, str]] = []
    masked = list(txt)
    for m in RAW_STR_RE.finditer(txt):
        items.append((m.start(), m.group(2)))
        for i in range(m.start(), m.end()):
            masked[i] = " "
    for m in STR_LIT_RE.finditer("".join(masked)):
        items.append((m.start(), m.group(1).replace('\\"', '"')))
    items.sort()
    return items


class _Projection:
    """SELECT/ RETURNING 投影的轻量包装，保持 `_alias_expr`/`_table_of` 的
    `group(1)=投影`、`group(2)=表名` 契约，使 RETURNING 行与 SELECT 同法关联。"""

    def __init__(self, projection: str, table: str):
        self._projection = projection
        self._table = table

    def group(self, n: int) -> str:
        if n == 1:
            return self._projection
        if n == 2:
            return self._table
        raise IndexError(n)


def _matching(
    txt: str, open_pos: int, open_ch: str = "(", close_ch: str = ")"
) -> int:
    """从开括号位置找配对的闭括号（跳过字符串与注释），找不到返回 -1。"""
    depth = 0
    i = open_pos
    n = len(txt)
    quote: str | None = None
    while i < n:
        c = txt[i]
        if quote:
            if c == "\\":
                i += 2
                continue
            if c == quote:
                quote = None
        else:
            if c == '"':
                quote = '"'
            elif c == "/" and i + 1 < n and txt[i + 1] == "/":
                j = txt.find("\n", i)
                i = n if j < 0 else j
            elif c == "/" and i + 1 < n and txt[i + 1] == "*":
                j = txt.find("*/", i + 2)
                i = n if j < 0 else j + 1
            elif c == open_ch:
                depth += 1
            elif c == close_ch:
                depth -= 1
                if depth == 0:
                    return i
        i += 1
    return -1


def _mask_turbofish(s: str) -> str:
    """把 `::<...>` 泛型参数等长替换为空格，避免其中的逗号被当成元组分隔符。"""
    out = list(s)
    for m in re.finditer(r'::<', s):
        start = m.start()
        if out[start] == " ":
            continue  # 已被前一个 turbofish 覆盖
        depth = 0
        i = m.end() - 1
        while i < len(s):
            if s[i] == "<":
                depth += 1
            elif s[i] == ">":
                depth -= 1
                if depth == 0:
                    break
            i += 1
        for j in range(start, min(i + 1, len(s))):
            out[j] = " "
    return "".join(out)


def _split_with_pos(s: str, base: int) -> list[tuple[int, str]]:
    """按顶层逗号切分并保留每段在原文中的绝对起始位置（turbofish 内的逗号不计）。"""
    masked = _mask_turbofish(s)
    parts: list[tuple[int, str]] = []
    depth = 0
    start = 0
    for idx, ch in enumerate(masked):
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
        elif ch == "," and depth == 0:
            parts.append((base + start, s[start:idx]))
            start = idx + 1
    parts.append((base + start, s[start:]))
    return parts


# .get::<_, T>(...) / .get::<_, Option<T>>(...) 带 turbofish
# 类型路径：允许限定名（chrono::NaiveDateTime / uuid::Uuid），只取最后一段做类型族判定。
TYPE_PATH = r'(?:[A-Za-z0-9_]+::)*([A-Za-z0-9_]+)'
GET_TURBO_RE = re.compile(
    r'\.get\s*::<\s*_\s*,\s*(Option\s*<)?\s*' + TYPE_PATH + r'\s*>?\s*>\s*\(\s*"([A-Za-z0-9_]+)"\s*\)'
)
# let x: T = row.get("col") / let x: Option<T> = row.get("col")
GET_LET_RE = re.compile(
    r'let\s+[A-Za-z0-9_]+\s*:\s*(Option\s*<)?\s*' + TYPE_PATH + r'\s*>?\s*=\s*[^;]{0,160}?\.get\s*\(\s*"([A-Za-z0-9_]+)"\s*\)'
)

# 简单类型与 Option<简单类型> 已由上面两条正则覆盖；嵌套解析只收其余形态，
# 避免同一读取被算两次。
_SIMPLE_TYPE = r"(?:[A-Za-z0-9_]+::)*[A-Za-z0-9_]+"
_ALREADY_HANDLED = re.compile(
    r"^(?:" + _SIMPLE_TYPE + r"|Option\s*<\s*" + _SIMPLE_TYPE + r"\s*>)$"
)


def _angle_body(txt: str, start: int) -> tuple[str, int] | None:
    """start 指向 '<' 之后；返回 (尖括号内原文, 配对 '>' 之后的下标)。"""
    depth = 1
    i = start
    while i < len(txt) and depth:
        if txt[i] == "<":
            depth += 1
        elif txt[i] == ">":
            depth -= 1
        i += 1
    if depth:
        return None
    return txt[start : i - 1], i


def nested_generic_reads(txt: str) -> list[tuple[int, str, str, str]]:
    """两条类型正则匹配不到的嵌套泛型读 → [(pos, 完整类型, 列名, 接收者)]。

    `GET_TURBO_RE` 的 TYPE_PATH 只认裸类型名，遇到 `Option<Vec<String>>` 这种
    带 `<...>` 的参数整体匹配失败（实测 None）—— 生产 6 处 `Option<Vec<String>>`
    读因此完全不可见。这里按尖括号配对取出**完整类型文本**，再交给
    `_split_outer_option` / `innermost_element_type` 分层解析。
    """
    out: list[tuple[int, str, str, str]] = []
    for m in re.finditer(r"\.get\s*::<\s*", txt):
        got = _angle_body(txt, m.end())
        if not got:
            continue
        inner, end = got
        tm = re.match(r"\s*_\s*,\s*(.*)$", inner, re.S)
        if not tm:
            continue
        full = tm.group(1).strip()
        if _ALREADY_HANDLED.match(full):
            continue
        cm = re.match(r'\s*\(\s*"([A-Za-z0-9_]+)"', txt[end:])
        # m.start() 就指向 '.'，所以接收者在前缀末尾（不含点）。
        rm = re.search(r"([A-Za-z_][A-Za-z0-9_]*)\s*$", txt[: m.start()])
        if not cm or not rm:
            continue
        out.append((m.start(), full, cm.group(1), rm.group(1)))
    for m in re.finditer(r"let\s+[A-Za-z0-9_]+\s*:\s*", txt):
        eq = txt.find("=", m.end())
        if eq < 0:
            continue
        full = txt[m.end() : eq].strip()
        if not full or _ALREADY_HANDLED.match(full):
            continue
        # 保守：只认 RHS 直接就是 `<接收者>.get("col")` 的形态。
        # 若放宽成「200 字内出现 .get」，集合类型的注解会被错误归因
        # （实测：`let events: Vec<CalendarEvent> = rows.iter().map(|r| r.get("calendar_id"))`
        # 会把整个 Vec 当成 calendar_id 的读取类型，凭空造出 [A] 假阳性）。
        rm = re.match(r'\s*([A-Za-z_][A-Za-z0-9_]*)\s*\.\s*get\s*\(\s*"([A-Za-z0-9_]+)"', txt[eq + 1 :])
        if not rm:
            continue
        out.append((m.start(), full, rm.group(2), rm.group(1)))
    return out


AGG_RE = re.compile(r'\b(COUNT|SUM|MAX|MIN|AVG|COALESCE|NOW|CURRENT_)\s*\(', re.I)
# 投影对源列做了任意显式 `::type` / CAST(... AS ...) / to_char 转换，即视为
# 已转换，跳过 DDL 类型族比对（如 `maintenance_mode::bool` 读 Option<bool>）。
CAST_TEXT_RE = re.compile(r'::\s*[A-Za-z]|\bCAST\s*\(|to_char\s*\(', re.I)
SELECT_FROM_RE = re.compile(r'\bSELECT\s+(.*?)\bFROM\s+(?:ONLY\s+)?([A-Za-z0-9_."]+)', re.I | re.S)
# UPDATE/INSERT/DELETE 的 RETURNING 返回行：投影与写入目标表。
RETURNING_RE = re.compile(r'\bRETURNING\b(.*)$', re.I | re.S)
WRITE_TABLE_RE = re.compile(
    r'\b(?:INSERT\s+INTO|UPDATE|DELETE\s+FROM)\s+(?:ONLY\s+)?([A-Za-z0-9_."]+)', re.I
)


# ── 上下文推断读法（窄口径）──
# 只认可确证的形态：match 的两个分支返回同构元组，Some 臂某下标是
# `r.get("col")`（无 turbofish、无标注），None 臂同下标是类型明确的字面量。
# 元组各元素类型必须统一，故该读的目标类型就是字面量的类型。
MATCH_TUPLE_RE = re.compile(r'\bmatch\s+[A-Za-z0-9_.]+\s*\{', re.S)
SOME_ARM_RE = re.compile(r'\bSome\s*\(\s*([A-Za-z0-9_]+)\s*\)\s*=>\s*\(', re.S)
NONE_ARM_RE = re.compile(r'\bNone\s*=>\s*\(', re.S)
LITERAL_TYPES = (
    (re.compile(r'^(true|false)$', re.I), "bool"),
    (re.compile(r'^-?\d+i64$'), "i64"),
    (re.compile(r'^-?\d+i32$'), "i32"),
    (re.compile(r'^-?\d+f64$'), "f64"),
    (re.compile(r'^-?\d+f32$'), "f32"),
    (re.compile(r'^".*"$', re.S), "String"),
)


def inferred_reads(txt: str) -> list[tuple[int, str, str, bool]]:
    """上下文推断读法 → [(pos, rust_type, column, is_option)]。"""
    out: list[tuple[int, str, str, bool]] = []
    for m in MATCH_TUPLE_RE.finditer(txt):
        open_pos = m.end() - 1
        close_pos = _matching(txt, open_pos, "{", "}")
        if close_pos < 0:
            continue
        block = txt[open_pos : close_pos + 1]
        sm = SOME_ARM_RE.search(block)
        nm = NONE_ARM_RE.search(block)
        if not sm or not nm:
            continue
        some_open = open_pos + sm.end() - 1
        none_open = open_pos + nm.end() - 1
        some_close = _matching(txt, some_open)
        none_close = _matching(txt, none_open)
        if min(some_close, none_close) < 0:
            continue
        some_elems = _split_with_pos(txt[some_open + 1 : some_close], some_open + 1)
        none_elems = _split_with_pos(txt[none_open + 1 : none_close], none_open + 1)
        bind = sm.group(1)
        for (spos, selem), (_, nelem) in zip(some_elems, none_elems):
            # 元素里可能夹注释（如对可空性的说明），匹配前先剥掉行注释。
            selem_clean = re.sub(r'//[^\n]*', '', selem)
            em = re.fullmatch(
                r'\s*' + re.escape(bind) + r'\.get\s*\(\s*"([A-Za-z0-9_]+)"\s*\)\s*',
                selem_clean,
            )
            if not em:
                continue
            lit = nelem.strip()
            ty = next((t for rx, t in LITERAL_TYPES if rx.match(lit)), None)
            if ty is None:
                continue
            out.append((spos, ty, em.group(1), False))
    return out


# ── DTO from_row 跨函数关联 ──
# `Foo::from_row(&row)` 的解码类型定义在 Foo 的 from_row 体内，SELECT 却在调用点：
# 单文件词法扫描两边都看不到对方，这是成体系的漏检面。
IMPL_RE = re.compile(r'\bimpl\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{', re.S)
FROM_ROW_FN_RE = re.compile(r'\bfn\s+from_row\s*\(([^)]*)\)', re.S)
FROM_ROW_CALL_RE = re.compile(
    r'\b([A-Za-z_][A-Za-z0-9_]*)\s*::\s*from_row\s*\(\s*&?\s*([A-Za-z_][A-Za-z0-9_]*)\s*\)'
)


def collect_from_row_bodies(files: list[Path]) -> dict[str, list[tuple[str, str]]]:
    """收集 DTO 名 → [(row 参数名, from_row 函数体)]。"""
    out: dict[str, list[tuple[str, str]]] = {}
    for path in files:
        txt = path.read_text(encoding="utf-8", errors="ignore")
        for m in IMPL_RE.finditer(txt):
            end = _matching(txt, m.end() - 1, "{", "}")
            if end < 0:
                continue
            block = txt[m.end() : end]
            fm = FROM_ROW_FN_RE.search(block)
            if not fm:
                continue
            pm = re.search(r'([A-Za-z_][A-Za-z0-9_]*)\s*:', fm.group(1))
            if not pm:
                continue
            bopen = block.find("{", fm.end())
            if bopen < 0:
                continue
            bend = _matching(block, bopen, "{", "}")
            if bend < 0:
                continue
            out.setdefault(m.group(1), []).append((pm.group(1), block[bopen : bend + 1]))
    return out


def _body_reads(body: str, param: str) -> list[tuple[str, str, bool]]:
    """from_row 体内以 row 参数为接收者的读 → [(rust_type, column, is_option)]。"""
    out: list[tuple[str, str, bool]] = []
    getter = re.compile(r'\b' + re.escape(param) + r'\s*\.\s*get')
    for m in GET_TURBO_RE.finditer(body):
        if getter.search(m.group(0)):
            out.append((m.group(2), m.group(3), m.group(1) is not None))
    for m in GET_LET_RE.finditer(body):
        if getter.search(m.group(0)):
            out.append((m.group(2), m.group(3), m.group(1) is not None))
    for _pos, full, col, recv in nested_generic_reads(body):
        if recv != param:
            continue
        is_opt, ty = _split_outer_option(full)
        out.append((ty, col, is_opt))
    for pos, ty, col, is_opt in inferred_reads(body):
        rm = re.match(r'\s*([A-Za-z_][A-Za-z0-9_]*)\s*\.\s*get', body[pos:])
        if rm and rm.group(1) == param:
            out.append((ty, col, is_opt))
    return out


def _split_projections(projection: str) -> list[str]:
    parts: list[str] = []
    depth = 0
    cur: list[str] = []
    for ch in projection:
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
        if ch == "," and depth == 0:
            parts.append("".join(cur))
            cur = []
        else:
            cur.append(ch)
    parts.append("".join(cur))
    return parts


def _alias_expr(projection: str, col: str) -> str | None:
    for p in _split_projections(projection):
        p = p.strip()
        m = re.search(r'\bAS\s+"?([A-Za-z0-9_]+)"?\s*$', p, re.I)
        if m and m.group(1).lower() == col.lower():
            return p
        base = p.split(".")[-1].strip('"').split("::")[0].strip().lower()
        if re.fullmatch(r'[A-Za-z0-9_." :]+', p) and base == col.lower():
            return p
    return None


def _source_column(expr: str, alias: str) -> str:
    """从投影表达式解析出底层 DDL 列名：`minutes AS mins` → minutes。

    仅接受简单列引用（可带 `::type` 转换、表限定、引号）；表达式列
    （COALESCE/运算/函数）返回原 alias，让调用方跳过 DDL 查表。
    """
    core = re.sub(r'\bAS\s+"?[A-Za-z0-9_]+"?\s*$', "", expr.strip(), flags=re.I).strip()
    core = core.split("::")[0].strip()
    m = re.fullmatch(r'(?:[A-Za-z0-9_]+\.)?"?([A-Za-z0-9_]+)"?', core)
    return m.group(1) if m else alias


def _table_of(full_match: re.Match) -> str:
    return full_match.group(2).strip('"').split(".")[-1]


# ─────────────────── 测试代码识别（成体系假阳性排除） ───────────────────

# 独立测试文件名：tests.rs / tests_u2.rs / tests_generated.rs / tests_manual.rs
# / security_gate_tests_r6.rs 等；以及 tests/ 集成测试目录下的任意 .rs。
TEST_FILENAME_RE = re.compile(r'^(tests?|.*_tests?)(\.rs)?$', re.I)
# 内联 `#[cfg(test)] mod name {`：允许 cfg 与 mod 之间夹其它属性
# （如 `#[allow(clippy::module_inception)]`），捕获到 mod 的 `{` 用于括号配对。
CFG_TEST_MOD_RE = re.compile(
    r'#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]\s*'
    r'(?:#\s*\[[^\]]*\]\s*)*'
    r'mod\s+[A-Za-z0-9_]+\s*\{',
    re.I,
)


def is_test_file(path: Path) -> bool:
    """路径含 `tests/` 目录或文件名匹配 tests*.rs / *_tests.rs。"""
    parts = [p.lower() for p in path.parts]
    if "tests" in parts:
        return True
    return bool(TEST_FILENAME_RE.match(path.stem))


def inline_test_ranges(txt: str) -> list[tuple[int, int]]:
    """返回内联 `#[cfg(test)] mod name { ... }` 的字节区间 [(start, end)]。

    用大括号配对找块尾；跳过字符串与行/块注释里的括号，避免误配。
    """
    ranges: list[tuple[int, int]] = []
    for m in CFG_TEST_MOD_RE.finditer(txt):
        open_pos = txt.find("{", m.start(), m.end())
        if open_pos < 0:
            continue
        depth = 0
        i = open_pos
        n = len(txt)
        quote: str | None = None
        while i < n:
            c = txt[i]
            if quote:
                if c == "\\":
                    i += 2
                    continue
                if c == quote:
                    quote = None
            else:
                if c == '"':
                    quote = '"'
                elif c == "/" and i + 1 < n and txt[i + 1] == "/":
                    j = txt.find("\n", i)
                    i = n if j < 0 else j
                elif c == "/" and i + 1 < n and txt[i + 1] == "*":
                    j = txt.find("*/", i + 2)
                    i = n if j < 0 else j + 1
                elif c == "{":
                    depth += 1
                elif c == "}":
                    depth -= 1
                    if depth == 0:
                        ranges.append((m.start(), i))
                        break
            i += 1
    return ranges


def _in_test_code(path: Path, pos: int, test_ranges: list[tuple[int, int]]) -> bool:
    return is_test_file(path) or any(a <= pos <= b for a, b in test_ranges)


def _classify(
    tables: dict, tbl: str, expr: str, col: str, ty: str, is_opt: bool
) -> tuple[str, str] | None:
    """按 DDL 可空性/类型族判定一条读，返回 (class, ddl_type) 或 None。"""
    if AGG_RE.search(expr):
        return None
    ci = tables.get(tbl.lower(), {}).get(_source_column(expr, col).lower())
    if not ci:
        return None
    ddl_ty, not_null, _has_default = ci
    df = ddl_family(ddl_ty)
    # 嵌套泛型剥到最内层再比类型族（Option<Vec<String>> → String）；
    # 外层 Option 的 panic 判定仍只看 is_opt，不受这里影响。
    inner = innermost_element_type(ty)
    rf = RUST_FAMILY.get(inner.lower()) if inner else None
    # DEFAULT 不再豁免：它只覆盖「INSERT 省略该列」，显式 NULL 仍可写入。
    if not is_opt and not not_null:
        return "A", ddl_ty
    if df and rf and families_mismatch(df, rf) and not CAST_TEXT_RE.search(expr):
        return "T", ddl_ty
    return None


def _finding(
    path: Path, txt: str, pos: int, col: str, tbl: str, ddl_ty: str, ty: str, is_opt: bool, expr: str
) -> dict:
    return {
        "class": "",
        "file": str(path),
        "line": txt.count("\n", 0, pos) + 1,
        "column": col,
        "table": tbl,
        "ddl_type": ddl_ty,
        "rust_type": ("Option<" + ty + ">" if is_opt else ty),
        "expr": expr.strip()[:120],
    }


def scan_source(source: Path, tables: dict) -> list[dict]:
    findings: list[dict] = []
    files = sorted(source.rglob("*.rs")) if source.is_dir() else [source]
    dto_bodies = collect_from_row_bodies(files)
    for path in files:
        # 成体系假阳性：独立测试文件的 row.get 是写入后读回断言，跳过整文件。
        if is_test_file(path):
            continue
        txt = path.read_text(encoding="utf-8", errors="ignore")
        # 内联 `#[cfg(test)] mod {}` 块内的读取同样跳过。
        test_ranges = inline_test_ranges(txt)
        selects: list[tuple[int, re.Match]] = []
        for pos, s in sql_literals(txt):
            sf = SELECT_FROM_RE.search(s)
            if sf:
                selects.append((pos, sf))
                continue
            # 写语句的 RETURNING 返回行同样参与关联；含 SELECT 的混合语句保留
            # SELECT 口径，避免同一字面量两个表互相抢关联。
            rm = RETURNING_RE.search(s)
            if not rm:
                continue
            tm = WRITE_TABLE_RE.search(s[: rm.start()])
            if tm:
                selects.append((pos, _Projection(rm.group(1), tm.group(1))))
        reads: list[tuple[int, str, str, bool]] = []
        for m in GET_TURBO_RE.finditer(txt):
            reads.append((m.start(), m.group(2), m.group(3), m.group(1) is not None))
        for m in GET_LET_RE.finditer(txt):
            reads.append((m.start(), m.group(2), m.group(3), m.group(1) is not None))
        # 盲区②：带嵌套泛型的 turbofish / let 标注（上两条正则整体匹配不到）。
        for pos, full, col, _recv in nested_generic_reads(txt):
            is_opt, ty = _split_outer_option(full)
            reads.append((pos, ty, col, is_opt))
        # 盲区①：无 turbofish、无标注的 get，类型由上下文推断。
        reads.extend(inferred_reads(txt))
        for pos, ty, col, is_opt in reads:
            if _in_test_code(path, pos, test_ranges):
                continue
            nearest = [sf for sp, sf in selects if 0 <= pos - sp < 4000]
            if not nearest:
                continue
            sf = nearest[-1]
            expr = _alias_expr(sf.group(1), col)
            if expr is None:
                continue
            tbl = _table_of(sf)
            got = _classify(tables, tbl, expr, col, ty, is_opt)
            if got:
                f = _finding(path, txt, pos, col, tbl, got[1], ty, is_opt, expr)
                f["class"] = got[0]
                findings.append(f)
        # DTO from_row 跨函数关联：读取类型在 DTO 体内，SELECT 在调用点。
        for m in FROM_ROW_CALL_RE.finditer(txt):
            if _in_test_code(path, m.start(), test_ranges):
                continue
            bodies = dto_bodies.get(m.group(1))
            if not bodies:
                continue
            nearest = [sf for sp, sf in selects if 0 <= m.start() - sp < 4000]
            if not nearest:
                continue
            sf = nearest[-1]
            tbl = _table_of(sf)
            for param, body in bodies:
                for ty, col, is_opt in _body_reads(body, param):
                    expr = _alias_expr(sf.group(1), col)
                    if expr is None:
                        continue
                    got = _classify(tables, tbl, expr, col, ty, is_opt)
                    if got:
                        f = _finding(path, txt, m.start(), col, tbl, got[1], ty, is_opt, expr)
                        f["class"] = got[0]
                        findings.append(f)
    findings.sort(key=lambda f: (f["class"], f["file"], f["line"], f["column"]))
    return findings


def _norm_file(file_str: str) -> str:
    """把文件路径归一化为相对 backend 根的 POSIX 路径，消除 checkout 位置差异。

    快照是入库基线，若写入绝对路径则换机/CI checkout 到不同根目录时全部 key
    都会漂移，门禁形同虚设；同时仓库规则禁止提交机器特定绝对路径。
    """
    p = Path(file_str)
    try:
        return p.resolve().relative_to(BACKEND_ROOT).as_posix()
    except (ValueError, OSError):
        # 临时目录里的 fixture（self_test）不在 backend 根下，保留其 POSIX 形式。
        return p.as_posix()


def finding_key(f: dict) -> str:
    # 行号不进 key：加注释/改格式不视为漂移；文件+列+类+类型足以点名。
    # 文件用相对 backend 的 POSIX 路径：换机/CI checkout 到不同根目录不漂移。
    return "|".join(
        [f["class"], _norm_file(f["file"]), f["column"], f["table"], f["ddl_type"], f["rust_type"]]
    )


# ─────────────────────────── CLI ───────────────────────────

def _pretty(findings: list[dict]) -> str:
    if not findings:
        return "  (无候选)"
    return "\n".join(
        f"  [{f['class']}] {f['file']}:{f['line']} "
        f"col={f['column']} table={f['table']} ddl={f['ddl_type']} "
        f"rust={f['rust_type']} expr={f['expr']!r}"
        for f in findings
    )


# 注入自检用的三处「可空列 + 非 Option 读」：普通 turbofish、上下文推断、
# RETURNING 返回行各一，确保任何一条扫描面失效都会让注入自检变红。
INJECT_FIXTURE = """\
pub async fn injected_probe() {
    let rows = client.query(
        "SELECT id, minutes FROM x_general_assemble_worktime",
        &[]).await?;
    for row in &rows {
        let _ = row.get::<_, i64>("minutes");
    }
}

pub async fn injected_inferred() {
    let row = client.query_opt(
        "SELECT enabled, max_component_count FROM x_component_assemble_control_config WHERE id = 'default'",
        &[]).await?;
    let (enabled, max_component_count) = match row {
        Some(r) => (r.get("enabled"), r.get::<_, Option<i64>>("max_component_count").unwrap_or(500)),
        None => (true, 500i64),
    };
    let _ = (enabled, max_component_count);
}

pub async fn injected_returning() {
    let row = client.query_one(
        "UPDATE x_cms_file SET name = 'x' WHERE id = 'y' RETURNING id, size",
        &[]).await?;
    let _size: i64 = row.get("size");
}

pub async fn injected_qualified() {
    let rows = client.query(
        "SELECT id, created_at FROM auth_session",
        &[]).await?;
    for row in &rows {
        let _ = row.get::<_, chrono::NaiveDateTime>("created_at");
    }
}

// 整数宽度：INTEGER 列（x_org_group.level，INT4）读成 i64 会运行期 panic
// （tokio-postgres 的 i64 FromSql 只接受 INT8），必须被点名。
pub async fn injected_int4_as_i64() {
    let row = client.query_one(
        "SELECT id, level FROM x_org_group WHERE id = 'g'",
        &[]).await?;
    let x: i64 = row.get("level");
    let _ = x;
}

struct InjectedDto {
    mobile: String,
}
impl InjectedDto {
    fn from_row(row: &Row) -> Self {
        let mobile: String = row.get("mobile");
        Self { mobile }
    }
}
pub async fn injected_dto() {
    let row = client.query_one(
        "SELECT id, mobile FROM x_org_person WHERE id = 'p'",
        &[]).await?;
    let _ = InjectedDto::from_row(&row);
}
"""
INJECT_EXPECTS = (
    "|minutes|x_general_assemble_worktime|BIGINT|i64",
    "|enabled|x_component_assemble_control_config|BOOLEAN|bool",
    "|size|x_cms_file|BIGINT|i64",
    "|created_at|auth_session|TIMESTAMP|NaiveDateTime",
    "|mobile|x_org_person|VARCHAR(50)|String",
    "|level|x_org_group|INTEGER|i64",
)


def injection_check(source: Path, snapshot_path: Path, tables: dict) -> tuple[bool, str]:
    """在真实源码副本上注入一处可空列非 Option 读，证明 --check 的比对必红。

    基线为 0 条时，扫描器静默失效与「确实无缺陷」都会输出 0；这里复用 --check
    的集合比对（当前候选 − 基线），注入后必须出现新增项，否则说明尺子坏了。
    """
    label = "注入自检: 人为注入可空列非 Option 读后 --check 必须红并点名注入项"
    try:
        baseline = json.loads(snapshot_path.read_text(encoding="utf-8"))
    except (ValueError, OSError) as exc:
        return False, f"{label}（基线不可读: {exc}）"
    old = set(baseline.get("findings", []))
    tmp = Path(tempfile.mkdtemp(prefix="row_type_audit_inject_"))
    try:
        # 镜像真实 .rs 源码（硬链接优先，跨卷回退复制），只多一个注入文件。
        for p in source.rglob("*.rs"):
            dst = tmp / p.relative_to(source)
            dst.parent.mkdir(parents=True, exist_ok=True)
            try:
                os.link(p, dst)
            except OSError:
                shutil.copy2(p, dst)
        # 副本先自扫一遍：除文件段外必须与真实基线逐项相等，才说明这份副本能
        # 代表 --check 的输入（临时目录在 backend 根之外，key 的文件段不同）。
        def sans_file(k: str) -> str:
            parts = k.split("|")
            return "|".join([parts[0]] + parts[2:])

        base_cur = {finding_key(f) for f in scan_source(tmp, tables)}
        if {sans_file(k) for k in base_cur} != {sans_file(k) for k in old}:
            diff = sorted({sans_file(k) for k in base_cur} ^ {sans_file(k) for k in old})
            return False, f"{label}（源码副本基线与快照不一致: {diff[:3]}）"
        injected = tmp / "injected_probe.rs"
        injected.write_text(INJECT_FIXTURE, encoding="utf-8")
        cur = {finding_key(f) for f in scan_source(tmp, tables)}
        added = sorted(cur - base_cur)
        removed = sorted(base_cur - cur)
        named = [exp for exp in INJECT_EXPECTS if any(exp in k for k in added)]
        if added and not removed and len(named) == len(INJECT_EXPECTS):
            return True, label
        return False, (
            f"{label}（added={added[:3]} removed={removed[:3]} named={named}）"
        )
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def self_test(source: Path, mig_dir: Path, snapshot_path: Path) -> int:
    """注入已修历史缺陷 + 词法边界 + 一次真实源码注入，验证扫描判据与 --check 牙齿。"""
    pre_fix = """
pub async fn worktime_forwarddays() {
    let rows = client.query(
        "SELECT id, minutes, creator FROM x_general_assemble_worktime",
        &[]).await?;
    for row in &rows {
        let _ = Value::String(row.get::<_, i64>("minutes").to_string());
    }
}
pub async fn worktime_forwardminutes() {
    let rows = client.query(
        "SELECT id, minutes FROM x_general_assemble_worktime",
        &[]).await?;
    for row in &rows {
        let record_minutes: i64 = row.get("minutes");
    }
}
pub async fn update_single() {
    let rows = client.query(
        "SELECT id, title, xconsumer FROM x_msg_message WHERE id = $1",
        &[]).await?;
    let owner = rows[0].get::<_, String>("xconsumer");
    let _ = owner;
}
// 类型族错配：INTEGER 列按 Option<String> 读且无 ::text
pub async fn timestamp_as_string() {
    let rows = client.query(
        "SELECT id, minutes AS mins FROM x_general_assemble_worktime",
        &[]).await?;
    for row in &rows {
        let _: Option<String> = row.get::<_, Option<String>>("mins");
    }
}
// 整数宽度错配：INTEGER 列（INT4）读成 i64 必须命中 [T]
// （tokio-postgres 的 i64 FromSql 只接受 INT8，INT4 会运行期 panic）
pub async fn int4_as_i64() {
    let rows = client.query(
        "SELECT id, level FROM x_org_group",
        &[]).await?;
    for row in &rows {
        let level: i64 = row.get("level");
        let _ = level;
    }
}
// 行继续符（反斜杠 + 换行）的多行 SQL 字面量：旧词法器在这里整个丢字面量
pub async fn continued_sql_literal() {
    let rows = client.query(
        "SELECT id, creator, name \\
         FROM x_work",
        &[]).await?;
    for row in &rows {
        let _ = row.get::<_, String>("creator");
    }
}
// DEFAULT 不是非空保证：显式 NULL 仍可落库
pub async fn default_column_as_string() {
    let rows = client.query(
        "SELECT id, status FROM x_process_definition",
        &[]).await?;
    for row in &rows {
        let _ = row.get::<_, String>("status");
    }
}
// raw string SQL：普通字符串词法器看不到
pub async fn raw_string_sql() {
    let rows = client.query(
        r#"SELECT id, activity_token FROM x_task"#,
        &[]).await?;
    for row in &rows {
        let _ = row.get::<_, String>("activity_token");
    }
}
// 上下文推断：无 turbofish、无标注，类型由 None 分支字面量统一推断
pub async fn inferred_tuple_bool() {
    let row = client.query_opt(
        "SELECT enabled, max_component_count FROM x_component_assemble_control_config WHERE id = 'default'",
        &[]).await?;
    let (enabled, max_component_count) = match row {
        Some(r) => (r.get("enabled"), r.get::<_, Option<i64>>("max_component_count").unwrap_or(500)),
        None => (true, 500i64),
    };
    let _ = (enabled, max_component_count);
}
// RETURNING 返回行：写语句没有 SELECT，旧实现完全不关联
pub async fn returning_nullable_column() {
    let row = client.query_one(
        "UPDATE x_cms_file SET name = 'x' WHERE id = 'y' RETURNING id, size",
        &[]).await?;
    let size: i64 = row.get("size");
}
// 限定类型路径：旧正则只认裸类型名，chrono::NaiveDateTime 整个读被漏掉
pub async fn qualified_type_read() {
    let rows = client.query(
        "SELECT id, created_at FROM auth_session",
        &[]).await?;
    for row in &rows {
        let created: chrono::NaiveDateTime = row.get("created_at");
        let _ = created;
    }
}
pub async fn qualified_turbo_read() {
    let rows = client.query(
        "SELECT id, created_at FROM auth_person",
        &[]).await?;
    for row in &rows {
        let _ = row.get::<_, chrono::NaiveDateTime>("created_at");
    }
}
// 视图列：PP_E_APPLICATION 的 xkey 只存在于视图（映射 xid），不解析视图就完全不可见
pub async fn view_nullable_column() {
    let rows = client.query(
        "SELECT xid, xkey FROM PP_E_APPLICATION",
        &[]).await?;
    for row in &rows {
        let _ = row.get::<_, String>("xkey");
    }
}
// DTO from_row 跨函数：解码类型在 DTO 体内（位于 SELECT 之前，单文件扫描看不到），
// SELECT 在调用点。
pub struct DtoProbe {
    target_type: String,
}
impl DtoProbe {
    pub fn from_row(row: &Row) -> Self {
        let target_type: String = row.get("target_type");
        Self { target_type }
    }
}
pub async fn dto_from_row_call() {
    let row = client.query_one(
        "SELECT id, target_type FROM x_correlation WHERE from_type = 'a'",
        &[]).await?;
    let _ = DtoProbe::from_row(&row);
}
// 嵌套泛型内层类型：外层 Option 安全（不得判 [A]），
// 但内层 String 读 INTEGER 列必须命中 [T] —— 只看外层 Vec 时完全不可见。
pub async fn nested_generic_inner_type() {
    let rows = client.query(
        "SELECT id, level FROM x_org_group",
        &[]).await?;
    for row in &rows {
        let _ = row.get::<_, Option<Vec<String>>>("level");
    }
}
"""
    post_fix = pre_fix.replace(
        'row.get::<_, i64>("minutes").to_string()',
        'row.get::<_, Option<i64>>("minutes").unwrap_or(0).to_string()',
    ).replace(
        'let record_minutes: i64 = row.get("minutes");',
        'let record_minutes: i64 = row.get::<_, Option<i64>>("minutes").unwrap_or(0);',
    ).replace(
        'rows[0].get::<_, String>("xconsumer")',
        'rows[0].get::<_, Option<String>>("xconsumer").unwrap_or_default()',
    ).replace(
        'minutes AS mins FROM',
        'minutes::text AS mins FROM',
    ).replace(
        # 内层从 String 改成 i32：与 INTEGER 列同族，不再命中 [T]。
        'Option<Vec<String>>>("level")',
        'Option<Vec<i32>>>("level")',
    ).replace(
        'let level: i64 = row.get("level");',
        'let level: i32 = row.get("level");',
    )

    # 成体系假阳性：测试代码里的非 Option 读不应命中。
    # 独立测试文件 + 内联 #[cfg(test)] mod 块，各放一处可空列非 Option 读。
    test_code_fixture = """\
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests {
    #[tokio::test]
    async fn fixture() {
        let rows = client.query(
            "SELECT id, minutes FROM x_general_assemble_worktime",
            &[]).await?;
        for row in &rows {
            let record_minutes: i64 = row.get("minutes");
            let _ = record_minutes;
        }
    }
}
"""
    # 同一段放进非测试文件应命中（证明排除规则不误伤生产代码）。
    prod_fixture = """\
pub async fn fixture() {
    let rows = client.query(
        "SELECT id, minutes FROM x_general_assemble_worktime",
        &[]).await?;
    for row in &rows {
        let record_minutes: i64 = row.get("minutes");
        let _ = record_minutes;
    }
}
"""

    tables = parse_migrations(mig_dir)
    tmp = Path(tempfile.mkdtemp(prefix="row_type_audit_selftest_"))
    try:
        pre_file = tmp / "pre_fix.rs"
        post_file = tmp / "post_fix.rs"
        # 测试代码假阳性夹具：独立测试文件名 + 内联 cfg(test) mod 两种。
        test_file = tmp / "tests_generated.rs"
        inline_file = tmp / "inline_mod.rs"
        prod_file = tmp / "production.rs"
        pre_file.write_text(pre_fix, encoding="utf-8")
        post_file.write_text(post_fix, encoding="utf-8")
        test_file.write_text(test_code_fixture, encoding="utf-8")
        inline_file.write_text(test_code_fixture, encoding="utf-8")
        prod_file.write_text(prod_fixture, encoding="utf-8")

        pre_keys = {finding_key(f) for f in scan_source(pre_file, tables)}
        post_keys = {finding_key(f) for f in scan_source(post_file, tables)}
        test_keys = {finding_key(f) for f in scan_source(test_file, tables)}
        inline_keys = {finding_key(f) for f in scan_source(inline_file, tables)}
        prod_keys = {finding_key(f) for f in scan_source(prod_file, tables)}

        checks: list[tuple[bool, str]] = []
        checks.append(
            (
                any(k.startswith("A|") and "|minutes|" in k and "|i64" in k for k in pre_keys),
                "t168: 修复前 minutes 非空 Option<i64> 读应命中 [A]",
            )
        )
        checks.append(
            (
                any(k.startswith("A|") and "|xconsumer|" in k and "|String" in k for k in pre_keys),
                "t174: 修复前 xconsumer 非空 Option<String> 读应命中 [A]",
            )
        )
        checks.append(
            (
                any(k.startswith("T|") and "|mins|" in k for k in pre_keys),
                "类型错配: INTEGER 列按 Option<String> 读应命中 [T]",
            )
        )
        checks.append(
            (
                any(
                    k.startswith("T|") and "|level|x_org_group|INTEGER|i64" in k
                    for k in pre_keys
                ),
                "整数宽度: INTEGER 列读成 i64 必须命中 [T]（i64 ← INT8 严格，INT4 会 panic）",
            )
        )
        checks.append(
            (
                not any(k.startswith("T|") and "|level|x_org_group|" in k for k in post_keys),
                "整数宽度: 改成 i32 后不应命中 [T]",
            )
        )
        checks.append(
            (
                not any("|minutes|" in k and ("|i64|" in k or "|Option<i64>|" in k) for k in post_keys),
                "t168 修复后 minutes 读不应命中",
            )
        )
        checks.append(
            (
                not any("|xconsumer|" in k for k in post_keys),
                "t174 修复后 xconsumer 读不应命中",
            )
        )
        checks.append(
            (
                not any(k.startswith("T|") and "|mins|" in k for k in post_keys),
                "带 ::text 语义修复后 mins 不应命中 [T]",
            )
        )
        checks.append(
            (
                any(k.startswith("A|") and "|status|" in k for k in pre_keys),
                "DEFAULT 列（x_process_definition.status）非 Option 读必须命中 [A]",
            )
        )
        checks.append(
            (
                any(k.startswith("A|") and "|creator|x_work|" in k for k in pre_keys),
                "行继续符多行 SQL（x_work.creator）非 Option 读必须命中 [A]，且表必须是 x_work",
            )
        )
        checks.append(
            (
                any(k.startswith("A|") and "|activity_token|x_task|" in k for k in pre_keys),
                "raw string SQL（x_task.activity_token）非 Option 读必须命中 [A]",
            )
        )
        checks.append(
            (
                any(
                    k.startswith("A|")
                    and "|enabled|x_component_assemble_control_config|BOOLEAN|bool" in k
                    for k in pre_keys
                ),
                "上下文推断读法（r.get(\"enabled\") + None 臂 true）必须命中 [A]",
            )
        )
        checks.append(
            (
                any(k.startswith("A|") and "|size|x_cms_file|BIGINT|i64" in k for k in pre_keys),
                "RETURNING 可空列（x_cms_file.size）非 Option 读必须命中 [A]",
            )
        )
        checks.append(
            (
                any(
                    k.startswith("A|")
                    and "|created_at|auth_session|TIMESTAMP|NaiveDateTime" in k
                    for k in pre_keys
                ),
                "限定类型路径（let ...: chrono::NaiveDateTime = row.get）必须命中 [A]",
            )
        )
        checks.append(
            (
                any(
                    k.startswith("A|")
                    and "|created_at|auth_person|TIMESTAMP|NaiveDateTime" in k
                    for k in pre_keys
                ),
                "限定类型路径（row.get::<_, chrono::NaiveDateTime>）必须命中 [A]",
            )
        )
        checks.append(
            (
                any(
                    k.startswith("A|") and "|xkey|PP_E_APPLICATION|TEXT|String" in k
                    for k in pre_keys
                ),
                "VIEW 可空列（PP_E_APPLICATION.xkey，仅视图有）非 Option 读必须命中 [A]",
            )
        )
        checks.append(
            (
                any(
                    k.startswith("A|") and "|target_type|x_correlation|TEXT|String" in k
                    for k in pre_keys
                ),
                "DTO from_row 跨函数关联（x_correlation.target_type）必须命中 [A]",
            )
        )
        checks.append(
            (
                any(
                    k.startswith("T|")
                    and "|level|x_org_group|INTEGER|Option<Vec<String>>" in k
                    for k in pre_keys
                ),
                "嵌套泛型内层类型：Option<Vec<String>> 读 INTEGER 列必须命中 [T]（只看外层 Vec 会漏）",
            )
        )
        checks.append(
            (
                not any(
                    k.startswith("T|")
                    and "|level|x_org_group|INTEGER|Option<Vec<i32>>" in k
                    for k in post_keys
                ),
                "嵌套泛型内层类型：内层改为 i32（与 INTEGER 同族）后不应命中 [T]",
            )
        )
        checks.append(
            (
                not any(k.startswith("A|") and "|level|x_org_group|" in k for k in pre_keys),
                "嵌套泛型外层 Option 仍安全：不得因解析内层而判成 [A]",
            )
        )
        checks.append(
            (
                not any("|minutes|" in k for k in test_keys),
                "假阳性排除: 独立测试文件 tests_generated.rs 非 Option 读不命中",
            )
        )
        checks.append(
            (
                not any("|minutes|" in k for k in inline_keys),
                "假阳性排除: 内联 #[cfg(test)] mod 非 Option 读不命中",
            )
        )
        checks.append(
            (
                any(k.startswith("A|") and "|minutes|" in k for k in prod_keys),
                "排除规则不误伤: 生产文件同类非 Option 读仍命中 [A]",
            )
        )
        # 路径归一化：key 文件段应是相对 backend 的 POSIX 路径。相对路径与
        # checkout 根无关，换机/CI 到任何根目录都不会漂移，也不含机器特定路径。
        sample_f = {
            "class": "A", "file": str(BACKEND_ROOT / "crates" / "cms_control" / "src" / "lib.rs"),
            "column": "x", "table": "t", "ddl_type": "BIGINT", "rust_type": "i64",
        }
        file_seg = finding_key(sample_f).split("|")[1]
        checks.append(
            (
                file_seg == "crates/cms_control/src/lib.rs" and "\\" not in file_seg,
                "路径归一化: finding_key 文件段是相对 backend 的 POSIX 路径，跨 checkout 根稳定且无绝对路径",
            )
        )
        # 端到端：在真实源码副本上注入一处可空列非 Option 读，--check 的比对必须红并点名。
        checks.append(injection_check(source, snapshot_path, tables))

        ok = True
        for passed, label in checks:
            print(("  PASS " if passed else "  FAIL ") + label)
            ok = ok and passed
        if not ok:
            print("\n修复前命中:\n" + _pretty([{"class": k.split("|")[0], "file": "<fixture>", "line": 0,
                                             "column": k.split("|")[2], "table": k.split("|")[3],
                                             "ddl_type": k.split("|")[4], "rust_type": k.split("|")[5],
                                             "expr": ""} for k in sorted(pre_keys)]))
        return 0 if ok else 1
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--source", type=Path, default=DEFAULT_SOURCE)
    ap.add_argument("--migrations", type=Path, default=DEFAULT_MIGRATIONS)
    ap.add_argument("--snapshot", type=Path, default=DEFAULT_SNAPSHOT)
    ap.add_argument("--write", action="store_true", help="写基线快照")
    ap.add_argument("--check", action="store_true", help="与基线比对，漂移 exit 1")
    ap.add_argument(
        "--self-test",
        action="store_true",
        help="注入历史缺陷/词法边界，并在真实源码副本上验证 --check 必红",
    )
    args = ap.parse_args()

    if args.self_test:
        return self_test(args.source, args.migrations, args.snapshot)

    tables = parse_migrations(args.migrations)
    findings = scan_source(args.source, tables)
    print(f"扫描: source={args.source}  migrations={args.migrations}  候选={len(findings)}")
    print(_pretty(findings))

    if args.write:
        # 保留仍存在的豁免理由：--write 只刷新候选集合，不丢人工定性。
        prev_exemptions: dict[str, str] = {}
        if args.snapshot.exists():
            try:
                prev_exemptions = json.loads(
                    args.snapshot.read_text(encoding="utf-8")
                ).get("exemptions", {})
            except (ValueError, OSError):
                prev_exemptions = {}
        keys = sorted({finding_key(f) for f in findings})
        payload = {
            "schema": SCHEMA_VERSION,
            "tool": TOOL_NAME,
            "source": str(args.source.relative_to(BACKEND_ROOT)) if args.source.is_relative_to(BACKEND_ROOT) else str(args.source),
            # 与 --check 的 set 比对口径一致：finding_key 不含行号，同一读取
            # 在不同行（如 r642 的 content_base64）会落进同一 key，去重后再写。
            "findings": keys,
        }
        kept = {k: prev_exemptions[k] for k in keys if k in prev_exemptions}
        if kept:
            payload["exemptions"] = kept
        args.snapshot.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        print(f"已写快照: {args.snapshot}  ({len(payload['findings'])} 条)")
        return 0

    if args.check:
        if not args.snapshot.exists():
            print(f"ERR 快照不存在: {args.snapshot}（先 --write）", file=sys.stderr)
            return 1
        baseline = json.loads(args.snapshot.read_text(encoding="utf-8"))
        cur = set(finding_key(f) for f in findings)
        old = set(baseline.get("findings", []))
        added = sorted(cur - old)
        removed = sorted(old - cur)
        if added or removed:
            print("ERR 行读取类型审计漂移:", file=sys.stderr)
            for k in added:
                print("  + 新增 " + k, file=sys.stderr)
            for k in removed:
                print("  - 消失 " + k, file=sys.stderr)
            return 1
        # 豁免是「已知误报」的人工定性：候选消失后必须清理，否则理由会与代码脱节。
        exemptions = baseline.get("exemptions", {})
        stale = sorted(set(exemptions) - cur)
        if stale:
            print("ERR 豁免项已不在候选中，请从快照删除:", file=sys.stderr)
            for k in stale:
                print("  - 过期豁免 " + k, file=sys.stderr)
            return 1
        print(
            f"OK 行读取类型审计无漂移 ({len(cur)} 条基线候选，"
            f"其中 {len(exemptions)} 条已定性误报)"
        )
        return 0

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
