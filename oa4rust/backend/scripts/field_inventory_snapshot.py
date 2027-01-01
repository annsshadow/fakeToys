#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""C3-T1 字段清单快照：handler 的 SELECT 列 vs 序列化键。

本脚本对 Rust 源码做**词法级**静态扫描（不依赖 cargo/宏展开），按顶层函数
（handler 或 helper）汇总三组字段：

  select_columns  静态 ``SELECT ... FROM`` 投影里的列（支持 ``AS alias``、
                  隐式别名、``expr::type``、``COUNT(*)`` 等；``*`` 原样记录，
                  ``SELECT 1`` / ``'字面量'`` / ``TRUE`` 这类常量不引用列，忽略；
                  ``FROM (SELECT ...)`` / ``JOIN (SELECT ...)`` 派生表内的投影同样计入；
                  投影/条件里的子查询（``IN (SELECT ...)`` / ``EXISTS (...)`` / 标量）
                  递归计入，内层列不会被记到外层表头上）
  select_tables   FROM/JOIN 引用的表名（format! 动态表名记为 ``{dynamic}``）
  serialized_keys ``Map::from_iter([...])``、``serde_json::json!({...})``、
                  ``map.insert("key", ...)`` 里的序列化键，以及函数签名（``->``
                  之后）引用的 ``#[derive(Serialize)]`` 结构体的字段键：按 serde
                  ``rename`` / ``rename_all`` / ``skip`` / ``skip_serializing_if``
                  计算，``flatten`` 与未知 ``rename_all`` 进 ``unparsed``；DTO 的
                  ``from_row`` 里 ``field: row.get("col")`` 的列同时计入
                  ``row_columns`` 并给该键背书（字段名与列名不同时不算 unbacked）；
                  ``from_row`` 内本地 helper（``text(row, "xid")`` 最终传给
                  ``row.get``）也会解析；内联 ``Map::from_iter`` / ``map.insert``
                  条目里 ``("key", row.get("col"))`` 的列同样给该键背书。
                  内联模块递归扫描，``Serialize`` enum 与重名类型登记原因，
                  被 handler 引用时才出现在 ``unparsed`` 里
  row_columns     ``row.get("col")`` / ``row.try_get("col")`` /
                  ``u2_s(row, "col")`` / ``u2_num_opt(row, "col")`` 消费的列

并派生出两个度量：

  unbacked_keys  = serialized_keys - (select_columns ∪ row_columns)   # 序列化了却没查
  unused_columns = select_columns  - (serialized_keys ∪ row_columns)  # 查了却没序列化

**fail-loud**：无法静态解析的 SQL/序列化（``format!("SELECT {} ...")`` 动态投影、
非字面量键、macro_rules/impl 内的 SQL、函数体外的 SQL 字面量……）绝不静默跳过，
一律进入 ``unparsed`` 清单；``--check`` 每次都会打印这些条目，清单一旦变化即视为漂移。
``format!`` 的位置占位 ``{}`` 例外：实参是字符串字面量或带字符串值的 ``const``
（跨文件也认）时先展开再解析；命名占位与表达式实参仍按上面的规则 fail-loud。

用法（在 oa4rust/backend 下）：
  python scripts/field_inventory_snapshot.py --check      # CI 门禁：漂移即 exit 1
  python scripts/field_inventory_snapshot.py --write      # 更新快照
  python scripts/field_inventory_snapshot.py --self-test  # 自检：注入改动后 --check 必须变红

默认扫描 `crates/processplatform_assemble_surface/src` 整个目录（`--source` 也接受
单个 .rs 文件）：handler 按函数名跨文件合并，`#[cfg(test)] mod tests;` 声明指向的
测试文件整份排除，文件之间的搬迁不算漂移（快照元数据里的 `files` 仅作参考，不参与
比对）。拆分/重构之后请重新 `--write` 并审阅 diff。

扩展到其他 crate：解析器与 crate 名无关，只需对该 crate 的源码目录另建一份快照，例如::

  python scripts/field_inventory_snapshot.py --write \\
      --source crates/other_crate/src \\
      --snapshot scripts/field_inventory.other_crate.snapshot.json

然后把 `--check`（同一 --source/--snapshot 对）加进 CI。一个快照对应一个 crate，
handler 名因此不会跨 crate 冲突。
"""
from __future__ import annotations

import argparse
import json
import re
import shutil
import sys
from dataclasses import dataclass, field
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
BACKEND_ROOT = SCRIPT_DIR.parent
DEFAULT_SOURCE = BACKEND_ROOT / "crates/processplatform_assemble_surface/src"
DEFAULT_SNAPSHOT = SCRIPT_DIR / "field_inventory.snapshot.json"
DEFAULT_CRATE = "processplatform_assemble_surface"

SCHEMA_VERSION = 1
TOOL_NAME = "scripts/field_inventory_snapshot.py"


# ─────────────────────────── Rust 词法 ───────────────────────────


@dataclass(frozen=True)
class Token:
    kind: str  # "ident" | "str" | "punct"
    value: str
    line: int
    start: int
    end: int


class ScanError(Exception):
    """源码无法按预期词法解析（fail-loud，不吞掉）。"""


class NoInjectionPoint(ScanError):
    """self-test 某注入步骤在当前 crate 没有任何可注入位置（能力门控）。

    仅在遍历全部候选文件、注入器都因「无该结构」失败后由 _check_tree 抛出。
    注入器自身的解析错误仍是普通 ScanError / 其它异常，保持 fail-loud。
    """


_IDENT_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
_RAW_STR_RE = re.compile(r'b?r(#*)(")')
_SIMPLE_ESCAPES = {
    "n": "\n",
    "r": "\r",
    "t": "\t",
    "0": "\0",
    "\\": "\\",
    '"': '"',
    "'": "'",
}


def _decode_rust_string(body: str) -> str:
    """解码普通 Rust 字符串字面量（含 ``\\`` 续行；续行会吞掉下一行前导空白）。"""
    out: list[str] = []
    i = 0
    n = len(body)
    while i < n:
        c = body[i]
        if c != "\\":
            out.append(c)
            i += 1
            continue
        if i + 1 >= n:
            raise ScanError("字符串以孤立反斜杠结尾")
        e = body[i + 1]
        if e in _SIMPLE_ESCAPES:
            out.append(_SIMPLE_ESCAPES[e])
            i += 2
        elif e == "\n":
            i += 2
            while i < n and body[i] in " \t\r\n":
                i += 1
        elif e == "x":
            out.append(chr(int(body[i + 2:i + 4], 16)))
            i += 4
        elif e == "u":
            close = body.find("}", i)
            if close < 0:
                raise ScanError("非法 \\u{...} 转义")
            out.append(chr(int(body[i + 3:close], 16)))
            i = close + 1
        else:
            out.append(e)
            i += 2
    return "".join(out)


def tokenize(source: str) -> list[Token]:
    """把 Rust 源码切成 ident/str/punct 三类 token（注释与字符字面量丢弃）。"""
    tokens: list[Token] = []
    i = 0
    n = len(source)
    line = 1
    while i < n:
        c = source[i]
        if c == "\n":
            line += 1
            i += 1
            continue
        if c in " \t\r":
            i += 1
            continue
        if source.startswith("//", i):
            nl = source.find("\n", i)
            if nl < 0:
                break
            i = nl
            continue
        if source.startswith("/*", i):
            depth = 1
            j = i + 2
            while j < n and depth:
                if source.startswith("/*", j):
                    depth += 1
                    j += 2
                elif source.startswith("*/", j):
                    depth -= 1
                    j += 2
                else:
                    if source[j] == "\n":
                        line += 1
                    j += 1
            if depth:
                raise ScanError(f"第 {line} 行：块注释未闭合")
            i = j
            continue

        start = i
        start_line = line
        raw = _RAW_STR_RE.match(source, i)
        if raw:
            hashes = raw.group(1)
            j = raw.end()
            terminator = '"' + hashes
            close = source.find(terminator, j)
            if close < 0:
                raise ScanError(f"第 {line} 行：raw string 未闭合")
            body = source[j:close]
            line += body.count("\n")
            i = close + len(terminator)
            tokens.append(Token("str", body, start_line, start, i))
            continue

        if c == '"' or (c == "b" and i + 1 < n and source[i + 1] == '"'):
            quote = i if c == '"' else i + 1
            j = quote + 1
            while j < n:
                ch = source[j]
                if ch == "\\":
                    j += 2
                    continue
                if ch == '"':
                    break
                j += 1
            if j >= n:
                raise ScanError(f"第 {line} 行：字符串未闭合")
            body = source[quote + 1:j]
            line += source[quote:j].count("\n")
            i = j + 1
            tokens.append(Token("str", _decode_rust_string(body), start_line, start, i))
            continue

        if c == "b" and i + 1 < n and source[i + 1] == "'":
            # byte char：b'x' / b'\n'
            j = i + 2
            if j < n and source[j] == "\\":
                j += 2
            else:
                j += 1
            if j < n and source[j] == "'":
                i = j + 1
                continue

        if c == "'":
            # char 字面量 vs 生命周期：只有形如 'x' / '\n' 才当 char
            if i + 2 < n and source[i + 1] != "\\" and source[i + 2] == "'":
                i += 3
                continue
            if i + 3 < n and source[i + 1] == "\\" and source[i + 3] == "'":
                i += 4
                continue
            tokens.append(Token("punct", "'", line, i, i + 1))
            i += 1
            continue

        m = _IDENT_RE.match(source, i)
        if m:
            if m.group(0) == "r" and m.end() < n and source[m.end()] == "#":
                m2 = _IDENT_RE.match(source, m.end() + 1)
                if m2:
                    tokens.append(Token("ident", m2.group(0), line, i, m2.end()))
                    i = m2.end()
                    continue
            tokens.append(Token("ident", m.group(0), line, i, m.end()))
            i = m.end()
            continue

        tokens.append(Token("punct", c, line, i, i + 1))
        i += 1
    return tokens


def _match_group(tokens: list[Token], open_index: int) -> int:
    pairs = {"{": "}", "(": ")", "[": "]"}
    if open_index >= len(tokens):
        raise ScanError("源码在分组起始处意外结束（括号不配对）")
    opener = tokens[open_index]
    if opener.kind != "punct" or opener.value not in pairs:
        raise ScanError(f"第 {opener.line} 行：期望分组起始符，得到 {opener.value!r}")
    closer = pairs[opener.value]
    depth = 0
    for j in range(open_index, len(tokens)):
        t = tokens[j]
        if t.kind != "punct":
            continue
        if t.value == opener.value:
            depth += 1
        elif t.value == closer:
            depth -= 1
            if depth == 0:
                return j
    raise ScanError(f"第 {opener.line} 行：{opener.value} 未闭合")


def _split_group_items(tokens: list[Token], start: int, end: int) -> list[list[Token]]:
    """把 tokens[start:end] 按顶层逗号切开（括号/方括号/花括号内不切）。"""
    items: list[list[Token]] = []
    current: list[Token] = []
    depth = 0
    for t in tokens[start:end]:
        if t.kind == "punct" and t.value in "([{":
            depth += 1
        elif t.kind == "punct" and t.value in ")]}":
            depth -= 1
        if depth == 0 and t.kind == "punct" and t.value == ",":
            items.append(current)
            current = []
            continue
        current.append(t)
    if current:
        items.append(current)
    return items


# ─────────────────────────── 顶层作用域 ───────────────────────────


@dataclass
class Scope:
    name: str
    body: list[Token] = field(default_factory=list)
    signature: list[Token] = field(default_factory=list)
    line: int = 0


@dataclass
class ScopeScan:
    functions: list[Scope] = field(default_factory=list)
    unparsed: list[dict[str, str]] = field(default_factory=list)
    external_test_modules: set[str] = field(default_factory=set)


def _join_tokens(tokens: list[Token]) -> str:
    return " ".join(t.value for t in tokens)


def _has_sql_or_serialization(tokens: list[Token]) -> bool:
    for t in tokens:
        if t.kind == "str" and _looks_like_sql(t.value):
            return True
    for idx, t in enumerate(tokens):
        if t.kind == "ident" and t.value == "Map" and idx + 4 < len(tokens):
            if [x.value for x in tokens[idx + 1:idx + 4]] == [":", ":", "from_iter"]:
                if tokens[idx + 4].value == "(":
                    return True
        if t.kind == "ident" and t.value == "json" and idx + 1 < len(tokens):
            if tokens[idx + 1].value == "!":
                return True
    return False


def scan_scopes(tokens: list[Token]) -> ScopeScan:
    """按顶层 item 切出函数体；测试模块跳过；其余含 SQL/序列化的 item 记为 unparsed。"""
    result = ScopeScan()
    residue: list[Token] = []
    attrs: list[str] = []
    i = 0
    depth = 0
    while i < len(tokens):
        t = tokens[i]
        if t.kind == "punct" and t.value == "#" and i + 1 < len(tokens) and tokens[i + 1].value == "[":
            close = _match_group(tokens, i + 1)
            attrs.append(_join_tokens(tokens[i + 2:close]))
            residue.extend(tokens[i:close + 1])
            i = close + 1
            continue
        if depth == 0 and t.kind == "ident" and t.value == "fn":
            if i + 1 >= len(tokens) or tokens[i + 1].kind != "ident":
                raise ScanError(f"第 {t.line} 行：fn 缺少函数名")
            name = tokens[i + 1].value
            j = i + 2
            while j < len(tokens) and not (tokens[j].kind == "punct" and tokens[j].value == "{"):
                j += 1
            close = _match_group(tokens, j)
            result.functions.append(Scope(name=name, body=tokens[j + 1:close],
                                          signature=tokens[i:j], line=t.line))
            i = close + 1
            attrs = []
            continue
        if depth == 0 and t.kind == "ident" and t.value == "mod":
            name = tokens[i + 1].value if i + 1 < len(tokens) else "<anonymous>"
            j = i + 2
            if j < len(tokens) and tokens[j].value == ";":
                if any("cfg" in a and "test" in a for a in attrs):
                    result.external_test_modules.add(name)
                residue.extend(tokens[i:j + 1])
                i = j + 1
                attrs = []
                continue
            if j < len(tokens) and tokens[j].value == "{":
                close = _match_group(tokens, j)
                is_test = any("cfg" in a and "test" in a for a in attrs)
                body = tokens[j + 1:close]
                if not is_test and _has_sql_or_serialization(body):
                    result.unparsed.append({
                        "scope": f"module:{name}",
                        "reason": "inline module 内的 SQL/序列化未纳入清单",
                    })
                i = close + 1
                attrs = []
                continue
        if depth == 0 and t.kind == "ident" and t.value == "macro_rules":
            j = i
            while j < len(tokens) and tokens[j].value != "{":
                j += 1
            if j >= len(tokens):
                raise ScanError(f"第 {t.line} 行：macro_rules 缺少 body")
            name = tokens[i + 2].value if i + 2 < len(tokens) else "<anonymous>"
            close = _match_group(tokens, j)
            body = tokens[j + 1:close]
            if _has_sql_or_serialization(body):
                result.unparsed.append({
                    "scope": f"macro:{name}",
                    "reason": "macro_rules body 内的 SQL/序列化未纳入清单",
                })
            i = close + 1
            attrs = []
            continue
        if depth == 0 and t.kind == "ident" and t.value in ("impl", "trait"):
            j = i
            while j < len(tokens) and tokens[j].value != "{":
                j += 1
            if j >= len(tokens):
                raise ScanError(f"第 {t.line} 行：{t.value} 缺少 body")
            name = "<anonymous>"
            for k in range(i + 1, j):
                if tokens[k].kind == "ident" and tokens[k].value not in ("for", "where", "dyn"):
                    name = tokens[k].value
                    break
            close = _match_group(tokens, j)
            body = tokens[j + 1:close]
            if _has_sql_or_serialization(body):
                result.unparsed.append({
                    "scope": f"impl:{name}",
                    "reason": f"{t.value} body 内的 SQL/序列化未纳入清单",
                })
            i = close + 1
            attrs = []
            continue

        if t.kind == "punct" and t.value == "{":
            depth += 1
        elif t.kind == "punct" and t.value == "}":
            depth -= 1
            if depth < 0:
                raise ScanError(f"第 {t.line} 行：多余的 }}")
        residue.append(t)
        i += 1

    if _has_sql_or_serialization(residue):
        result.unparsed.append({
            "scope": "top-level",
            "reason": "函数体外的 SQL/序列化未纳入清单",
        })
    return result


# ─────────────────────────── SQL 投影解析 ───────────────────────────


class SqlParseError(Exception):
    pass


_SQL_WORD_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")


def _looks_like_sql(text: str) -> bool:
    m = _SQL_WORD_RE.match(text.lstrip())
    if not m:
        return False
    return m.group(0).upper() in {"SELECT", "WITH", "INSERT", "UPDATE", "DELETE", "MERGE", "TRUNCATE"}


def _find_sql_keyword(sql: str, word: str, start: int = 0) -> tuple[int, int] | None:
    """在括号深度 0 处找 SQL 关键字（跳过单引号字符串），返回 (start, end)。"""
    depth = 0
    i = start
    n = len(sql)
    in_squote = False
    while i < n:
        c = sql[i]
        if in_squote:
            if c == "'":
                if i + 1 < n and sql[i + 1] == "'":
                    i += 2
                    continue
                in_squote = False
            i += 1
            continue
        if c == "'":
            in_squote = True
            i += 1
            continue
        if c == "(":
            depth += 1
            i += 1
            continue
        if c == ")":
            depth = max(0, depth - 1)
            i += 1
            continue
        if depth == 0 and (c.isalpha() or c == "_"):
            m = _SQL_WORD_RE.match(sql, i)
            if m and m.group(0).upper() == word.upper():
                return i, m.end()
            i = m.end() if m else i + 1
            continue
        i += 1
    return None


def _split_projection(text: str) -> list[str]:
    items: list[str] = []
    depth = 0
    in_squote = False
    start = 0
    i = 0
    n = len(text)
    while i < n:
        c = text[i]
        if in_squote:
            if c == "'":
                if i + 1 < n and text[i + 1] == "'":
                    i += 2
                    continue
                in_squote = False
            i += 1
            continue
        if c == "'":
            in_squote = True
        elif c == "(":
            depth += 1
        elif c == ")":
            depth = max(0, depth - 1)
        elif c == "," and depth == 0:
            items.append(text[start:i])
            start = i + 1
        i += 1
    items.append(text[start:])
    return items


def _normalize_ident(ident: str) -> str:
    ident = ident.strip()
    if ident.startswith('"') and ident.endswith('"') and len(ident) >= 2:
        return ident[1:-1]
    return ident


def _strip_distinct(projection: str) -> str:
    m = re.match(r"(?is)^\s*(DISTINCT|ALL)\b", projection)
    if not m:
        return projection
    rest = projection[m.end():]
    if m.group(1).upper() == "DISTINCT":
        on = re.match(r"(?is)^\s*ON\s*\(", rest)
        if on:
            depth = 0
            i = on.end() - 1
            while i < len(rest):
                if rest[i] == "(":
                    depth += 1
                elif rest[i] == ")":
                    depth -= 1
                    if depth == 0:
                        return rest[i + 1:]
                i += 1
            raise SqlParseError("DISTINCT ON (...) 括号未闭合")
    return rest


def _projection_column(item: str) -> str:
    item = item.strip()
    if not item:
        raise SqlParseError("空的投影项")
    if re.search(r"\{[^}]*\}|\$\{", item):
        raise SqlParseError("dynamic SELECT projection (format!/placeholder)")

    m = re.search(r'(?is)\s+AS\s+("([^"]+)"|([A-Za-z_][A-Za-z0-9_]*))\s*$', item)
    if m:
        return _normalize_ident(m.group(2) or m.group(3))

    # format! 投影里无法静态确定的占位已被替换成参数占位 $1。带显式 AS 别名的
    # 投影项上面已经按别名返回（输出列名是别名，与表达式无关）；没有别名的
    # 占位仍无法推导列名，保持 fail-loud。
    if "$1" in item:
        raise SqlParseError("dynamic SELECT projection (format!/placeholder)")

    m = re.fullmatch(
        r'(?:(?:"[^"]+"|[A-Za-z_][A-Za-z0-9_]*)\s*\.\s*)*("([^"]+)"|[A-Za-z_][A-Za-z0-9_]*)',
        item,
    )
    if m:
        return _normalize_ident(m.group(2) if m.group(2) is not None else m.group(1))

    m = re.search(r'\s+("([^"]+)"|([A-Za-z_][A-Za-z0-9_]*))\s*$', item)
    if m and not item[:m.start()].rstrip().endswith((".", "::")):
        return _normalize_ident(m.group(2) or m.group(3))

    base = re.sub(r"(?is)(?:::\s*[A-Za-z_][A-Za-z0-9_]*(\s*\[\s*\])?)+$", "", item).strip()
    if base != item:
        return _projection_column(base)

    m = re.match(r"([A-Za-z_][A-Za-z0-9_]*)\s*\(", item)
    if m:
        return m.group(1).lower()

    raise SqlParseError(f"无法从投影项推导列名：{item[:60]!r}")


_SQL_LITERAL_CAST_RE = re.compile(
    r"(?is)(?:::\s*[A-Za-z_][A-Za-z0-9_]*(\s*\[\s*\])?)+$"
)


def _is_literal_projection(item: str) -> bool:
    """投影项是否为不引用任何列的 SQL 常量（``SELECT 1`` / ``'x'`` / ``TRUE``）。

    这类投影在存在性检查里很常见（``SELECT 1 FROM t WHERE ...``）。它们不是
    字段，不该进 ``select_columns``，更不该被当成「无法解析」进 ``unparsed``：
    后一类误报会把同一条 SELECT 里的真实列一起丢掉，让派生指标失真。
    含 ``{}`` 的项一律返回 False，仍由 ``_projection_column`` 按动态投影 fail-loud。
    """
    s = item.strip()
    if "{" in s or "}" in s:
        return False
    s = _SQL_LITERAL_CAST_RE.sub("", s).strip()
    if re.fullmatch(r"[+-]?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?", s):
        return True
    if re.fullmatch(r"'(?:[^']|'')*'", s):
        return True
    return s.upper() in ("TRUE", "FALSE", "NULL")


@dataclass
class ParsedSelect:
    columns: list[str]
    tables: list[str]


def _parse_tables(sql: str, from_start: int) -> list[str]:
    depth = 0
    i = from_start
    n = len(sql)
    tables: list[str] = []
    in_squote = False
    while i < n:
        c = sql[i]
        if in_squote:
            if c == "'":
                if i + 1 < n and sql[i + 1] == "'":
                    i += 2
                    continue
                in_squote = False
            i += 1
            continue
        if c == "'":
            in_squote = True
            i += 1
            continue
        if c == "(":
            depth += 1
            i += 1
            continue
        if c == ")":
            depth = max(0, depth - 1)
            i += 1
            continue
        if depth == 0 and (c.isalpha() or c == "_"):
            m = _SQL_WORD_RE.match(sql, i)
            if not m:
                i += 1
                continue
            word = m.group(0).upper()
            if word in ("FROM", "JOIN"):
                j = m.end()
                while j < n and sql[j].isspace():
                    j += 1
                if j >= n:
                    i = m.end()
                    continue
                if sql[j] in "({":
                    # 子查询 / 动态占位符
                    if sql[j] == "{":
                        tables.append("{dynamic}")
                    i = j + 1
                    continue
                tm = re.match(r'(?:"([^"]+)"|([A-Za-z_][A-Za-z0-9_]*))', sql[j:])
                if tm:
                    tables.append(tm.group(1) or tm.group(2))
                    j += tm.end()
                    # schema.table
                    while j < n and sql[j] == ".":
                        tm2 = re.match(r'(?:"([^"]+)"|([A-Za-z_][A-Za-z0-9_]*))', sql[j + 1:])
                        if not tm2:
                            break
                        tables[-1] = tm2.group(1) or tm2.group(2)
                        j += 1 + tm2.end()
                    i = j
                    continue
            i = m.end()
            continue
        i += 1
    return tables


def _derived_select_bodies(sql: str) -> list[str]:
    """取 ``FROM (...)`` / ``JOIN (...)`` 里以 SELECT/WITH 开头的派生表定义。

    只取括号深度 0 的外层 FROM/JOIN；括号内的嵌套派生表由递归 ``parse_select``
    继续拆，不会在这里重复抓取。单引号字符串里的括号不参与配对。
    旧实现只解析最外层 SELECT 的投影，改掉派生表内的别名 ``--check`` 仍绿。
    """
    bodies: list[str] = []
    depth = 0
    i = 0
    n = len(sql)
    while i < n:
        c = sql[i]
        if c == "'":
            i += 2 if i + 1 < n and sql[i + 1] == "'" else 1
            continue
        if c == "(":
            depth += 1
            i += 1
            continue
        if c == ")":
            depth = max(0, depth - 1)
            i += 1
            continue
        if depth == 0 and (c.isalpha() or c == "_"):
            m = _SQL_WORD_RE.match(sql, i)
            if not m:
                i += 1
                continue
            if m.group(0).upper() in ("FROM", "JOIN"):
                j = m.end()
                while j < n and sql[j].isspace():
                    j += 1
                if j < n and sql[j] == "(":
                    k = j
                    d = 0
                    quoted = False
                    while k < n:
                        ch = sql[k]
                        if quoted:
                            if ch == "'":
                                if k + 1 < n and sql[k + 1] == "'":
                                    k += 2
                                    continue
                                quoted = False
                        elif ch == "'":
                            quoted = True
                        elif ch == "(":
                            d += 1
                        elif ch == ")":
                            d -= 1
                            if d == 0:
                                break
                        k += 1
                    body = sql[j + 1:k].strip()
                    head = _SQL_WORD_RE.match(body)
                    if head and head.group(0).upper() in ("SELECT", "WITH"):
                        bodies.append(body)
                    i = k + 1 if k < n else n
                    continue
            i = m.end()
            continue
        i += 1
    return bodies


def matching_paren(text: str, open_index: int) -> int | None:
    """返回与 ``open_index`` 处 '(' 配对的 ')' 下标（跳过单引号字符串）。"""
    depth = 0
    i = open_index
    n = len(text)
    while i < n:
        ch = text[i]
        if ch == "'":
            i += 1
            while i < n:
                if text[i] == "'":
                    if i + 1 < n and text[i + 1] == "'":
                        i += 2
                        continue
                    break
                i += 1
        elif ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
            if depth == 0:
                return i
        i += 1
    return None


# 括号前的这些词说明它是 CTE 体或 FROM/JOIN 派生表，不是普通子查询：
# 前者由既有 CTE 口径（不并入外层）处理，后者由 _derived_select_bodies 处理。
_CTE_OR_DERIVED_PREFIX_RE = re.compile(r"(?is)(?:\bas|\bfrom|\bjoin|\blateral)\s*$")


def split_subqueries(sql: str) -> tuple[str, list[str]]:
    """拆出投影/条件里的括号子查询（``IN (SELECT ...)`` / ``EXISTS (...)`` / 标量）。

    返回 ``(外层 SQL, [内层 SQL])``：内层递归 ``parse_select``（它有自己的表与
    别名），外层把子查询替换成参数占位 ``$1``，避免内层投影被静默丢弃或记到
    外层表头上。CTE 体与 FROM/JOIN 派生表原样保留（各自有既有口径）。
    """
    out: list[str] = []
    subqueries: list[str] = []
    i = 0
    n = len(sql)
    while i < n:
        ch = sql[i]
        if ch == "'":
            j = i + 1
            while j < n:
                if sql[j] == "'":
                    if j + 1 < n and sql[j + 1] == "'":
                        j += 2
                        continue
                    break
                j += 1
            out.append(sql[i:j + 1])
            i = j + 1
            continue
        if ch == "(":
            close = matching_paren(sql, i)
            if close is not None and not _CTE_OR_DERIVED_PREFIX_RE.search(
                    sql[max(0, i - 24):i]):
                inner = sql[i + 1:close]
                if re.match(r"\s*(select|with)\b", inner, re.I):
                    subqueries.append(inner)
                    out.append("$1")
                    i = close + 1
                    continue
        out.append(ch)
        i += 1
    return "".join(out), subqueries


_BIND_PARAM_RE = re.compile(r"\$\d+(?:::[A-Za-z_][A-Za-z0-9_]*(?:\[\])?)*")


def _neutralize_bind_params(sql: str) -> str:
    """把 SELECT 投影里纯绑定参数的项（``$1`` / ``$1::varchar``）换成字面量 1。

    只给 ``INSERT ... SELECT`` 分支用：插入源里的 ``$N`` 是绑定值、不是列名，
    但普通 SELECT 分支的口径不能跟着变（``SELECT {} FROM ...`` 这种格式占位
    在投影里仍必须 fail-loud，不能被当成无害参数）。
    """
    select = _find_sql_keyword(sql, "SELECT")
    if select is None:
        return sql
    from_kw = _find_sql_keyword(sql, "FROM", select[1])
    end = from_kw[0] if from_kw else len(sql)
    items = _split_projection(sql[select[1]:end])
    changed = False
    for index, item in enumerate(items):
        if _BIND_PARAM_RE.fullmatch(item.strip()):
            items[index] = " 1 "
            changed = True
    if not changed:
        return sql
    return sql[:select[1]] + ",".join(items) + sql[end:]


def _parse_select_branch(sql: str) -> ParsedSelect:
    """解析一条 SELECT 分支（不含 UNION 拆分）。"""
    sql, subqueries = split_subqueries(sql)
    select = _find_sql_keyword(sql, "SELECT")
    if select is None:
        raise SqlParseError("找不到顶层 SELECT")
    from_kw = _find_sql_keyword(sql, "FROM", select[1])
    projection_end = from_kw[0] if from_kw else len(sql)
    projection = _strip_distinct(sql[select[1]:projection_end]).strip()
    if not projection:
        raise SqlParseError("SELECT 投影为空")
    columns: list[str] = []
    for item in _split_projection(projection):
        item = item.strip()
        if not item:
            raise SqlParseError("空的投影项")
        if item == "*":
            columns.append("*")
        elif item.endswith(".*"):
            columns.append("*")
        elif _is_literal_projection(item):
            continue  # 常量不引用列，只记表与 select_count
        else:
            columns.append(_projection_column(item))
    tables = _parse_tables(sql, from_kw[0]) if from_kw else []
    for body in _derived_select_bodies(sql):
        # 派生体解析失败就跟外层 SELECT 解析失败一样往上抛，由调用方 fail-loud，
        # 不在这里静默吞掉内层列。
        inner = parse_select(body)
        columns.extend(inner.columns)
        tables.extend(inner.tables)
    for body in subqueries:
        # 子查询同样是真表真列：投影列与表并入本 handler，绝不静默跳过。
        inner = parse_select(body)
        columns.extend(inner.columns)
        tables.extend(inner.tables)
    # 外层 FROM (...) 的括号跳转会让 _parse_tables 也抓到内层表，递归再抓一次，
    # 这里去重，免得单条 SQL 的 tables 出现重复项。
    return ParsedSelect(columns=list(dict.fromkeys(columns)),
                        tables=list(dict.fromkeys(tables)))


def parse_select(sql: str) -> ParsedSelect:
    """解析 SELECT；顶层集合运算的每个分支都计入列与表。

    旧实现只看第一个顶层 SELECT 到第一个 FROM 之间的投影，UNION 后续分支的
    投影与表全部丢失；EXCEPT / INTERSECT 同理（t182 实测改名第二分支仍绿）。
    CTE / 子查询里的集合运算位于括号内，_find_sql_keyword 按深度跳过，不会误拆。
    分支含 SELECT 却解析失败时 fail-loud：静默跳过会让该分支的列整块消失，
    门禁仍绿（只有 VALUES 这类无投影列的分支允许跳过）。
    """
    set_ops: list[tuple[int, int]] = []
    for word in ("UNION", "EXCEPT", "INTERSECT"):
        pos = 0
        while True:
            found = _find_sql_keyword(sql, word, pos)
            if found is None:
                break
            set_ops.append(found)
            pos = found[1]
    if not set_ops:
        return _parse_select_branch(sql)
    set_ops.sort(key=lambda span: span[0])
    bounds = [(0, set_ops[0][0])]
    bounds += [
        (end, set_ops[i + 1][0] if i + 1 < len(set_ops) else len(sql))
        for i, (_, end) in enumerate(set_ops)
    ]
    columns: list[str] = []
    tables: list[str] = []
    for start, end in bounds:
        branch = sql[start:end].strip()
        if not branch:
            continue
        try:
            parsed = _parse_select_branch(branch)
        except SqlParseError as exc:
            # VALUES 分支没有投影列，可以跳过；其余分支（含 SELECT、被括号
            # 包住的分支）解析失败必须往上抛，不能静默丢列。
            if not _VALUES_BRANCH_RE.match(branch):
                raise SqlParseError(
                    f"集合运算分支无法解析：{branch[:80]!r}：{exc}") from exc
            continue
        columns.extend(parsed.columns)
        tables.extend(parsed.tables)
    return ParsedSelect(columns=sorted(set(columns)), tables=sorted(set(tables)))


_VALUES_BRANCH_RE = re.compile(r"(?is)^\(*\s*VALUES\b")


_RETURNING_RE = re.compile(r"\bRETURNING\b", re.I)


def _returning_projection(sql: str) -> str | None:
    """``RETURNING`` 之后的投影文本（取最后一处：CTE 里可能有内层 RETURNING）。"""
    last = None
    for last in _RETURNING_RE.finditer(sql):
        pass
    if last is None:
        return None
    tail = sql[last.end():].strip().rstrip(";").strip()
    return tail or None


# ─────────────────────────── 序列化键 / Row 列 ───────────────────────────


def _literal_key(tokens: list[Token]) -> str | None:
    """识别 ``"k"`` / ``"k".to_string()`` / ``"k".into()`` / ``String::from("k")``。"""
    values = [t for t in tokens if t.kind != "punct" or t.value not in (" ",)]
    if not values:
        return None
    # String::from("k") 的首 token 是 ident String、不是 str：必须排在下面
    # 「首 token 必须是 str」的提前守卫之前，否则该分支永远不可达（死代码）。
    # t155：原实现把这段放在守卫之后，docstring 声明支持但实际恒返回 None，
    # 一旦真实 handler 用这种键，就会被误判成「非字面量」进 unparsed。
    if len(values) >= 6 and values[0].value == "String" and values[1].value == ":" \
            and values[2].value == ":" and values[3].value == "from" \
            and values[4].value == "(" and values[5].kind == "str":
        return values[5].value
    if values[0].kind != "str":
        return None
    if len(values) == 1:
        return values[0].value
    if len(values) == 4 and values[1].value == "." and values[2].kind == "ident" \
            and values[2].value in ("to_string", "to_owned", "into") \
            and values[3].value == "(":
        return values[0].value
    if len(values) == 5 and values[1].value == "." and values[2].kind == "ident" \
            and values[2].value in ("to_string", "to_owned", "into") \
            and values[3].value == "(" and values[4].value == ")":
        return values[0].value
    return None


def _skip_angles(tokens: list[Token], i: int) -> int:
    """i 指向 '<' 时跳过配对到 '>' 之后；否则原样返回。"""
    if i >= len(tokens) or tokens[i].value != "<":
        return i
    depth = 0
    while i < len(tokens):
        v = tokens[i].value
        if v == "<":
            depth += 1
        elif v == ">":
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return i


# ─────────────────────────── serde DTO 结构体 ───────────────────────────


@dataclass
class SerializedStruct:
    """``#[derive(Serialize)]`` 结构体的静态字段键集合。"""

    name: str
    keys: set[str] = field(default_factory=set)
    reasons: list[str] = field(default_factory=list)
    field_keys: dict[str, str] = field(default_factory=dict)
    field_rows: dict[str, set[str]] = field(default_factory=dict)


# serde_derive internals/case.rs 的全部规则；不能只认常见几个，否则会静默算错。
_RENAME_ALL_CASES = (
    "lowercase", "UPPERCASE", "PascalCase", "camelCase", "snake_case",
    "SCREAMING_SNAKE_CASE", "kebab-case", "SCREAMING-KEBAB-CASE",
)


def _serde_attr_args(attrs: list[str]) -> list[str]:
    """把 ``serde(...)`` 属性里的参数按顶层逗号拆开。"""
    out: list[str] = []
    for attr in attrs:
        m = re.match(r"serde\s*\((.*)\)\s*$", attr, re.S)
        if not m:
            continue
        parts: list[str] = []
        cur: list[str] = []
        depth = 0
        in_str = False
        for ch in m.group(1):
            if in_str:
                cur.append(ch)
                if ch == '"':
                    in_str = False
                continue
            if ch == '"':
                in_str = True
            elif ch == "(":
                depth += 1
            elif ch == ")":
                depth -= 1
            if ch == "," and depth == 0:
                parts.append("".join(cur).strip())
                cur = []
                continue
            cur.append(ch)
        if cur:
            parts.append("".join(cur).strip())
        out.extend(p for p in parts if p)
    return out


def _serde_pascal(name: str) -> str:
    """serde 的 PascalCase：只大写每个 ``_`` 段的首字符，其余字符原样保留。"""
    out: list[str] = []
    capitalize = True
    for ch in name:
        if ch == "_":
            capitalize = True
        elif capitalize:
            out.append(ch.upper())
            capitalize = False
        else:
            out.append(ch)
    return "".join(out)


def _serde_rename_all(name: str, case: str) -> str | None:
    """按 serde ``rename_all`` 规则转换字段名；未知规则返回 None（fail-loud）。

    规则逐条照抄 serde_derive ``internals/case.rs::apply_to_field``：
    lowercase/snake_case 原样返回（不是“转小写”）、UPPERCASE 只大写不删下划线、
    kebab-case 只把 ``_`` 换成 ``-``、Pascal/Camel 保留字段名里其它字符的大小写。
    """
    if case in ("lowercase", "snake_case"):
        return name
    if case in ("UPPERCASE", "SCREAMING_SNAKE_CASE"):
        return name.upper()
    if case == "PascalCase":
        return _serde_pascal(name)
    if case == "camelCase":
        pascal = _serde_pascal(name)
        return pascal[:1].lower() + pascal[1:]
    if case == "kebab-case":
        return name.replace("_", "-")
    if case == "SCREAMING-KEBAB-CASE":
        return name.upper().replace("_", "-")
    return None


def _serde_case_value(arg: str, name: str) -> str | None:
    """取 ``name = value`` 或 ``name(serialize = value, deserialize = ...)`` 的值。

    ``rename(serialize = "x")`` / ``rename_all(serialize = "x")`` 是合法写法，
    只认前者会静默退回字段名。deserialize 分支与序列化无关，忽略。
    """
    value = _serde_value(arg, name)
    if value is not None:
        return value
    m = re.match(rf"{name}\s*\(\s*(.*)\)$", arg, re.S)
    if not m:
        return None
    for part in m.group(1).split(","):
        value = _serde_value(part.strip(), "serialize")
        if value is not None:
            return value
    return None


def _serde_value(arg: str, name: str) -> str | None:
    """取 ``name = value`` 里的 value。

    ``_join_tokens`` 丢掉字符串字面量的引号，所以这里按“到行尾”捕获再剥引号；
    ``rename`` 不会误匹配 ``rename_all``（后者 "rename" 后面是 "_all" 而不是 "="）。
    """
    m = re.match(rf"{name}\s*=\s*(.+)$", arg)
    if not m:
        return None
    return m.group(1).strip().strip('"')


def _split_top_level(tokens: list[Token]) -> list[list[Token]]:
    """按顶层逗号切分（跟踪 () [] {} <> 深度，``->`` / ``=>`` 的 ``>`` 不算闭合）。"""
    items: list[list[Token]] = []
    cur: list[Token] = []
    depth = 0
    prev = ""
    for t in tokens:
        v = t.value
        if t.kind == "punct":
            if v in "([{<":
                depth += 1
            elif v in ")]}":
                depth = max(0, depth - 1)
            elif v == ">" and prev not in ("-", "="):
                depth = max(0, depth - 1)
        if depth == 0 and t.kind == "punct" and v == ",":
            items.append(cur)
            cur = []
            prev = v
            continue
        cur.append(t)
        prev = v
    if cur:
        items.append(cur)
    return items


def _parse_serialized_struct(name: str, attrs: list[str],
                             body: list[Token]) -> SerializedStruct:
    st = SerializedStruct(name=name)
    rename_all = None
    for arg in _serde_attr_args(attrs):
        value = _serde_case_value(arg, "rename_all")
        if value is not None:
            rename_all = value
    if rename_all is not None and rename_all not in _RENAME_ALL_CASES:
        st.reasons.append(f"未知 serde rename_all {rename_all!r}：{name}")
    for item in _split_top_level(body):
        field_attrs: list[str] = []
        i = 0
        while i + 1 < len(item) and item[i].value == "#" and item[i + 1].value == "[":
            close = _match_group(item, i + 1)
            field_attrs.append(_join_tokens(item[i + 2:close]))
            i = close + 1
        if i < len(item) and item[i].value == "pub":
            i += 1
            if i < len(item) and item[i].value == "(":
                i = _match_group(item, i) + 1
        if i >= len(item) or item[i].kind != "ident":
            continue
        field_name = item[i].value
        if any(a.split("(")[0].strip() in ("cfg", "cfg_attr") for a in field_attrs):
            st.reasons.append(
                f"字段上的 #[cfg]/#[cfg_attr] 无法静态判定是否编译：{name}.{field_name}")
        skip = False
        rename = None
        for arg in _serde_attr_args(field_attrs):
            if arg in ("skip", "skip_serializing"):
                skip = True
            elif arg == "flatten":
                st.reasons.append(f"serde flatten 的字段无法静态展开：{name}.{field_name}")
            elif arg.startswith(("serialize_with", "with")):
                st.reasons.append(
                    f"serde {arg.split()[0]} 的字段键无法静态确定：{name}.{field_name}")
            else:
                value = _serde_case_value(arg, "rename")
                if value is not None:
                    rename = value
        if skip:
            continue
        key = rename if rename is not None else (
            _serde_rename_all(field_name, rename_all) if rename_all else field_name)
        if key is None:
            continue  # 未知 rename_all 已记入 reasons
        st.keys.add(key)
        st.field_keys[field_name] = key
    return st


def _has_serialize_derive(attrs: list[str]) -> bool:
    return any(a.startswith("derive") and re.search(r"\bSerialize\b", a) for a in attrs)


def scan_serialized_structs(tokens: list[Token]
                            ) -> tuple[dict[str, SerializedStruct], list[str]]:
    """收集 ``#[derive(Serialize)]`` 类型及其字段键（test 模块不计）。

    返回 (类型表, 全局问题)。内联模块递归进入（``dto::Nested`` 这类返回类型也能
    归属）；``Serialize`` enum 不是字段映射，登记为空键 + 原因，只有真的被 handler
    返回时才会出现在 unparsed 里。
    """
    structs: dict[str, SerializedStruct] = {}
    problems: list[str] = []
    _scan_structs(tokens, structs, problems)
    return structs, problems


def _scan_structs(tokens: list[Token], structs: dict[str, SerializedStruct],
                  problems: list[str]) -> None:
    pending: list[str] = []
    depth = 0
    i = 0
    while i < len(tokens):
        t = tokens[i]
        if t.kind == "punct" and t.value == "#" and i + 1 < len(tokens) \
                and tokens[i + 1].value == "[":
            close = _match_group(tokens, i + 1)
            pending.append(_join_tokens(tokens[i + 2:close]))
            i = close + 1
            continue
        if t.kind == "punct" and t.value == "{":
            depth += 1
            pending = []
            i += 1
            continue
        if t.kind == "punct" and t.value == "}":
            depth -= 1
            pending = []
            i += 1
            continue
        if t.kind == "punct" and t.value == ";":
            pending = []
            i += 1
            continue
        if depth == 0 and t.kind == "ident" and t.value == "mod" \
                and i + 1 < len(tokens) and tokens[i + 1].kind == "ident":
            j = i + 2
            while j < len(tokens) and not (
                    tokens[j].kind == "punct" and tokens[j].value in ("{", ";")):
                j += 1
            if j >= len(tokens) or tokens[j].value == ";":
                pending = []
                i = j + 1
                continue
            close = _match_group(tokens, j)
            attrs, pending = pending, []
            if not any("test" in a and a.split("(")[0].strip() in ("cfg", "cfg_attr")
                       for a in attrs):
                _scan_structs(tokens[j + 1:close], structs, problems)
            i = close + 1
            continue
        if depth == 0 and t.kind == "ident" and t.value == "macro_rules":
            j = i + 1
            if j < len(tokens) and tokens[j].value == "!":
                j += 1
            macro_name = tokens[j].value if j < len(tokens) and tokens[j].kind == "ident" else "?"
            while j < len(tokens) and tokens[j].value != "{":
                j += 1
            if j >= len(tokens):
                pending = []
                i = j
                continue
            close = _match_group(tokens, j)
            macro_body = tokens[j + 1:close]
            if any(x.value == "Serialize" for x in macro_body) \
                    and any(x.value == "struct" for x in macro_body):
                problems.append(
                    f"macro_rules 内的 Serialize 结构体未纳入清单：{macro_name}")
            pending = []
            i = close + 1
            continue
        if depth == 0 and t.kind == "ident" and t.value == "enum":
            if i + 1 >= len(tokens) or tokens[i + 1].kind != "ident":
                raise ScanError(f"第 {t.line} 行：enum 缺少名字")
            name = tokens[i + 1].value
            j = i + 2
            while j < len(tokens) and not (
                    tokens[j].kind == "punct" and tokens[j].value in ("{", ";")):
                j += 1
            if j >= len(tokens) or tokens[j].value == ";":
                pending = []
                i = j + 1
                continue
            close = _match_group(tokens, j)
            attrs, pending = pending, []
            if _has_serialize_derive(attrs):
                if name in structs and structs[name].keys:
                    problems.append(
                        f"Serialize 类型重名（enum 与 struct 同名）：{name}")
                else:
                    st = SerializedStruct(name=name)
                    st.reasons.append(
                        f"Serialize enum 的字段键无法静态展开为结构体字段：{name}")
                    structs[name] = st
            i = close + 1
            continue
        if depth == 0 and t.kind == "ident" and t.value == "struct":
            if i + 1 >= len(tokens) or tokens[i + 1].kind != "ident":
                raise ScanError(f"第 {t.line} 行：struct 缺少名字")
            name = tokens[i + 1].value
            j = i + 2
            while j < len(tokens) and not (
                    tokens[j].kind == "punct" and tokens[j].value in ("{", ";")):
                j += 1
            if j >= len(tokens):
                raise ScanError(f"第 {t.line} 行：struct {name} 缺少 body")
            if tokens[j].value == ";":
                pending = []
                i = j + 1
                continue
            close = _match_group(tokens, j)
            attrs, pending = pending, []
            has_ser = _has_serialize_derive(attrs)
            cfg_ser = any(a.startswith("cfg_attr") and "Serialize" in a
                          and "derive" in a for a in attrs)
            if has_ser or cfg_ser:
                if name in structs:
                    problems.append(f"Serialize 类型重名（后出现的定义覆盖前者）：{name}")
                st = _parse_serialized_struct(name, attrs, tokens[j + 1:close])
                if cfg_ser and not has_ser:
                    st.reasons.append(
                        f"#[cfg_attr] 条件 derive(Serialize) 无法静态判定：{name}")
                if any(a.split("(")[0].strip() == "cfg" for a in attrs):
                    st.reasons.append(f"结构体上的 #[cfg] 条件编译：{name}")
                structs[name] = st
            i = close + 1
            continue
        i += 1


def scan_impl_row_sources(tokens: list[Token],
                          structs: dict[str, SerializedStruct]) -> None:
    """补充 ``impl Dto { fn from_row }`` 里字段 ← ``row.get`` 列的对应关系。

    ``from_row`` 在 impl 里，``scan_scopes`` 不收 impl 内部函数；这里单独解析，
    让 DTO 字段的序列化键能由它实际消费的列来背书（否则 ``processName`` 这类
    改了名的字段会永远算 unbacked）。
    """
    depth = 0
    i = 0
    while i < len(tokens):
        t = tokens[i]
        if t.kind == "punct" and t.value == "{":
            depth += 1
        elif t.kind == "punct" and t.value == "}":
            depth -= 1
        elif depth == 0 and t.kind == "ident" and t.value == "impl":
            j = i + 1
            while j < len(tokens) and not (tokens[j].kind == "punct"
                                          and tokens[j].value == "{"):
                j += 1
            if j >= len(tokens):
                raise ScanError(f"第 {t.line} 行：impl 缺少 body")
            close = _match_group(tokens, j)
            header = tokens[i + 1:j + 1]  # 含 body 的 '{'，便于判断 "ident {"
            for_pos = next((k for k, x in enumerate(header)
                            if x.kind == "ident" and x.value == "for"), None)
            if for_pos is not None:
                # impl Trait for Dto：目标是 for 之后的类型 ident
                target = next((x.value for x in header[for_pos + 1:]
                               if x.kind == "ident"), None)
            else:
                # impl<T> Dto<T>：泛型参数组里的 ident 后面是 '>'/':'，不是 '<'/'{'
                target = next((header[k].value for k in range(len(header) - 1, -1, -1)
                               if header[k].kind == "ident"
                               and k + 1 < len(header)
                               and header[k + 1].value in ("<", "{")), None)
            st = structs.get(target) if target else None
            if st is not None:
                body = tokens[j + 1:close]
                _collect_from_row(body, st)
            i = close
        i += 1


def _collect_from_row(body: list[Token], st: SerializedStruct) -> None:
    """在 impl body 里找 ``fn from_row``，解析 ``Self { field: expr }`` 的列来源。"""
    k = 0
    while k + 1 < len(body):
        if body[k].kind == "ident" and body[k].value == "fn" \
                and body[k + 1].kind == "ident" and body[k + 1].value == "from_row":
            j = k + 2
            while j < len(body) and not (body[j].kind == "punct" and body[j].value == "{"):
                j += 1
            if j >= len(body):
                return
            close = _match_group(body, j)
            fn_body = body[j + 1:close]
            helpers = _local_row_helpers(fn_body)
            brace = next((x for x, tok in enumerate(fn_body)
                          if tok.kind == "ident" and tok.value == "Self"
                          and x + 1 < len(fn_body) and fn_body[x + 1].value == "{"), None)
            if brace is not None:
                fields_close = _match_group(fn_body, brace + 1)
                for item in _split_top_level(fn_body[brace + 2:fields_close]):
                    if not item or item[0].kind != "ident":
                        continue
                    field_name = item[0].value
                    if len(item) < 2 or item[1].value != ":":
                        continue
                    probe = HandlerInventory()
                    field_problems: set[str] = set()
                    for idx in range(2, len(item)):
                        _scan_row_access(item, idx, probe, field_problems, strict_named=True)
                        _scan_local_helper_call(item, idx, helpers, probe)
                    if probe.row_columns:
                        st.field_rows.setdefault(field_name, set()).update(
                            probe.row_columns)
                    if probe.row_positions:
                        st.reasons.append(
                            f"字段 {field_name} 的 row.get 是位置索引 "
                            f"{sorted(probe.row_positions)}，无法对应投影列")
                    for reason in sorted(field_problems):
                        st.reasons.append(f"字段 {field_name}：{reason}")
            k = close
            continue
        k += 1


def _local_row_helpers(fn_body: list[Token]) -> dict[str, set[int]]:
    """from_row 内本地 helper 的参数位置：哪些参数最终传给了 ``row.get`` 之类。

    形如 ``fn text(row: &Row, col: &str) -> String { row.get(col) ... }``：
    返回 ``{"text": {1}}``，调用 ``text(row, "xid")`` 时第 1 个实参就是列名。
    """
    helpers: dict[str, set[int]] = {}
    k = 0
    while k + 1 < len(fn_body):
        if fn_body[k].kind == "ident" and fn_body[k].value == "fn" \
                and fn_body[k + 1].kind == "ident":
            name = fn_body[k + 1].value
            j = k + 2
            while j < len(fn_body) and fn_body[j].value != "(":
                j += 1
            if j >= len(fn_body):
                break
            params_close = _match_group(fn_body, j)
            params = _split_group_items(fn_body, j + 1, params_close)
            body_open = params_close + 1
            while body_open < len(fn_body) and not (
                    fn_body[body_open].kind == "punct" and fn_body[body_open].value == "{"):
                body_open += 1
            if body_open >= len(fn_body):
                break
            body_close = _match_group(fn_body, body_open)
            helper_body = fn_body[body_open + 1:body_close]
            names = [item[0].value for item in params
                     if item and item[0].kind == "ident"]
            indexes = {idx for idx, pname in enumerate(names)
                       if _param_flows_to_row(helper_body, pname)}
            if indexes:
                helpers[name] = indexes
            k = body_close
            continue
        k += 1
    return helpers


def _param_flows_to_row(tokens: list[Token], param: str) -> bool:
    for i, t in enumerate(tokens):
        if t.kind != "ident" or t.value != param or i < 4:
            continue
        if tokens[i - 1].value == "(":
            # row.get(col) 或 row.get::<_, Option<String>>(col)：跳过 turbofish
            k = i - 2
            if k >= 0 and tokens[k].value == ">":
                depth = 0
                while k >= 0:
                    v = tokens[k].value
                    if v == ">":
                        depth += 1
                    elif v == "<":
                        depth -= 1
                        if depth == 0:
                            k -= 1
                            break
                    k -= 1
                while k >= 0 and tokens[k].value == ":":
                    k -= 1
            if k >= 2 and tokens[k].kind == "ident" \
                    and tokens[k].value in ("get", "try_get") \
                    and tokens[k - 1].value == "." and tokens[k - 2].value == "row":
                return True
        if tokens[i - 1].value == "," and tokens[i - 2].value == "row" \
                and tokens[i - 3].value == "(" \
                and tokens[i - 4].value in ("u2_s", "u2_num_opt"):
            return True
    return False


def _scan_local_helper_call(tokens: list[Token], idx: int,
                            helpers: dict[str, set[int]],
                            inv: HandlerInventory) -> None:
    t = tokens[idx]
    if t.kind != "ident" or t.value not in helpers:
        return
    if idx + 1 >= len(tokens) or tokens[idx + 1].value != "(":
        return
    close = _match_group(tokens, idx + 1)
    args = _split_group_items(tokens, idx + 2, close)
    for pos in helpers[t.value]:
        if pos < len(args) and len(args[pos]) == 1 and args[pos][0].kind == "str":
            inv.row_columns.add(args[pos][0].value)


@dataclass
class HandlerInventory:
    select_columns: set[str] = field(default_factory=set)
    select_tables: set[str] = field(default_factory=set)
    serialized_keys: set[str] = field(default_factory=set)
    row_columns: set[str] = field(default_factory=set)
    backed_keys: set[str] = field(default_factory=set)
    # 内联 map 条目里 key → 读到的列（等全部 token 扫完再与本 handler 的
    # SELECT 列求交，避免「SELECT 在后面」时漏判）。
    inline_key_columns: dict[str, set[str]] = field(default_factory=dict)
    select_count: int = 0
    # INSERT/UPDATE/DELETE 的 RETURNING 投影同样是 row 的列来源
    # （如 `INSERT ... RETURNING "xid"` 后 row.get("xid")），单独计数，
    # 不混进 selects（summary 里的 selects 只数真正的 SELECT）。
    returning_count: int = 0
    # `row.get(0)` 这类位置索引：等本 handler 的 SELECT 投影收齐后再按顺序映射，
    # 映射不唯一时 fail-loud（不再静默跳过）。
    row_positions: set[int] = field(default_factory=set)
    # INSERT ... SELECT 的投影列由 INSERT 自身消费（写入目标列），不是响应字段：
    # 参与 select_columns 的登记，但不该被算成 unused。
    consumed_keys: set[str] = field(default_factory=set)


def _row_arg_kind(arg: list[Token]) -> tuple[str, object] | None:
    """row.get 的第一个实参：("col", 列名) / ("pos", 下标) / ("expr", 原文)。"""
    if not arg:
        return None
    if len(arg) == 1 and arg[0].kind == "str":
        return ("col", arg[0].value)
    if arg[0].kind == "punct" and arg[0].value.isdigit() \
            and all(t.kind == "punct" and t.value.isdigit() for t in arg):
        return ("pos", int("".join(t.value for t in arg)))
    return ("expr", _join_tokens(arg))


def _row_columns_in(tokens: list[Token], inv: HandlerInventory) -> set[str]:
    """表达式里直接从 row 读出的列名：``row.get("c")`` / ``row.try_get::<_, T>("c")``。

    ``u2_s(row.get("c"))`` 这类包裹不用特判——内层的 ``row.get`` 照样会被看到。
    只认接收者是 ``row`` 的调用：别的行变量的列不属于本 handler 的 SELECT。
    列名不是字面量（变量 / 位置索引）时不再静默跳过：位置索引记进
    ``inv.row_positions`` 等投影收齐后映射；变量列名在 handler 作用域内
    无法静态判定（helper 的参数化读取），保持不记。
    """
    cols: set[str] = set()
    for i, t in enumerate(tokens):
        if t.kind != "ident" or t.value not in ("get", "try_get"):
            continue
        if i < 2 or tokens[i - 1].value != "." or tokens[i - 2].value != "row":
            continue
        k = i + 1
        if k + 1 < len(tokens) and tokens[k].value == ":" and tokens[k + 1].value == ":":
            k += 2
        if k < len(tokens) and tokens[k].value == "<":
            k = _skip_angle_group(tokens, k)
        if k >= len(tokens) or tokens[k].value != "(":
            continue
        close = _match_group(tokens, k)
        for arg in _split_group_items(tokens, k + 1, close):
            kind = _row_arg_kind(arg)
            if kind is None:
                continue
            if kind[0] == "col":
                cols.add(str(kind[1]))
            elif kind[0] == "pos":
                inv.row_positions.add(int(kind[1]))
            break
    return cols


def _skip_angle_group(tokens: list[Token], open_index: int) -> int:
    """跳过 ``<...>``（turbofish / 泛型参数），返回 ``>`` 之后的下标。"""
    depth = 0
    for j in range(open_index, len(tokens)):
        if tokens[j].kind != "punct":
            continue
        if tokens[j].value == "<":
            depth += 1
        elif tokens[j].value == ">":
            depth -= 1
            if depth == 0:
                return j + 1
    return len(tokens)


def _scan_map_from_iter(tokens: list[Token], idx: int, inv: HandlerInventory,
                        problems: set[str]) -> int | None:
    """idx 指向 'Map'；解析 Map::from_iter([...])，返回结束下标。"""
    j = idx + 1
    if [t.value for t in tokens[j:j + 3]] != [":", ":", "from_iter"]:
        return None
    if j + 3 >= len(tokens) or tokens[j + 3].value != "(":
        return None
    open_paren = j + 3
    close_paren = _match_group(tokens, open_paren)
    if open_paren + 1 >= len(tokens) or tokens[open_paren + 1].value != "[":
        problems.add("Map::from_iter 的参数不是字面量数组")
        return close_paren
    close_bracket = _match_group(tokens, open_paren + 1)
    for entry in _split_group_items(tokens, open_paren + 2, close_bracket):
        if not entry or entry[0].value != "(":
            problems.add("Map::from_iter 的元素不是 (key, value) 元组")
            continue
        close_tuple = _match_group(entry, 0)
        tuple_parts = _split_group_items(entry, 1, close_tuple)
        # 键永远是第一项，值取其余全部：值里可能带 turbofish 的逗号
        # （``row.get::<_, Option<String>>("xid")``），按括号切会被多切一项，
        # 但那些逗号都在第一个真分隔逗号之后，不影响 key 的解析。
        if len(tuple_parts) < 2:
            problems.add("Map::from_iter 的元素不是 (key, value) 二元组")
            continue
        key = _literal_key(tuple_parts[0])
        if key is None:
            problems.add("Map::from_iter 里的序列化键不是字面量")
        else:
            inv.serialized_keys.add(key)
            value_tokens = [t for part in tuple_parts[1:] for t in part]
            cols = _row_columns_in(value_tokens, inv)
            if cols:
                inv.inline_key_columns.setdefault(key, set()).update(cols)
    return close_paren


def _scan_json_macro(tokens: list[Token], idx: int, inv: HandlerInventory,
                     problems: set[str]) -> int | None:
    """idx 指向 'json' 且下一个是 '!'；提取对象字面量里的所有 "key": 。"""
    j = idx + 2
    if j < len(tokens) and tokens[j].value == "(":
        close = _match_group(tokens, j)
        inner_start, inner_end = j + 1, close
    else:
        inner_start, inner_end = j, len(tokens)
    if inner_start >= len(tokens) or tokens[inner_start].value != "{":
        return inner_end
    close_brace = _match_group(tokens, inner_start)
    for k in range(inner_start + 1, close_brace):
        # 字符串字面量 ":"（如 concat!(file!(), ":", ...)）不是键分隔符；
        # '::' 路径分隔也不是。其它 ':' 都是 json! 对象里的键值分隔符。
        if tokens[k].kind == "str" or tokens[k].value != ":":
            continue
        if tokens[k - 1].value == ":" or k + 1 >= close_brace or tokens[k + 1].value == ":":
            continue
        prev = tokens[k - 1]
        if prev.kind == "str":
            inv.serialized_keys.add(prev.value)
        else:
            # 动态键（如 [name]: value）会改变响应键集合，旧实现静默跳过，
            # 清单不记、门禁仍绿；这里按 fail-loud 口径记入 unparsed。
            problems.add("json! 序列化键不是字面量")
    return inner_end


_MAP_CONSTRUCTORS = ("new", "from_iter")


def _json_map_receivers(tokens: list[Token]) -> set[str]:
    """收集当前 scope 里用 ``[serde_json::]Map::new/from_iter`` 初始化的变量名。

    原实现只按硬编码变量名（m/map/item/...）猜哪些 insert 是序列化键，
    于是 ``let mut fields = serde_json::Map::new(); fields.insert(name, ..)``
    这类动态键被静默丢弃：键漂移后门禁仍是绿的。这里按*声明*识别 JSON Map，
    不把 ``HashMap``/``HashSet`` 收进来，保留原「避免 HashSet::insert 噪声」的意图。
    """
    names: set[str] = set()
    for i, t in enumerate(tokens):
        if t.kind != "ident" or t.value != "let":
            continue
        j = i + 1
        if j < len(tokens) and tokens[j].kind == "ident" and tokens[j].value == "mut":
            j += 1
        if j >= len(tokens) or tokens[j].kind != "ident":
            continue
        name = tokens[j].value
        k = j + 1
        while k < len(tokens) and tokens[k].value not in ("=", ";", "{", "}"):
            k += 1
        if k >= len(tokens) or tokens[k].value != "=":
            continue
        end = k + 1
        while end < len(tokens) and tokens[end].value != ";":
            end += 1
        for m in range(k + 1, end - 2):
            if tokens[m].kind != "ident" or tokens[m].value != "Map":
                continue
            if tokens[m + 1].value != ":" or tokens[m + 2].value != ":":
                continue
            if m + 3 < end and tokens[m + 3].kind == "ident" \
                    and tokens[m + 3].value in _MAP_CONSTRUCTORS:
                names.add(name)
                break
    return names


def _scan_inserts(tokens: list[Token], idx: int, inv: HandlerInventory,
                  problems: set[str], map_receivers: set[str]) -> None:
    if idx + 1 >= len(tokens) or tokens[idx + 1].value != "(":
        return
    close = _match_group(tokens, idx + 1)
    args = _split_group_items(tokens, idx + 2, close)
    if len(args) < 2:
        return
    key = _literal_key(args[0])
    if key is None:
        # 只报“看起来是 map 的接收者”：历史白名单 + 当前 scope 内声明为
        # [serde_json::]Map 的变量。HashSet/HashMap::insert 不收，避免噪声。
        receiver = tokens[idx - 2].value if idx >= 2 and tokens[idx - 1].value == "." else ""
        if receiver in ("m", "map", "item", "path_items", "obj", "out", "wo", "result") \
                or receiver in map_receivers:
            problems.add("map.insert 的序列化键不是字面量")
        return
    inv.serialized_keys.add(key)
    cols = _row_columns_in([t for arg in args[1:] for t in arg], inv)
    if cols:
        inv.inline_key_columns.setdefault(key, set()).update(cols)


_ROW_RECEIVERS = ("row", "r")


def _is_row_receiver(name: str) -> bool:
    return name in _ROW_RECEIVERS or name.endswith("_row") or re.fullmatch(r"r\d+", name) is not None


def _scan_row_access(tokens: list[Token], idx: int, inv: HandlerInventory,
                     problems: set[str], strict_named: bool = False) -> None:
    """收集 row 列来源。strict_named=True（DTO 的 from_row）时，列名不是字面量
    就 fail-loud；handler 作用域里变量列名多为 helper 的参数化读取，保持不记
    （位置索引两种情况都记进 inv.row_positions 等投影收齐后映射）。"""
    t = tokens[idx]
    if t.kind != "ident":
        return
    if t.value in ("get", "try_get") and idx >= 2 and tokens[idx - 1].value == "." \
            and tokens[idx - 2].kind == "ident" and _is_row_receiver(tokens[idx - 2].value):
        j = idx + 1
        if j + 1 < len(tokens) and tokens[j].value == ":" and tokens[j + 1].value == ":":
            j += 2
        j = _skip_angles(tokens, j)
        if j < len(tokens) and tokens[j].value == "(":
            close = _match_group(tokens, j)
            args = _split_group_items(tokens, j + 1, close)
            kind = _row_arg_kind(args[0]) if args else None
            if kind is not None:
                if kind[0] == "col":
                    inv.row_columns.add(str(kind[1]))
                elif kind[0] == "pos":
                    inv.row_positions.add(int(kind[1]))
                elif strict_named:
                    problems.add(f"row.get 的列名不是字面量：{kind[1]}")
        return
    if t.value in ("u2_s", "u2_num_opt") and idx + 1 < len(tokens) and tokens[idx + 1].value == "(":
        close = _match_group(tokens, idx + 1)
        args = _split_group_items(tokens, idx + 2, close)
        if len(args) >= 2:
            kind = _row_arg_kind(args[1])
            if kind is not None and kind[0] == "col":
                inv.row_columns.add(str(kind[1]))
            elif kind is not None and kind[0] == "pos":
                inv.row_positions.add(int(kind[1]))
            elif kind is not None and strict_named:
                problems.add(f"{t.value} 的列名不是字面量：{kind[1]}")


def _enclosing_format_args(tokens: list[Token], idx: int) -> list[list[Token]] | None:
    """idx 处的字符串若是 ``format!(...)`` 的首个实参，返回按顶层逗号切开的实参列表。"""
    for j in range(idx - 1, 1, -1):
        if tokens[j].value == "(" and tokens[j - 1].value == "!" \
                and tokens[j - 2].value == "format":
            if _match_group(tokens, j) > idx:
                return _split_group_items(tokens, j + 1, _match_group(tokens, j))
            return None
    return None


_FORMAT_PLACEHOLDER = re.compile(r"\{\}|\{([A-Za-z_][A-Za-z0-9_]*)\}")


def _format_arg_value(arg: list[Token], consts: dict[str, str]) -> str | None:
    if len(arg) == 1 and arg[0].kind == "str":
        return arg[0].value
    if len(arg) == 1 and arg[0].kind == "ident" and arg[0].value in consts:
        return consts[arg[0].value]
    return None


def _implicit_format_value(name: str, consts: dict[str, str],
                           tokens: list[Token]) -> str | None:
    """``format!("{COLS} ...")`` 的隐式捕获：只认同作用域内没有被 ``let`` 遮蔽的常量。"""
    if name not in consts:
        return None
    for k in range(len(tokens) - 1):
        if tokens[k].value == "let" and tokens[k + 1].value == name:
            return None
    return consts[name]


def _resolve_format_sql(tokens: list[Token], idx: int,
                        consts: dict[str, str]) -> str | None:
    """把 ``format!("SELECT {} ...", CONST)`` 的占位符按字符串常量展开。

    支持位置占位 ``{}`` 与简单命名占位 ``{name}``。投影（第一个 ``FROM`` 之前）
    的占位若能静态确定（字符串字面量或带字符串值的 ``const``）就展开；无法
    确定的占位一律替换成参数占位 ``$1``：投影项带显式 ``AS`` 别名时输出列名
    仍是别名（可解析），没有别名时 ``_projection_column`` 仍 fail-loud；
    ``FROM`` 之后的 ``$1`` 既不是裸列也不是幽灵表，不影响投影解析。带格式
    说明的占位（``{:?}``）与不配对的花括号一律返回 None，继续 fail-loud 进
    ``unparsed``。
    """
    text = tokens[idx].value
    stripped = _FORMAT_PLACEHOLDER.sub("", text)
    if "{" in stripped or "}" in stripped:
        return None
    args = _enclosing_format_args(tokens, idx)
    if not args or len(args[0]) != 1 or args[0][0] is not tokens[idx]:
        return None
    positional: list[list[Token]] = []
    named: dict[str, str | None] = {}
    for arg in args[1:]:
        if len(arg) >= 3 and arg[0].kind == "ident" and arg[1].value == "=":
            named[arg[0].value] = _format_arg_value(arg[2:], consts)
        else:
            positional.append(arg)
    out: list[str] = []
    last = 0
    arg_i = 0
    for m in _FORMAT_PLACEHOLDER.finditer(text):
        out.append(text[last:m.start()])
        last = m.end()
        if m.group(1) is None:
            value = (_format_arg_value(positional[arg_i], consts)
                     if arg_i < len(positional) else None)
            arg_i += 1
        else:
            value = named.get(m.group(1))
            if value is None and m.group(1) not in named:
                value = _implicit_format_value(m.group(1), consts, tokens)
        if value is None:
            # 投影里的占位交给 _projection_column 判定（有别名则解析成别名，
            # 无别名仍 fail-loud）；FROM 之后的中性占位用 $1，避免被当成
            # 裸列或幽灵表。
            value = "$1"
        out.append(value)
    out.append(text[last:])
    if arg_i != len(positional):
        return None
    return "".join(out)


def _collect_str_consts(token_lists: list[list[Token]]) -> dict[str, str]:
    """收集 ``const NAME: &str = "..."`` 的字符串值（跨文件），供 format! 模板展开。"""
    consts: dict[str, str] = {}
    for tokens in token_lists:
        for i, t in enumerate(tokens):
            if t.kind != "ident" or t.value != "const":
                continue
            if i + 1 >= len(tokens) or tokens[i + 1].kind != "ident":
                continue
            name = tokens[i + 1].value
            depth = 0
            for j in range(i + 2, len(tokens)):
                v = tokens[j].value
                if tokens[j].kind == "punct" and v in "([{":
                    depth += 1
                elif tokens[j].kind == "punct" and v in ")]}":
                    depth -= 1
                elif depth == 0 and v == ";":
                    break
                elif depth == 0 and v == "=":
                    if j + 1 < len(tokens) and tokens[j + 1].kind == "str":
                        consts.setdefault(name, tokens[j + 1].value)
                    break
    return consts


def _constructed_dto_names(tokens: list[Token],
                           serialized_structs: dict[str, SerializedStruct],
                           signature: list[Token]) -> set[str]:
    """函数体里以 ``Name { ... }`` 字面量构造的已注册 DTO（不依赖 SELECT）。

    t885：写操作回执（``{"id": ...}`` / ``{"count": ...}``）没有 Row 可 from_row，
    但函数体里构造的 DTO 字面量就是响应形状。旧口径只在同函数有 SELECT/RETURNING
    时才计 DTO 键，把这些 handler 改成 typed DTO 后它们会整条从快照里消失。

    只对**响应生产者**生效（签名含 Json / ActionResult / Value）：纯规划函数（如
    ``approval_overdue`` 返回 ``Vec<ApprovalOverdue>``）构造 DTO 只是中间值，
    计键只会制造 unbacked 噪声。``Result<Value, AppError>`` 是 axum 直接返回
     JSON 的常见形态（t952 的 cms 列表信封），同样属于响应生产者。
    """
    if not any(t.value in ("Json", "ActionResult", "Value") for t in signature):
        return set()
    names: set[str] = set()
    for k in range(len(tokens) - 1):
        t = tokens[k]
        if t.kind == "ident" and t.value in serialized_structs \
                and tokens[k + 1].value == "{":
            names.add(t.value)
    return names


def inventory_scope(scope: Scope,
                    serialized_structs: dict[str, SerializedStruct] | None = None,
                    consts: dict[str, str] | None = None,
                    ) -> tuple[HandlerInventory, set[str]]:
    inv = HandlerInventory()
    problems: set[str] = set()
    # 本 handler 里各条 SELECT/RETURNING 的投影顺序（row.get(idx) 靠它映射）。
    projections: list[list[str]] = []
    unordered_projection = False
    tokens = scope.body
    map_receivers = _json_map_receivers(tokens)
    for idx, t in enumerate(tokens):
        if t.kind == "str":
            text = t.value.strip()
            if not text:
                continue
            head = _SQL_WORD_RE.match(text)
            head_word = head.group(0).upper() if head else ""
            if head_word in ("SELECT", "WITH"):
                sql_text = text
                if consts is not None:
                    resolved = _resolve_format_sql(tokens, idx, consts)
                    if resolved is not None:
                        sql_text = resolved
                try:
                    parsed = parse_select(sql_text)
                except SqlParseError as exc:
                    # `WITH ... INSERT ... RETURNING` 没有顶层 SELECT：
                    # 退回解析 RETURNING 投影，实在没有才报错。
                    returning = _returning_projection(sql_text)
                    if returning is None:
                        problems.add(f"无法解析的 SELECT：{exc}")
                        continue
                    try:
                        parsed = parse_select("SELECT " + returning)
                    except SqlParseError as rexc:
                        problems.add(f"无法解析的 RETURNING：{rexc}")
                        continue
                    inv.returning_count += 1
                    inv.select_columns.update(parsed.columns)
                    inv.select_tables.update(parsed.tables)
                    continue
                inv.select_count += 1
                inv.select_columns.update(parsed.columns)
                inv.select_tables.update(parsed.tables)
                if any(_find_sql_keyword(sql_text, word)
                       for word in ("UNION", "EXCEPT", "INTERSECT")):
                    # 集合运算的投影被归一成排序集合，位置索引没有确定顺序。
                    unordered_projection = True
                else:
                    projections.append(parsed.columns)
            elif head_word in ("INSERT", "UPDATE", "DELETE", "MERGE", "TRUNCATE"):
                sql_text = text
                if consts is not None:
                    resolved = _resolve_format_sql(tokens, idx, consts)
                    if resolved is not None:
                        sql_text = resolved
                returning = _returning_projection(sql_text)
                if returning is not None:
                    try:
                        parsed = parse_select("SELECT " + returning)
                    except SqlParseError as exc:
                        problems.add(f"无法解析的 RETURNING：{exc}")
                    else:
                        inv.returning_count += 1
                        inv.select_columns.update(parsed.columns)
                        inv.select_tables.update(parsed.tables)
                        projections.append(parsed.columns)
                # INSERT ... SELECT / UPDATE ... FROM (SELECT ...) 的 SELECT 投影
                # 同样是行来源：旧实现只看 RETURNING，整块 SELECT 被静默丢掉。
                try:
                    parsed = parse_select(sql_text)
                except SqlParseError:
                    # 投影里的 $N 是绑定值：中性化后再解析一次（只限本分支）。
                    neutral = _neutralize_bind_params(sql_text)
                    try:
                        parsed = parse_select(neutral) if neutral != sql_text else None
                    except SqlParseError:
                        parsed = None
                if parsed is not None:
                    inv.select_count += 1
                    inv.select_columns.update(parsed.columns)
                    inv.select_tables.update(parsed.tables)
                    # 插入源的投影列由 INSERT 消费，不进入 unused 度量。
                    inv.consumed_keys.update(
                        _canonical_field(c) for c in parsed.columns)
                    if any(_find_sql_keyword(sql_text, word)
                           for word in ("UNION", "EXCEPT", "INTERSECT")):
                        unordered_projection = True
                    else:
                        projections.append(parsed.columns)
            elif re.search(r"\bSELECT\b", text, re.I):
                problems.add("SQL 字面量不以已知语句开头")
        else:
            _scan_row_access(tokens, idx, inv, problems)
            if t.kind == "ident" and t.value == "Map":
                end = _scan_map_from_iter(tokens, idx, inv, problems)
                if end is not None:
                    continue
            if t.kind == "ident" and t.value == "json" and idx + 1 < len(tokens) \
                    and tokens[idx + 1].value == "!":
                _scan_json_macro(tokens, idx, inv, problems)
            if t.kind == "ident" and t.value == "insert":
                _scan_inserts(tokens, idx, inv, problems, map_receivers)
    # row.get(idx)：投影顺序唯一时才映射成列名，否则 fail-loud（旧实现直接跳过）。
    for pos in sorted(inv.row_positions):
        if unordered_projection:
            problems.add(f"row.get({pos}) 在集合运算投影上无法确定列顺序")
            continue
        candidates = {proj[pos] for proj in projections if pos < len(proj)}
        if len(candidates) == 1:
            inv.row_columns.add(candidates.pop())
        elif candidates:
            problems.add(
                f"row.get({pos}) 位置索引无法对应唯一投影列（候选 {sorted(candidates)}）")
        else:
            problems.add(
                f"row.get({pos}) 位置索引没有对应投影列（本函数解析到 "
                f"{len(projections)} 条 SELECT）")
    # 只在同一个函数里既有 SELECT 又有 DTO 返回时才计入：纯转发的 wrapper 没有
    # 自己的查询，把 DTO 键记到它头上只会让 unbacked_keys 变成噪声。
    # t885：除了 SELECT/RETURNING，函数体里构造的 DTO 字面量也算数据面。
    constructed = (_constructed_dto_names(tokens, serialized_structs, scope.signature)
                   if serialized_structs else set())
    if serialized_structs and (inv.select_count or inv.returning_count or constructed):
        dto_names: set[str] = set(constructed)
        # 词法器把 ``->`` 切成两个 punct：'-' 和 '>'。
        arrow = next((k for k in range(len(scope.signature) - 1)
                      if scope.signature[k].value == "-"
                      and scope.signature[k + 1].value == ">"), None)
        if arrow is not None:
            for t in scope.signature[arrow + 2:]:
                if t.kind == "ident" and t.value in serialized_structs:
                    dto_names.add(t.value)
        # 某些 handler 把返回类型擦除成 Value（ActionResult<Value>），DTO 只在
        # 函数体里以 ``to_value(XxxRow::from_row(&row))`` 出现；签名关联不到它，
        # 会导致 serialized_keys 漏计、select 列被误算 unused。补认函数体内
        # ``XxxRow::from_row`` 的类型（dto_names 去重，签名已带的不会重复计）。
        # 词法器把 ``::`` 切成两个 punct ':' ':'。
        for k in range(len(tokens) - 3):
            if (tokens[k].kind == "ident"
                    and tokens[k + 1].value == ":"
                    and tokens[k + 2].value == ":"
                    and tokens[k + 3].value == "from_row"
                    and tokens[k].value in serialized_structs):
                dto_names.add(tokens[k].value)
        for name in dto_names:
            st = serialized_structs[name]
            inv.serialized_keys.update(st.keys)
            # 背书必须限定在本 handler 自己查到的列上：同一个 DTO 被多个
            # handler 返回时，别的 handler 的 SELECT 不能替这里洗白。
            for field, cols in st.field_rows.items():
                if field not in st.field_keys:
                    continue  # skip/flatten 的字段不参与序列化度量
                consumed = cols & inv.select_columns
                inv.row_columns.update(consumed)
                if consumed:
                    inv.backed_keys.add(st.field_keys[field])
            problems.update(st.reasons)
    # 内联 map 的背书同样限定在本 handler 自己的 SELECT 列上（F4 口径）：
    # row.get("x") 读的列若不在本函数的 SELECT 里，要么是别名错位、要么是运行期
    # 取列失败，都不该被当成「已有来源」洗白。
    if inv.select_count or inv.returning_count:
        for key, cols in inv.inline_key_columns.items():
            consumed = cols & inv.select_columns
            if consumed:
                inv.backed_keys.add(key)
                inv.row_columns.update(consumed)
    return inv, problems


# ─────────────────────────── 快照构建 / 比对 ───────────────────────────


def _canonical_field(name: str) -> str:
    """比较用的字段归一化。

    本仓库的历史命名约定：数据库列多为 ``x`` 前缀（``xid``/``xcreateTime``），
    JSON 键去掉前缀并转驼峰（``id``/``createTime``），另有一部分 SQL 别名用
    snake_case（``create_time``）。只在**派生度量**里做归一化，快照里仍保留原文。
    """
    n = name
    if len(n) > 1 and n[0] == "x":
        n = n[1:]
    if "_" in n:
        parts = n.split("_")
        n = parts[0] + "".join(p[:1].upper() + p[1:] for p in parts[1:])
    return n.lower()


def collect_sources(source: Path) -> list[Path]:
    """--source 可以是单个 .rs 文件，也可以是目录（递归取 *.rs）。"""
    if source.is_dir():
        return sorted(p for p in source.rglob("*.rs") if p.is_file())
    if source.is_file():
        return [source]
    raise ScanError(f"源路径不存在: {source}")


def _is_test_module_file(path: Path, root: Path, test_modules: set[str]) -> bool:
    """``#[cfg(test)] mod tests;`` 声明的模块文件（含其子目录）一律排除。"""
    try:
        parts = path.relative_to(root).parts
    except ValueError:
        parts = (path.name,)
    if path.stem in test_modules:
        return True
    return any(part in test_modules for part in parts[:-1])


def _callee_names(tokens: list[Token], known: set[str]) -> set[str]:
    """函数体里引用的本仓函数名：直接调用 ``f(``，或作为 ``.map(f)`` 等高阶参数。"""
    higher_order = {"map", "filter_map", "and_then", "for_each", "unwrap_or_else", "or_else"}
    out: set[str] = set()
    for i, t in enumerate(tokens[:-1]):
        if t.kind != "ident" or t.value not in known:
            continue
        if tokens[i + 1].value == "(":
            out.add(t.value)
        elif (i >= 2 and tokens[i - 1].value == "("
              and tokens[i - 2].value in higher_order):
            out.add(t.value)
    return out


def _from_row_types(tokens: list[Token]) -> set[str]:
    """函数体里直接出现的 ``XxxRow::from_row`` 的 DTO 名（``::`` 被切成 ':' ':'）。"""
    out: set[str] = set()
    for k in range(len(tokens) - 3):
        if (tokens[k].kind == "ident"
                and tokens[k + 1].value == ":"
                and tokens[k + 2].value == ":"
                and tokens[k + 3].value == "from_row"):
            out.add(tokens[k].value)
    return out


def _param_names(signature: list[Token]) -> list[str | None]:
    """fn 签名的参数名（按位置；解构/self 等取第一个 ident 或 None）。"""
    open_idx = next((i for i, t in enumerate(signature) if t.value == "("), None)
    if open_idx is None:
        return []
    close = _match_group(signature, open_idx)
    names: list[str | None] = []
    for group in _split_group_items(signature, open_idx + 1, close):
        names.append(next((t.value for t in group if t.kind == "ident"), None))
    return names


def _row_param_positions(signature: list[Token], body: list[Token]) -> set[int]:
    """哪些参数位置最终传给了 ``row.get(...)``（跨函数 helper 的列参数）。"""
    params = _param_names(signature)
    positions: set[int] = set()
    for i, t in enumerate(body):
        if t.kind != "ident" or t.value not in ("get", "try_get"):
            continue
        if i < 2 or body[i - 1].value != "." or body[i - 2].value != "row":
            continue
        k = i + 1
        while k < len(body) and body[k].value != "(":
            k += 1
        if k >= len(body):
            continue
        close = _match_group(body, k)
        args = _split_group_items(body, k + 1, close)
        if len(args) == 1 and len(args[0]) == 1 and args[0][0].kind == "ident":
            name = args[0][0].value
            if name in params:
                positions.add(params.index(name))
    return positions


def _helper_call_columns(body: list[Token],
                         row_params: dict[str, set[int]]) -> set[str]:
    """``u2_s(row, "xdata")`` 这类 helper 调用里，落在 row 参数位置的列名。"""
    cols: set[str] = set()
    for i, t in enumerate(body[:-1]):
        if t.kind != "ident" or t.value not in row_params or body[i + 1].value != "(":
            continue
        close = _match_group(body, i + 1)
        args = _split_group_items(body, i + 2, close)
        for pos in row_params[t.value]:
            if pos < len(args) and len(args[pos]) == 1 and args[pos][0].kind == "str":
                cols.add(args[pos][0].value)
    return cols


def _route_handler_names(tokens: list[Token]) -> set[str]:
    """``.route("path", get(h).post(h2))`` 里注册的 handler 名（取路径最后一段）。"""
    methods = {"get", "post", "put", "delete", "patch", "head", "options", "trace"}
    out: set[str] = set()
    for i, t in enumerate(tokens[:-1]):
        if not (t.kind == "ident" and t.value == "route"
                and i >= 1 and tokens[i - 1].value == "."
                and tokens[i + 1].value == "("):
            continue
        close = _match_group(tokens, i + 1)
        args = _split_group_items(tokens, i + 2, close)
        for arg in args[1:]:
            k = 0
            while k < len(arg):
                if (arg[k].kind == "ident" and arg[k].value in methods
                        and k + 1 < len(arg) and arg[k + 1].value == "("):
                    group_close = _match_group(arg, k + 1)
                    idents = [x.value for x in arg[k + 2:group_close] if x.kind == "ident"]
                    if idents:
                        out.add(idents[-1])
                    k = group_close
                k += 1
    return out


def _propagate_cross_function(
    merged: dict[str, HandlerInventory],
    fn_calls: dict[str, set[str]],
    fn_from_row: dict[str, set[str]],
    structs: dict[str, SerializedStruct],
    helper_cols: dict[str, set[str]] | None = None,
) -> None:
    """把「行生产者 → 调用方 DTO 序列化」的列记为已消费。

    形状：``F`` 调用行生产者 ``P``（返回 Row / Vec<Row> / Option<Row>），并把 P 的
    行交给 ``XxxRow::from_row``（直接或经 shaper，如 ``u2_snap_page_json``）。
    只有同一函数内既有调用又有序列化才归因；DTO 字段对应的列与 P 的 SELECT 列求交，
    避免把别的查询的列算到 P 头上。CALL 图只走本仓函数名，不猜方法调用。
    """
    # 传递闭包：函数自身读到的列 + 它调用的 helper 读到的列（multi-hop）。
    effective = {name: set(inv.row_columns) for name, inv in merged.items()}
    for name, cols in (helper_cols or {}).items():
        effective.setdefault(name, set()).update(cols)
    changed = True
    while changed:
        changed = False
        for f, calls in fn_calls.items():
            target = effective.setdefault(f, set())
            for callee in calls:
                extra = effective.get(callee, set()) - target
                if extra:
                    target |= extra
                    changed = True

    serializers = {f for f, dtos in fn_from_row.items() if dtos}
    changed = True
    while changed:
        changed = False
        for f, calls in fn_calls.items():
            if f not in serializers and calls & serializers:
                serializers.add(f)
                changed = True
    dto_reach = {f: set(fn_from_row.get(f, ())) for f in serializers}
    changed = True
    while changed:
        changed = False
        for f in serializers:
            for callee in fn_calls.get(f, ()):
                extra = dto_reach.get(callee, set()) - dto_reach[f]
                if extra:
                    dto_reach[f] |= extra
                    changed = True
    for f in sorted(serializers):
        if not dto_reach[f]:
            continue
        for callee in sorted(fn_calls.get(f, ())):
            inv = merged.get(callee)
            if inv is None or not inv.select_columns:
                continue
            for dto in sorted(dto_reach[f]):
                st = structs.get(dto)
                if st is None:
                    continue
                for dto_field, cols in st.field_rows.items():
                    if dto_field not in st.field_keys:
                        continue  # skip/flatten 的字段不参与序列化度量
                    consumed = cols & inv.select_columns
                    if not consumed:
                        continue
                    inv.row_columns.update(consumed)
                    inv.backed_keys.add(st.field_keys[dto_field])
    # 行消费者（读 row 列的 callee，如 u2_snap_json）→ 调用者的 SELECT 列：
    # helper 里对这些列的读取算作调用者已消费，否则 helper 的读永远记在
    # 自己的条目上、生产者的列被误算 unused。只取交集，不跨查询归因。
    for f, calls in fn_calls.items():
        inv_f = merged.get(f)
        if inv_f is None or not inv_f.select_columns:
            continue
        for callee in calls:
            consumed = effective.get(callee, set()) & inv_f.select_columns
            if consumed:
                inv_f.row_columns.update(consumed)
        # 本函数经 helper 读到的列同样算已消费。
        consumed = effective.get(f, set()) & inv_f.select_columns
        if consumed:
            inv_f.row_columns.update(consumed)
    # 无 SELECT 的转发函数：同时调用唯一行生产者与行消费者时，消费者的读归因给生产者。
    for f, calls in fn_calls.items():
        producers = [c for c in calls if c in merged and merged[c].select_columns]
        if len(producers) != 1:
            continue
        consumer_cols: set[str] = set()
        for callee in calls:
            consumer_cols |= effective.get(callee, set())
        consumer_cols |= effective.get(f, set())
        producer = merged[producers[0]]
        consumed = consumer_cols & producer.select_columns
        if consumed:
            producer.row_columns.update(consumed)
            inv_f = merged.get(f)
            if inv_f is not None:
                # 转发者自身也带上归因，避免它作为 helper 被丢进 unparsed / 榜单。
                inv_f.row_columns.update(consumed)


def inventory_tree(source: Path, crate: str, source_label: str | None = None) -> dict:
    """扫描一个 .rs 文件或整个 src 目录，产出字段清单快照。"""
    label = source_label if source_label is not None else _source_label(source)
    paths = collect_sources(source)
    root = source if source.is_dir() else source.parent
    scans: list[tuple[Path, list[Token], ScopeScan]] = []
    test_modules: set[str] = set()
    for path in paths:
        tokens = tokenize(path.read_text(encoding="utf-8"))
        scan = scan_scopes(tokens)
        test_modules |= scan.external_test_modules
        scans.append((path, tokens, scan))

    scanned: list[Path] = []
    excluded: list[Path] = []
    for path, _, _ in scans:
        if source.is_dir() and _is_test_module_file(path, root, test_modules):
            excluded.append(path)
        else:
            scanned.append(path)

    serialized_structs: dict[str, SerializedStruct] = {}
    struct_problems: list[str] = []
    consts = _collect_str_consts([tokens for _, tokens, _ in scans])
    for path, tokens, _ in scans:
        if path in scanned:
            structs, problems = scan_serialized_structs(tokens)
            serialized_structs.update(structs)
            struct_problems.extend(problems)
    for path, tokens, _ in scans:
        if path in scanned:
            scan_impl_row_sources(tokens, serialized_structs)

    merged: dict[str, HandlerInventory] = {}
    origins: dict[str, set[str]] = {}
    # 跨函数归因：函数名 → 它调用的本仓函数 / 它直接调用的 DTO from_row 类型。
    fn_calls: dict[str, set[str]] = {}
    fn_from_row: dict[str, set[str]] = {}
    known_names = {scope.name for _, _, scan in scans for scope in scan.functions}
    # 跨函数 helper 的列参数位置（如 u2_s(row, "xdata") 的第 1 个参数是列名）。
    row_params = {
        scope.name: _row_param_positions(scope.signature, scope.body)
        for _, _, scan in scans
        for scope in scan.functions
    }
    helper_cols: dict[str, set[str]] = {}
    unparsed: list[dict[str, str]] = [
        {"scope": "serde", "reason": r} for r in struct_problems]
    for path, _, scan in scans:
        if path not in scanned:
            continue
        unparsed.extend({"scope": u["scope"], "reason": u["reason"]} for u in scan.unparsed)
        for scope in scan.functions:
            inv, problems = inventory_scope(scope, serialized_structs, consts)
            for reason in sorted(problems):
                unparsed.append({"scope": scope.name, "reason": reason})
            fn_calls.setdefault(scope.name, set()).update(
                _callee_names(scope.body, known_names))
            fn_from_row.setdefault(scope.name, set()).update(
                _from_row_types(scope.body))
            helper_cols.setdefault(scope.name, set()).update(
                _helper_call_columns(scope.body, row_params))
            slot = merged.setdefault(scope.name, HandlerInventory())
            slot.select_columns |= inv.select_columns
            slot.select_tables |= inv.select_tables
            slot.select_count += inv.select_count
            slot.returning_count += inv.returning_count
            slot.serialized_keys |= inv.serialized_keys
            slot.row_columns |= inv.row_columns
            slot.backed_keys |= inv.backed_keys
            slot.consumed_keys |= inv.consumed_keys
            origins.setdefault(scope.name, set()).add(path.name)
    for name, files in sorted(origins.items()):
        if len(files) > 1:
            unparsed.append({"scope": name, "reason": "handler 重名，跨文件合并"})
    # 行生产者被调用方（直接或经 shaper）用 DTO from_row 序列化时，归因其 SELECT 列。
    _propagate_cross_function(
        merged, fn_calls, fn_from_row, serialized_structs, helper_cols)
    # 不再静默丢弃：仍无任何归因的 scope 必须留下带 reason 的 unparsed 记录。
    for name in sorted(merged):
        inv = merged[name]
        if inv.select_columns or inv.select_tables or inv.serialized_keys or inv.row_columns:
            continue
        if fn_from_row.get(name) or any(
                fn_from_row.get(c) for c in fn_calls.get(name, ())):
            reason = "只做行转发/序列化（无自身 SELECT），列已归因到行生产者"
        else:
            reason = "无可归因的数据面（无 SELECT / 序列化 / row 读取）"
        unparsed.append({"scope": name, "reason": reason})
        del merged[name]

    # 路由注册面：routes.rs 里注册的处理器逐个对账，未落入 handlers 的写明理由
    # （re-export/跨 crate 委托，或本 crate 有定义但无数据面可归因）。
    route_names: set[str] = set()
    for path, tokens, _ in scans:
        if path in scanned:
            route_names |= _route_handler_names(tokens)
    for name in sorted(route_names - set(merged)):
        reason = (
            "路由处理器在本 crate 有定义，但无可归因的数据面（纯转发/helper）"
            if name in known_names
            else "路由处理器在本 crate 无 fn 定义（re-export / 跨 crate 委托）"
        )
        unparsed.append({"scope": name, "reason": reason})

    handlers: dict[str, dict] = {}
    for name, inv in sorted(merged.items()):
        selected = {_canonical_field(c) for c in inv.select_columns if c != "*"}
        row_fields = {_canonical_field(r) for r in inv.row_columns}
        serialized = {_canonical_field(k) for k in inv.serialized_keys}
        named = {c for c in inv.select_columns if c != "*"}
        handlers[name] = {
            "route_handler": name in route_names,
            "select_columns": sorted(inv.select_columns),
            "select_tables": sorted(inv.select_tables),
            "select_count": inv.select_count,
            "serialized_keys": sorted(inv.serialized_keys),
            "row_columns": sorted(inv.row_columns),
            "unbacked_keys": sorted(k for k in inv.serialized_keys
                                    if _canonical_field(k) not in selected | row_fields
                                    and k not in inv.backed_keys),
            "unused_columns": sorted(c for c in named
                                     if _canonical_field(c)
                                     not in serialized | row_fields | inv.consumed_keys),
        }

    dedup = {(u["scope"], u["reason"]) for u in unparsed}
    unparsed = [{"scope": sc, "reason": r} for sc, r in sorted(dedup)]
    summary = {
        "handlers": len(handlers),
        "handlers_with_select": sum(1 for h in handlers.values() if h["select_columns"]),
        "handlers_with_serialized_keys": sum(1 for h in handlers.values() if h["serialized_keys"]),
        "handlers_with_unbacked_keys": sum(1 for h in handlers.values() if h["unbacked_keys"]),
        "selects": sum(h["select_count"] for h in handlers.values()),
        "serialized_keys": len({k for h in handlers.values() for k in h["serialized_keys"]}),
        "unparsed": len(unparsed),
        "unbacked_keys": sum(len(h["unbacked_keys"]) for h in handlers.values()),
        "unused_columns": sum(len(h["unused_columns"]) for h in handlers.values()),
        "routes_registered": len(route_names),
        "routes_resolved": len(route_names & set(handlers)),
        "routes_unresolved": len(route_names - set(handlers)),
    }
    return {
        "schema_version": SCHEMA_VERSION,
        "tool": TOOL_NAME,
        "crate": crate,
        "source": label,
        # files / excluded_test_files 仅作参考，不参与比对：文件间搬迁不算漂移。
        "files": [path.relative_to(root).as_posix() for path in scanned],
        "excluded_test_files": [path.relative_to(root).as_posix() for path in excluded],
        "handlers": handlers,
        "unparsed": unparsed,
        "summary": summary,
    }


_LIST_FIELDS = (
    "select_columns",
    "select_tables",
    "serialized_keys",
    "row_columns",
    "unbacked_keys",
    "unused_columns",
)


def compare_snapshots(expected: dict, actual: dict) -> list[str]:
    problems: list[str] = []
    meta_problems: list[str] = []
    for meta in ("schema_version", "crate", "source"):
        if expected.get(meta) != actual.get(meta):
            meta_problems.append(
                f"元数据 {meta}: 快照={expected.get(meta)!r} 当前={actual.get(meta)!r}"
            )
    if meta_problems:
        # 元数据不一致说明 --source / --snapshot / --crate 配错（多快照场景高发，
        # 例如拿 cms 快照比 surface 源码）。此时源码与快照不是同一对象，逐项
        # 比对只会产生成百上千条无意义的 handler/unparsed DRIFT，把真正的根因
        # 淹没。短路只报元数据问题：要么修正参数，要么确认迁移后 --write 重生成。
        # 修正后元数据一致，下面的完整比对照常执行，不会掩盖真实列/键漂移。
        return meta_problems
    problems.extend(meta_problems)
    # summary 是据以判断收敛进展的派生指标（unbacked_keys / unused_columns /
    # unparsed 等）。它由 handlers/unparsed 算出，但作为独立字段写进快照：
    # 手工篡改（把指标改成 0 让数字"好看"）不会改变任何 handler 的列表，
    # 逐项比对发现不了，门禁会被骗绿。这里单独比对每个计数，堵住这条绕过
    # 门禁的路。键集也必须对称一致：只比对两边共有 key 会留下另一条绕过——
    # 把整个 summary key 从快照删掉（例如删 unused_columns 让难看的 273 消失），
    # 该 key 就不在交集里、不会被比对、门禁照样骗绿。任一方向的键集差异都报，
    # 快照必须完整产出当前工具的每个指标（工具升级后需 --write 重生成）。
    exp_sum = expected.get("summary", {})
    act_sum = actual.get("summary", {})
    for key in sorted(set(exp_sum) - set(act_sum)):
        problems.append(f"summary 快照多余 key: {key}（当前工具已不产出，需 --write）")
    for key in sorted(set(act_sum) - set(exp_sum)):
        problems.append(
            f"summary 快照缺失 key: {key}（当前={act_sum[key]}，快照被删改或工具升级后需 --write）"
        )
    for key in sorted(set(exp_sum) & set(act_sum)):
        if exp_sum[key] != act_sum[key]:
            problems.append(
                f"summary {key}: 快照={exp_sum[key]} 当前={act_sum[key]}"
            )
    exp_unparsed = {(u["scope"], u["reason"]) for u in expected.get("unparsed", [])}
    act_unparsed = {(u["scope"], u["reason"]) for u in actual.get("unparsed", [])}
    for scope, reason in sorted(exp_unparsed - act_unparsed):
        problems.append(f"unparsed 消失: {scope}: {reason}")
    for scope, reason in sorted(act_unparsed - exp_unparsed):
        problems.append(f"unparsed 新增: {scope}: {reason}")
    exp_h = expected.get("handlers", {})
    act_h = actual.get("handlers", {})
    for name in sorted(set(exp_h) - set(act_h)):
        problems.append(f"handler 消失: {name}")
    for name in sorted(set(act_h) - set(exp_h)):
        problems.append(f"handler 新增: {name}")
    for name in sorted(set(exp_h) & set(act_h)):
        for fld in _LIST_FIELDS:
            e = set(exp_h[name].get(fld, []))
            a = set(act_h[name].get(fld, []))
            if e == a:
                continue
            parts = []
            if a - e:
                parts.append("+[" + ", ".join(sorted(a - e)) + "]")
            if e - a:
                parts.append("-[" + ", ".join(sorted(e - a)) + "]")
            problems.append(f"{name}: {fld} {' '.join(parts)}")
        if exp_h[name].get("select_count") != act_h[name].get("select_count"):
            problems.append(
                f"{name}: select_count {exp_h[name].get('select_count')} -> {act_h[name].get('select_count')}"
            )
    # 豁免是人工复核过的「真动态」清单：它必须仍然对应一个当前 unparsed 候选。
    # 候选消失（工具词法变强 / 代码改静态）后豁免就失去依据，必须报错让人复核，
    # 否则豁免会变成永久的黑洞。
    act_scopes = {u.get("scope") for u in actual.get("unparsed", [])}
    for scope in sorted(expected.get("exemptions") or {}):
        if scope not in act_scopes:
            problems.append(
                f"豁免已失效: {scope} 不再是 unparsed 候选（请删除豁免或复查解析）"
            )
    return problems


# ─────────────────────────── CLI ───────────────────────────


def _load_snapshot(path: Path) -> dict:
    with path.open("r", encoding="utf-8") as fh:
        return json.load(fh)


def _source_label(source: Path) -> str:
    try:
        return source.resolve().relative_to(BACKEND_ROOT).as_posix()
    except ValueError:
        return source.name


def _inferred_crate(source: Path) -> str | None:
    """从 source 路径推断 crate 名（形如 crates/<crate>/src[/...]）。

    --crate 只是写入快照元数据的字符串，--source 才是实际扫描路径；两者
    必须指向同一 crate，否则会生成「crate=A 但 source=B」的自相矛盾快照。
    路径不在 crates/<crate>/src 结构下时返回 None（不做校验）。
    """
    parts = _source_label(source).replace("\\", "/").split("/")
    if len(parts) >= 3 and parts[0] == "crates" and parts[2] == "src":
        return parts[1]
    return None


def run_check(source: Path, snapshot: Path, crate: str,
              source_label: str | None = None,
              warn_unparsed: bool = True) -> tuple[int, list[str], dict]:
    expected = _load_snapshot(snapshot)
    actual = inventory_tree(source, crate, source_label)
    if warn_unparsed:
        exemptions = expected.get("exemptions") or {}
        for entry in actual["unparsed"]:
            note = (f"（已豁免：{exemptions[entry['scope']]}）"
                    if entry["scope"] in exemptions else "")
            print(f"WARN unparsed handler: {entry['scope']}: {entry['reason']}{note}")
    problems = compare_snapshots(expected, actual)
    if problems:
        print(f"field-inventory: DRIFT ({len(problems)} 处)  source={actual['source']}")
        for problem in problems:
            print(f"  DRIFT {problem}")
        return 1, problems, actual
    s = actual["summary"]
    print(
        "field-inventory: OK "
        f"(handlers={s['handlers']}, selects={s['selects']}, "
        f"serialized_keys={s['serialized_keys']}, unbacked_keys={s['unbacked_keys']}, "
        f"unused_columns={s['unused_columns']}, unparsed={s['unparsed']})"
    )
    return 0, problems, actual


def run_write(source: Path, snapshot: Path, crate: str) -> int:
    inferred = _inferred_crate(source)
    if inferred is not None and inferred != crate:
        # 多快照场景高发：漏传 --source 时它仍是默认的 surface 源码目录，
        # 而 --crate 换成了别的值。静默写出的快照元数据自相矛盾，下一次
        # --check 会被元数据短路拦下（t101），但用户往往不知道是 --write
        # 时配错的参数。这里在源头 fail-loud，直接点名两个参数。
        print(
            f"field-inventory: ERROR --crate={crate!r} 与 --source 推断的 crate "
            f"{inferred!r} 不一致（source={_source_label(source)!r}）；"
            "请修正其中一个参数，避免生成自相矛盾的快照",
            file=sys.stderr,
        )
        return 2
    # 豁免是人工复核的注解，不是从源码算出来的：重写快照时保留仍有效的条目，
    # 失效的（scope 已不在 unparsed 候选里）明确打印并丢弃，不静默延续黑洞。
    carried: dict[str, str] = {}
    actual = inventory_tree(source, crate)
    candidates = {u["scope"] for u in actual["unparsed"]}
    if snapshot.is_file():
        for scope, reason in sorted((_load_snapshot(snapshot).get("exemptions") or {}).items()):
            if scope in candidates:
                carried[scope] = reason
            else:
                print(f"[field-inventory] 豁免已失效，写入时移除：{scope}")
    actual["exemptions"] = carried
    snapshot.parent.mkdir(parents=True, exist_ok=True)
    with snapshot.open("w", encoding="utf-8", newline="\n") as fh:
        json.dump(actual, fh, ensure_ascii=False, indent=2, sort_keys=True)
        fh.write("\n")
    s = actual["summary"]
    print(
        f"field-inventory: wrote {snapshot} "
        f"(handlers={s['handlers']}, selects={s['selects']}, "
        f"serialized_keys={s['serialized_keys']}, unparsed={s['unparsed']})"
    )
    return 0


_INJECT_SERIALIZED_KEY = '("__self_test_key".to_string(), Value::Null),'
_INJECT_TURBOFISH_KEY = (
    '("__self_test_turbofish".to_string(), '
    'row.get::<_, Option<String>>("xid").unwrap_or_default()),'
)
_APPENDED_UNPARSABLE = """
pub async fn __self_test_unparsable_handler() {
    let col = "xid";
    let _sql = format!("SELECT {col} FROM x_task");
}
"""
# 接收者变量名刻意不在历史白名单里：只有按「let ... = Map::new()」声明识别
# 才会记 unparsed。若识别缺失，注入后 --check 仍为绿，本步 FAIL。
_APPENDED_DYNAMIC_MAP = """
pub async fn __self_test_dynamic_map_handler() {
    let mut __self_test_dyn_map = serde_json::Map::new();
    let __self_test_dyn_key = "xid";
    __self_test_dyn_map.insert(__self_test_dyn_key, serde_json::Value::Null);
}
"""
# 只在真正会被当作 handler 扫描的源码文件里找 json!({...}) 注入点，
# 避免命中 #[cfg(test)] 内联模块里的 json! 而让注入步骤形同虚设。
_JSON_KEY_INJECT_FILES = {
    "openapi.rs", "work.rs", "workcompleted.rs", "u2_support.rs",
    "lib.rs", "main.rs", "tool_bridge.rs",
}


def _cfg_test_module_ranges(tokens: list[Token]) -> list[tuple[int, int]]:
    """返回源码中内联 #[cfg(test)] mod ... { ... } 的 token 下标区间。

    内联测试模块不在字段清单扫描范围内：注入器若命中其中的 json!，改写会被
    scanner 整段跳过，自检就会变成「改了但 --check 仍然绿」的假阴性。
    """
    ranges: list[tuple[int, int]] = []
    i = 0
    cfg_test = False
    while i < len(tokens):
        t = tokens[i]
        if t.kind == "punct" and t.value == "#" and i + 1 < len(tokens) and tokens[i + 1].value == "[":
            close = _match_group(tokens, i + 1)
            attr = _join_tokens(tokens[i + 2:close])
            if "cfg" in attr and "test" in attr:
                cfg_test = True
            i = close + 1
            continue
        if cfg_test and t.kind == "ident" and t.value == "mod":
            j = i + 1
            while j < len(tokens) and tokens[j].value not in ("{", ";"):
                j += 1
            if j < len(tokens) and tokens[j].value == "{":
                close = _match_group(tokens, j)
                ranges.append((i, close))
                i = close + 1
                cfg_test = False
                continue
        cfg_test = False
        i += 1
    return ranges


def _inject_json_dynamic_key(path: Path, source: str) -> tuple[str, int]:
    """在 handler 源文件里首个非测试模块的 json!({...}) 插入一个动态键。"""
    if path.name not in _JSON_KEY_INJECT_FILES:
        raise ScanError("不是可注入 json! 动态键的 handler 源文件")
    toks = tokenize(source)
    test_ranges = _cfg_test_module_ranges(toks)

    def in_test_module(idx: int) -> bool:
        return any(start <= idx <= end for start, end in test_ranges)

    for i, t in enumerate(toks):
        if in_test_module(i):
            continue
        if t.kind != "ident" or t.value != "json":
            continue
        j = i + 1
        if j >= len(toks) or toks[j].value != "!":
            continue
        j += 1
        if j < len(toks) and toks[j].value == "(":
            j += 1
        if j >= len(toks) or toks[j].value != "{":
            continue
        pos = toks[j].end
        line = source.count("\n", 0, pos) + 1
        return source[:pos] + "[__self_test_dyn_key]: 1, " + source[pos:], line
    raise ScanError("没有找到测试模块之外的 json!({...}) 注入点")


def _inject_select_column(source: str) -> tuple[str, int]:
    for t in tokenize(source):
        if t.kind != "str":
            continue
        text = t.value.strip()
        m = _SQL_WORD_RE.match(text)
        if not m or m.group(0).upper() != "SELECT":
            continue
        try:
            parse_select(text)
        except SqlParseError:
            continue
        raw = source[t.start:t.end]
        sel = re.search(r"(?i)\bSELECT\b", raw)
        if not sel:
            continue
        injected = raw[:sel.end()] + " __self_test_probe," + raw[sel.end():]
        return source[:t.start] + injected + source[t.end:], t.line
    raise ScanError("自检注入失败：找不到可解析的 SELECT 字面量")


_INJECT_LITERAL_PROJECTION = " '__self_test_literal',"


def _inject_literal_projection(source: str) -> tuple[str, int]:
    """给现有 SELECT 加一个 SQL 字面量投影项；正确实现下清单不应有任何漂移。"""
    for t in tokenize(source):
        if t.kind != "str":
            continue
        text = t.value.strip()
        m = _SQL_WORD_RE.match(text)
        if not m or m.group(0).upper() != "SELECT":
            continue
        try:
            parse_select(text)
        except SqlParseError:
            continue
        raw = source[t.start:t.end]
        sel = re.search(r"(?i)\bSELECT\b", raw)
        if not sel:
            continue
        injected = raw[:sel.end()] + _INJECT_LITERAL_PROJECTION + raw[sel.end():]
        return source[:t.start] + injected + source[t.end:], t.line
    raise ScanError("自检注入失败：找不到可解析的 SELECT 字面量")


_SET_OP_BRANCH_RE = re.compile(
    r"(?i)\b(?:UNION|EXCEPT|INTERSECT)\b(?:\s+(?:ALL|DISTINCT))?[\s\\]*\bSELECT\b\s+"
)


def _inject_union_branch_column(source: str) -> tuple[str, int]:
    """给顶层集合运算（UNION/EXCEPT/INTERSECT）的后续分支投影加一列。"""
    for t in tokenize(source):
        if t.kind != "str":
            continue
        raw = source[t.start:t.end]
        m = _SET_OP_BRANCH_RE.search(raw)
        if not m:
            continue
        injected = raw[:m.end()] + "__self_test_union_col, " + raw[m.end():]
        return source[:t.start] + injected + source[t.end:], t.line + raw[:m.end()].count("\n")
    raise ScanError("自检注入失败：找不到集合运算后续分支的 SELECT 投影")


def _inject_set_op_branch_dynamic_column(source: str) -> tuple[str, int]:
    """给集合运算后续分支塞一个动态投影：该分支不能被静默跳过。"""
    for t in tokenize(source):
        if t.kind != "str":
            continue
        raw = source[t.start:t.end]
        m = _SET_OP_BRANCH_RE.search(raw)
        if not m:
            continue
        injected = raw[:m.end()] + "{__self_test_branch_col}, " + raw[m.end():]
        return source[:t.start] + injected + source[t.end:], t.line + raw[:m.end()].count("\n")
    raise ScanError("自检注入失败：找不到集合运算后续分支的 SELECT 投影")


_DERIVED_TABLE_SELECT_RE = re.compile(r"(?i)\b(?:FROM|JOIN)\s*\(\s*SELECT\b")


def _inject_derived_table_column(source: str) -> tuple[str, int]:
    """给 FROM (SELECT ...) 派生表内层投影加一列；只看外层的实现会骗绿。"""
    for t in tokenize(source):
        if t.kind != "str":
            continue
        raw = source[t.start:t.end]
        content = raw.lstrip()
        if content.startswith('"'):
            content = content[1:]
        head = _SQL_WORD_RE.match(content.lstrip())
        if not head or head.group(0).upper() not in ("SELECT", "WITH"):
            continue  # 测试里的 " FROM (SELECT" 等片段不是可执行 SQL
        m = _DERIVED_TABLE_SELECT_RE.search(raw)
        if not m:
            continue
        injected = raw[:m.end()] + " __self_test_inner_col," + raw[m.end():]
        return source[:t.start] + injected + source[t.end:], t.line + raw[:m.end()].count("\n")
    raise ScanError("自检注入失败：找不到 FROM (SELECT ...) 派生表")


_SUBQUERY_SELECT_ONE_RE = re.compile(r"(?is)\(\s*select\s+1\s+from\b")


def _inject_subquery_column(source: str) -> tuple[str, int]:
    """给非派生表子查询（IN / EXISTS / 标量）的投影加一个别名列。

    不递归子查询的实现看不到它，--check 仍绿。
    """
    for t in tokenize(source):
        if t.kind != "str":
            continue
        raw = source[t.start:t.end]
        content = raw.lstrip()
        if content.startswith('"'):
            content = content[1:]
        head = _SQL_WORD_RE.match(content.lstrip())
        if not head or head.group(0).upper() not in ("SELECT", "WITH"):
            continue  # INSERT/UPDATE 的 RETURNING 分支不看子查询，注入也没意义
        for m in _SUBQUERY_SELECT_ONE_RE.finditer(raw):
            # 派生表 / CTE 体由既有注入步骤覆盖，这里只打普通子查询。
            if _CTE_OR_DERIVED_PREFIX_RE.search(raw[max(0, m.start() - 24):m.start()]):
                continue
            from_at = m.end() - len("from")
            injected = raw[:from_at] + "AS __self_test_sub_col " + raw[from_at:]
            return (source[:t.start] + injected + source[t.end:],
                    t.line + raw[:from_at].count("\n"))
    raise ScanError("自检注入失败：找不到可注入的普通子查询")


def _inject_from_row_column_variable(path: Path, source: str) -> tuple[str, int]:
    """在 DTO 的 from_row 的 Self 字面量里**新增**一个列名来自变量的字段。

    旧实现只认字面量，遇到变量就静默跳过（纯新增 ⇒ 指标不变 ⇒ 门禁仍绿）；
    新实现在 from_row 里对非字面量列名 fail-loud。
    """
    if path.parent.name != "dto":
        raise ScanError("非 dto 目录")
    struct = re.search(r"\bpub struct ([A-Z][A-Za-z0-9_]*)", source)
    if not struct or not _dto_used_by_handler(path, struct.group(1)):
        raise ScanError("该 DTO 没有在 handler 中以 from_row 使用，注入它无法证明列来源被计入")
    fn = re.search(r"fn from_row\s*\([^)]*\)[^{]*\{", source)
    if not fn:
        raise ScanError("找不到 from_row")
    lit = re.search(r"Self\s*\{", source[fn.end():])
    if not lit:
        raise ScanError("from_row 里没有 Self 字面量")
    at = fn.end() + lit.end()
    injected = (
        source[:at]
        + "\n            __self_test_field: row.get(__self_test_col),"
        + source[at:]
    )
    return injected, source.count("\n", 0, at) + 1


_INSERT_SELECT_RE = re.compile(r"(?i)\bSELECT\b\s+")


def _top_level_select(text: str) -> int | None:
    """括号深度 0 处第一个 SELECT 的起始下标（跳过单引号字符串）。"""
    depth = 0
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        if ch == "'":
            i += 1
            while i < n:
                if text[i] == "'":
                    if i + 1 < n and text[i + 1] == "'":
                        i += 2
                        continue
                    break
                i += 1
        elif ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
        elif depth == 0 and text[i:i + 6].upper() == "SELECT" \
                and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
            return i
        i += 1
    return None


def _inject_insert_select_column(source: str) -> tuple[str, int]:
    """给 INSERT ... SELECT 的 SELECT 投影加一列；只看 RETURNING 的实现会骗绿。

    只挑「注入后确实能被解析」的候选（投影里可能有动态占位或缺少顶层 FROM），
    否则注入不可观测，自检会形同虚设。
    """
    for t in tokenize(source):
        if t.kind != "str":
            continue
        raw = source[t.start:t.end]
        content = raw.lstrip()
        if content.startswith('"'):
            content = content[1:]
        head = _SQL_WORD_RE.match(content.lstrip())
        if not head or head.group(0).upper() != "INSERT":
            continue
        # 先用去转义的 SQL 文本验证注入可被解析，再对 raw 做同样注入。
        select_at = _top_level_select(t.value)
        if select_at is None:
            continue
        mm = _INSERT_SELECT_RE.match(t.value, select_at)
        if not mm:
            continue
        injected_value = (t.value[:mm.end()] + "__self_test_insert_col, "
                          + t.value[mm.end():])
        try:
            parse_select(_neutralize_bind_params(injected_value))
        except SqlParseError:
            continue
        raw_at = _top_level_select(raw)
        if raw_at is None:
            continue
        rm = _INSERT_SELECT_RE.match(raw, raw_at)
        if not rm:
            continue
        injected = raw[:rm.end()] + "__self_test_insert_col, " + raw[rm.end():]
        return (source[:t.start] + injected + source[t.end:],
                t.line + raw[:rm.end()].count("\n"))
    raise ScanError("自检注入失败：找不到可观测的 INSERT ... SELECT")


_APPENDED_DTO_LITERAL = """
pub async fn __self_test_dto_literal_handler() -> Result<Json<ActionResult<Value>>, AppError> {
    let _ = crate::dto::count_row::CountRow { count: 1 };
    Ok(Json(ActionResult::success(Value::Null)))
}
"""


def _inject_dto_literal_without_select(source: str) -> tuple[str, int]:
    """只在函数体里构造 DTO 字面量、没有 SELECT 的 handler：旧口径会漏计。"""
    return source + _APPENDED_DTO_LITERAL, 0


_APPENDED_DTO_LITERAL_VALUE_TMPL = """
pub async fn __self_test_dto_literal_value_handler() -> Result<Value, AppError> {{
    let _ = {dto} {{ }};
    Ok(Value::Null)
}}
"""


def _inject_dto_literal_value_return(source: str) -> tuple[str, int]:
    """返回 Result<Value, AppError> 的响应生产者也必须计入 DTO 字面量键。"""
    structs, _ = scan_serialized_structs(tokenize(source))
    if not structs:
        raise NoInjectionPoint("当前 crate 没有 #[derive(Serialize)] 结构体可用于注入")
    return source + _APPENDED_DTO_LITERAL_VALUE_TMPL.format(dto=sorted(structs)[0]), 0


def _inject_returning_column(source: str) -> tuple[str, int]:
    for t in tokenize(source):
        if t.kind != "str":
            continue
        text = t.value.strip()
        m = _SQL_WORD_RE.match(text)
        if not m or m.group(0).upper() not in ("INSERT", "UPDATE", "DELETE"):
            continue
        if not _RETURNING_RE.search(text):
            continue
        raw = source[t.start:t.end]
        idx = raw.upper().find("RETURNING")
        if idx < 0:
            continue
        end = idx + len("RETURNING")
        return source[:t.start] + raw[:end] + " __self_test_col," + raw[end:] + source[t.end:], t.line
    raise ScanError("自检注入失败：找不到带 RETURNING 的 SQL 字面量")


def _inject_map_entry(source: str, payload: str) -> tuple[str, int]:
    tokens = tokenize(source)
    for idx, t in enumerate(tokens):
        if t.kind != "ident" or t.value != "Map":
            continue
        if [x.value for x in tokens[idx + 1:idx + 4]] != [":", ":", "from_iter"]:
            continue
        if idx + 4 >= len(tokens) or tokens[idx + 4].value != "(":
            continue
        open_paren = idx + 4
        if open_paren + 1 < len(tokens) and tokens[open_paren + 1].value == "[":
            pos = tokens[open_paren + 1].end
            return source[:pos] + payload + source[pos:], t.line
    raise ScanError("自检注入失败：找不到 Map::from_iter([...])")


def _inject_serialized_key(source: str) -> tuple[str, int]:
    return _inject_map_entry(source, _INJECT_SERIALIZED_KEY)


def _inject_drop_row_source(source: str) -> tuple[str, int]:
    """把内联 map 里一处 ``row.get(...)`` 换成常量：键还在，列来源没了。"""
    for needle in ('row.get::<_, Option<String>>("process")', 'row.get("process")'):
        pos = source.find(needle)
        if pos >= 0:
            line = source.count("\n", 0, pos) + 1
            return source[:pos] + "Value::String(String::new())" + source[pos + len(needle):], line
    # fallback: 其它 crate（如 cms_assemble_control）没有 process 列，
    # 但仍须证明「row 列来源被计入清单」：替换任意 row.get 的字符串列名。
    m = re.search(r'row\.get::<_, Option<String>>\("[^"]+"\)|row\.get\("[^"]+"\)', source)
    if m:
        pos = m.start()
        line = source.count("\n", 0, pos) + 1
        return source[:pos] + "Some(String::new())" + source[m.end():], line
    raise ScanError("自检注入失败：找不到可替换的 row.get 列来源")


def _inject_const_sql_column(source: str) -> tuple[str, int]:
    """fallback: 无 U2_SNAP_COLS 时，注入 format! 的 SELECT 投影列。

    cms 这类 crate 的动态 SQL 写成 ``format!("SELECT ... FROM {table} ...")``：
    投影静态、FROM 之后才动态（可中性替换）。改投影列后 --check 必须变红，
    证明 format! 展开出的列被计入清单。
    """
    toks = tokenize(source)
    for i, t in enumerate(toks):
        if t.kind != "str":
            continue
        text = t.value.strip()
        m = _SQL_WORD_RE.match(text)
        if not m or m.group(0).upper() != "SELECT":
            continue
        prev = [x.value for x in toks[max(0, i - 3):i]]
        if not (len(prev) >= 2 and prev[-2:] == ["!", "("]):
            continue
        if len(prev) < 3 or prev[-3] != "format":
            continue
        # 只注入投影能被静态展开的 format!（FROM 前不能有无名占位）。
        resolved = _resolve_format_sql(toks, i, {})
        if resolved is None:
            continue
        # 展开后必须真能解析：占位中性替换成 $1 之后，仍可能因投影无别名
        # 而 fail-loud。注入到这种 SQL 上只会改 unparsed 的原文、不改已记录的
        # (scope, reason)，自检会假绿。
        try:
            parse_select(resolved)
        except SqlParseError:
            continue
        raw = source[t.start:t.end]
        sel = re.search(r"(?i)\bSELECT\b", raw)
        if not sel:
            continue
        injected = raw[:sel.end()] + " __self_test_col," + raw[sel.end():]
        return source[:t.start] + injected + source[t.end:], t.line
    raise ScanError("自检注入失败：找不到可注入的 format! SELECT 字符串")


def _inject_format_const(source: str) -> tuple[str, int]:
    """给 U2_SNAP_COLS 多塞一列：format! 展开出的 SELECT 投影必须随之漂移。"""
    needle = 'const U2_SNAP_COLS: &str = "'
    pos = source.find(needle)
    if pos < 0:
        return _inject_const_sql_column(source)
    line = source.count("\n", 0, pos) + 1
    insert = pos + len(needle)
    # 常量本身是一整条 Rust 字符串，列之间用的是 \" 转义，注入时保持同样形态。
    return source[:insert] + '\\"__self_test_col\\", ' + source[insert:], line


_FIELD_RENAME_RE = re.compile(r'#\[serde\(rename = "([^"]+)"\)\]')


def _inject_field_level_rename(source: str) -> tuple[str, int]:
    """fallback: dto uses field-level #[serde(rename = "...")] rather than rename_all.

    Some crates (e.g. cms_assemble_control) rename every DTO field explicitly and
    have no rename_all. Self-test must still work: changing any serde key makes
    --check red, which proves DTO keys are inventoried.
    """
    m = _FIELD_RENAME_RE.search(source)
    if not m:
        raise ScanError(
            'self-test injection failed: dto has neither rename_all = "camelCase" '
            "nor field-level serde rename"
        )
    replacement = f'#[serde(rename = "{m.group(1)}__self_test_field")]'
    line = source.count("\n", 0, m.start()) + 1
    return source[:m.start()] + replacement + source[m.end():], line


def _dto_used_by_handler(path: Path, name: str) -> bool:
    """DTO 是否在 dto/ 之外的 handler 里经 ``Name::from_row(...)`` 进入清单。

    self-test 必须改到**真正贡献序列化键**的 DTO：只被 helper 内部转发使用、
    没有 handler 归因的 DTO 改了 serde 属性也不会让 --check 变红，会让门禁
    自证假绿（t952 发现 cms 的 AppDictRow 正是这种情况）。
    """
    root = path.parent.parent
    if not root.is_dir():
        return False
    for candidate in root.rglob("*.rs"):
        if candidate == path or candidate.parent.name == "dto":
            continue
        try:
            text = candidate.read_text(encoding="utf-8")
        except OSError:
            continue
        lines = text.splitlines(keepends=True)
        for m in re.finditer(re.escape(f"{name}::from_row("), text):
            line_no = text.count("\n", 0, m.start())
            start = line_no
            while start >= 0 and not re.match(r"\s*(pub )?(async )?fn ", lines[start]):
                start -= 1
            if start < 0:
                continue
            header = "".join(lines[start:min(line_no + 1, start + 25)])
            if "async fn" in header and "Result<" in header:
                return True

    return False

def _rename_all_changes_keys(source: str, attr_at: int) -> bool:
    """rename_all 改动是否真会改键：结构体里至少一个未显式 rename、带下划线的字段。

    字段全带显式 ``#[serde(rename = ...)]`` 时改 rename_all 键集不变，注入后
    --check 仍绿会误报门禁失效；这种情况退回字段级 rename（同样证明键被计入）。
    """
    struct = re.search(r"\bpub struct [A-Z][A-Za-z0-9_]*", source[attr_at:])
    if not struct:
        return False
    body_at = source.find("{", attr_at + struct.end())
    if body_at < 0:
        return False
    depth = 0
    end = len(source)
    for i in range(body_at, len(source)):
        if source[i] == "{":
            depth += 1
        elif source[i] == "}":
            depth -= 1
            if depth == 0:
                end = i
                break
    prev = ""
    for line in source[body_at:end].splitlines():
        stripped = line.strip()
        if stripped.startswith("pub ") and ":" in stripped:
            name = stripped[4:].split(":")[0].strip()
            if "_" in name and "serde(rename" not in prev:
                return True
        if stripped and not stripped.startswith("//"):
            prev = stripped
    return False

def _inject_dto_rename(path: Path, source: str) -> tuple[str, int]:
    """Change serde rename on a DTO that actually contributes handler keys.

    Falls back to field-level rename when rename_all is absent.
    """
    if path.parent.name != "dto":
        raise ScanError("非 dto 目录")
    struct = re.search(r"\bpub struct ([A-Z][A-Za-z0-9_]*)", source)
    if not struct or not _dto_used_by_handler(path, struct.group(1)):
        raise ScanError("该 DTO 没有在 handler 中以 from_row 使用，注入它无法证明键被计入")
    m = re.search(r'#\[serde\(rename_all = "camelCase"\)\]', source)
    if not m or not _rename_all_changes_keys(source, m.start()):
        return _inject_field_level_rename(source)
    line = source.count("\n", 0, m.start()) + 1
    return source[:m.start()] + '#[serde(rename_all = "snake_case")]' + source[m.end():], line


def _inject_dto_rename_nested(path: Path, source: str) -> tuple[str, int]:
    """Change rename_all to rename_all(serialize = ...) on a key-contributing DTO.

    Falls back to field-level rename when rename_all is absent: nested form does
    not apply there, but a field-level rename likewise proves serde keys are in
    the inventory (fail-loud self-test purpose).
    """
    if path.parent.name != "dto":
        raise ScanError("非 dto 目录")
    struct = re.search(r"\bpub struct ([A-Z][A-Za-z0-9_]*)", source)
    if not struct or not _dto_used_by_handler(path, struct.group(1)):
        raise ScanError("该 DTO 没有在 handler 中以 from_row 使用，注入它无法证明键被计入")
    m = re.search(r'#\[serde\(rename_all = "camelCase"\)\]', source)
    if not m or not _rename_all_changes_keys(source, m.start()):
        return _inject_field_level_rename(source)
    return (source[:m.start()] + '#[serde(rename_all(serialize = "snake_case"))]'
            + source[m.end():], source.count("\n", 0, m.start()) + 1)


def _check_tree(label: str, source: Path, snapshot: Path, crate: str,
                tmpdir: Path, source_label: str,
                injector=None, injector_wants_path: bool = False) -> tuple[int, list[str]]:
    """把源码复制到临时目录（可注入一处改动），再跑 --check。

    source_label 固定传真实源码标签，避免临时路径污染快照元数据比对。
    """
    copy_root = tmpdir / label
    if source.is_dir():
        shutil.copytree(source, copy_root)
        main_file = copy_root / "lib.rs"
    else:
        copy_root.mkdir()
        main_file = copy_root / source.name
        shutil.copy2(source, main_file)
    if injector is not None:
        # 拆分后 SQL/序列化不一定还在 lib.rs：依次尝试每个会被扫描的源码文件。
        if source.is_dir():
            candidates = sorted(copy_root.rglob("*.rs"))
        else:
            candidates = [main_file]
        texts = {p: p.read_text(encoding="utf-8") for p in candidates}
        if source.is_dir():
            test_modules: set[str] = set()
            for text in texts.values():
                test_modules |= scan_scopes(tokenize(text)).external_test_modules
            candidates = [
                p for p in candidates if not _is_test_module_file(p, copy_root, test_modules)
            ]
        for candidate in candidates:
            try:
                if injector_wants_path:
                    injected, line = injector(candidate, texts[candidate])
                else:
                    injected, line = injector(texts[candidate])
            except ScanError:
                continue
            candidate.write_text(injected, encoding="utf-8")
            if line:
                print(f"[self-test]   注入点 {candidate.name} 第 {line} 行附近")
            break
        else:
            raise NoInjectionPoint("自检注入失败：所有被扫描的源码文件都没有可注入的位置")
    code, problems, _ = run_check(copy_root, snapshot, crate, source_label=source_label,
                                 warn_unparsed=False)
    return code, problems


def run_self_test(source: Path, snapshot: Path, crate: str) -> int:
    if not snapshot.is_file():
        print(f"[self-test] FAIL：快照不存在 {snapshot}，先跑 --write", file=sys.stderr)
        return 1
    import tempfile

    source_label = _source_label(source)

    def checked(check_label, *a, **kw):
        """跑一个注入步骤；当前 crate 无对应结构时返回 None（能力门控，跳过）。

        surface / cms 等有大量行映射的 crate 仍逐步 fail-loud；mcp_server
        这类无 SELECT / 无 row.get 的纯桥接 crate，只对适用步骤做断言，
        其余步骤明确 SKIP，而不是把「无注入点」误报成脚本故障。
        """
        try:
            return _check_tree(check_label, *a, **kw)
        except NoInjectionPoint as exc:
            print(f"[self-test] SKIP：{check_label} —— {exc}")
            return None

    with tempfile.TemporaryDirectory(prefix="field_inventory_") as tmp:
        tmpdir = Path(tmp)
        print("[self-test] 1/9 基线：未改动源码时 --check 必须为绿")
        code, problems = _check_tree("baseline", source, snapshot, crate, tmpdir, source_label)
        if code != 0:
            print(f"[self-test] FAIL：基线不是绿（exit={code}），先跑 --write 更新快照")
            for p in problems[:20]:
                print(f"  {p}")
            return 1
        print("[self-test]   GREEN: baseline --check exit=0")

        print("[self-test] 2/9 注入一条 SELECT 列改动：--check 必须变红")
        r = checked("select_column", source, snapshot, crate, tmpdir, source_label,
                    _inject_select_column)
        if r is not None:
            code, problems = r
            if code == 0:
                print("[self-test] FAIL：注入 SELECT 列后 --check 仍然为绿")
                return 1
            print(f"[self-test]   RED as required: --check exit={code}")
            for p in problems[:3]:
                print(f"  {p}")

        print("[self-test] 3/9 注入一条序列化键改动：--check 必须变红")
        r = checked("serialized_key", source, snapshot, crate, tmpdir, source_label,
                    _inject_serialized_key)
        if r is not None:
            code, problems = r
            if code == 0:
                print("[self-test] FAIL：注入序列化键后 --check 仍然为绿")
                return 1
            print(f"[self-test]   RED as required: --check exit={code}")
            for p in problems[:3]:
                print(f"  {p}")

        print("[self-test] 4/9 注入无法解析的 handler：必须进 unparsed 且 --check 变红")
        r = checked("unparsable", source, snapshot, crate, tmpdir, source_label,
                    lambda text: (text + _APPENDED_UNPARSABLE, 0))
        if r is not None:
            code, problems = r
            if code == 0:
                print("[self-test] FAIL：无法解析的 handler 没有让 --check 变红（静默跳过？）")
                return 1
            if not any("__self_test_unparsable_handler" in p for p in problems):
                print("[self-test] FAIL：unparsed 清单里没有 __self_test_unparsable_handler")
                for p in problems[:20]:
                    print(f"  {p}")
                return 1
            print(f"[self-test]   RED as required: --check exit={code}，unparsed 清单已包含注入的 handler")

        print("[self-test] 4b 注入：非白名单变量名的 JSON Map + 动态 insert 键：必须进 unparsed")
        r = checked("dynamic_map_key", source, snapshot, crate, tmpdir, source_label,
                    lambda text: (text + _APPENDED_DYNAMIC_MAP, 0))
        if r is not None:
            code, problems = r
            if code == 0:
                print("[self-test] FAIL：动态序列化键被静默丢弃（--check 仍为绿）")
                return 1
            if not any(p.startswith("unparsed 新增: __self_test_dynamic_map_handler:")
                       and "map.insert 的序列化键不是字面量" in p for p in problems):
                print("[self-test] FAIL：动态 Map insert 没有以 unparsed 形式进清单")
                for p in problems[:20]:
                    print(f"  {p}")
                return 1
            print(f"[self-test]   RED as required: --check exit={code}，动态键已计入 unparsed")

        print("[self-test] 4c 注入：SELECT 里加 SQL 字面量投影：--check 必须仍为绿")
        r = checked("literal_projection", source, snapshot, crate, tmpdir, source_label,
                    _inject_literal_projection)
        if r is not None:
            code, problems = r
            if code != 0:
                print("[self-test] FAIL：合法字面量投影被当成列漂移/unparsed（--check 变红）")
                for p in problems[:10]:
                    print(f"  {p}")
                return 1
            print("[self-test]   GREEN as required：字面量投影不改变字段清单")
        # 单元边界：字面量必须被忽略，同 SELECT 里的真列必须保留；动态投影仍 fail-loud。
        lit = parse_select("SELECT '__self_test_literal', xid, 1::int, TRUE FROM x_task")
        if lit.columns != ["xid"]:
            print(f"[self-test] FAIL：字面量投影未被忽略（列={lit.columns!r}）")
            return 1
        try:
            parse_select("SELECT {dynamic} FROM x_task")
        except SqlParseError:
            pass
        else:
            print("[self-test] FAIL：动态投影不再 fail-loud（字面量识别误伤）")
            return 1
        print("[self-test]   边界 OK：常量忽略、真列保留、动态投影仍 fail-loud")

        # t155：_literal_key 的 String::from("k") 分支曾被「首 token 必须是 str」
        # 的提前守卫挡成死代码，docstring 声明支持却恒返回 None。这里直接对该
        # 函数的 4 种字面量键形态做单元断言：分支若再退化，此步必 FAIL；同时
        # 断言动态键仍返回 None（才会进 unparsed），防止放宽守卫误把动态键洗白。
        print("[self-test] 4d 单元边界：_literal_key 的 4 种字面量键形态必须全识别")
        for expr, want in (
            ('"k"', "k"),
            ('"k".to_string()', "k"),
            ('"k".into()', "k"),
            ('String::from("k")', "k"),
        ):
            got = _literal_key(tokenize(expr))
            if got != want:
                print(f"[self-test] FAIL：_literal_key({expr}) = {got!r}，期望 {want!r}"
                      "（docstring 声明的形态未被识别）")
                return 1
        for expr in ('String::from(key)', 'name.to_string()', 'format!("k{}", n)'):
            got = _literal_key(tokenize(expr))
            if got is not None:
                print(f"[self-test] FAIL：动态键 {expr} 被误识别成字面量 {got!r}")
                return 1
        print("[self-test]   边界 OK：4 种字面量键全识别，动态键仍 fail-loud")

        # 4e：json!({...}) 里的动态键（[expr]: value）会改变响应键集合，
        # 旧实现只收「str token 后跟 ':'」，动态键既不入 serialized_keys
        # 也不进 unparsed，注入后 --check 仍绿，属于骗绿。
        print("[self-test] 4e 注入：json! 动态键：必须进 unparsed 且 --check 变红")
        r = checked("dynamic_json_key", source, snapshot, crate, tmpdir, source_label,
                    _inject_json_dynamic_key, injector_wants_path=True)
        if r is not None:
            code, problems = r
            if code == 0:
                print("[self-test] FAIL：json! 动态键被静默丢弃（--check 仍为绿）")
                return 1
            if not any("json! 序列化键不是字面量" in p for p in problems):
                print("[self-test] FAIL：json! 动态键没有以 unparsed 形式进清单")
                for p in problems[:20]:
                    print(f"  {p}")
                return 1
            print(f"[self-test]   RED as required: --check exit={code}，json! 动态键已计入 unparsed")

        print("[self-test] 5/9 注入 serde DTO 的 rename_all 改动：--check 必须变红")
        r = checked("dto_serde", source, snapshot, crate, tmpdir, source_label,
                    _inject_dto_rename, injector_wants_path=True)
        if r is not None:
            code, problems = r
            if code == 0:
                print("[self-test] FAIL：注入 DTO rename_all 后 --check 仍然为绿（DTO 键未计入清单？）")
                return 1
            print(f"[self-test]   RED as required: --check exit={code}")
            for p in problems[:3]:
                print(f"  {p}")

        print("[self-test] 6/9 注入 serde DTO 的 rename_all(serialize=...) 嵌套写法：--check 必须变红")
        r = checked("dto_serde_nested", source, snapshot, crate, tmpdir, source_label,
                    _inject_dto_rename_nested, injector_wants_path=True)
        if r is not None:
            code, problems = r
            if code == 0:
                print("[self-test] FAIL：注入 rename_all(serialize=...) 后 --check 仍然为绿"
                      "（嵌套形式的 serde 属性被静默忽略？）")
                return 1
            print(f"[self-test]   RED as required: --check exit={code}")
            for p in problems[:3]:
                print(f"  {p}")

        print("[self-test] 7/9 注入带 turbofish 逗号的 map 条目：必须被解析成键，不能报二元组")
        r = checked("turbofish_tuple", source, snapshot, crate, tmpdir, source_label,
                    lambda text: _inject_map_entry(text, _INJECT_TURBOFISH_KEY))
        if r is not None:
            code, problems = r
            if code == 0:
                print("[self-test] FAIL：注入 turbofish 条目后 --check 仍然为绿")
                return 1
            if any("二元组" in p for p in problems):
                print("[self-test] FAIL：turbofish 里的逗号被当成了元组分隔符")
                for p in problems[:20]:
                    print(f"  {p}")
                return 1
            if not any("__self_test_turbofish" in p for p in problems):
                print("[self-test] FAIL：注入的键没有出现在漂移清单里（被静默丢弃？）")
                for p in problems[:20]:
                    print(f"  {p}")
                return 1
            print(f"[self-test]   RED as required: --check exit={code}，turbofish 条目已计入清单")

        print("[self-test] 8/9 注入：内联 map 的 row 列来源换成常量（键不变）：--check 必须变红")
        r = checked("drop_row_source", source, snapshot, crate, tmpdir, source_label,
                    _inject_drop_row_source)
        if r is not None:
            code, problems = r
            if code == 0:
                print("[self-test] FAIL：去掉 row 列来源后 --check 仍然为绿（背书没有被度量？）")
                return 1
            print(f"[self-test]   RED as required: --check exit={code}")
            for p in problems[:3]:
                print(f"  {p}")

        print("[self-test] 9/9 注入：format! 的字符串常量多一列：--check 必须变红")
        r = checked("format_const", source, snapshot, crate, tmpdir, source_label,
                    _inject_format_const)
        if r is not None:
            code, problems = r
            if code == 0:
                print("[self-test] FAIL：改掉 const 后 --check 仍然为绿（format! 模板没被展开？）")
                return 1
            if not any("__self_test_col" in p for p in problems):
                print("[self-test] FAIL：注入的列没有出现在漂移清单里")
                for p in problems[:20]:
                    print(f"  {p}")
                return 1
            print(f"[self-test]   RED as required: --check exit={code}，const 展开的列已计入")

        print("[self-test] 9c 注入：RETURNING 投影多一列：--check 必须变红")
        r = checked("returning_column", source, snapshot, crate, tmpdir, source_label,
                    _inject_returning_column)
        if r is not None:
            code, problems = r
            if code == 0:
                print("[self-test] FAIL：改掉 RETURNING 后 --check 仍然为绿（返回列没被当成行来源？）")
                return 1
            if not any("__self_test_col" in p for p in problems):
                print("[self-test] FAIL：注入的 RETURNING 列没有出现在漂移清单里")
                for p in problems[:20]:
                    print(f"  {p}")
                return 1
            print(f"[self-test]   RED as required: --check exit={code}，RETURNING 列已计入")

        # t170/t182：集合运算后续分支的投影曾被忽略（改列后 --check 仍绿）。
        print("[self-test] 9d 注入：集合运算后续分支投影多一列：--check 必须变红")
        r = checked("union_branch_column", source, snapshot, crate, tmpdir, source_label,
                    _inject_union_branch_column)
        if r is not None:
            code, problems = r
            if code == 0:
                print("[self-test] FAIL：改掉集合运算后续分支投影后 --check 仍然为绿")
                return 1
            if not any("__self_test_union_col" in p for p in problems):
                print("[self-test] FAIL：集合运算后续分支注入的列没有出现在漂移清单里")
                for p in problems[:20]:
                    print(f"  {p}")
                return 1
            print(f"[self-test]   RED as required: --check exit={code}，集合运算后续分支列已计入")
        # t184：FROM (SELECT ...) 派生表内层投影曾被忽略（改别名/加列后仍绿）。
        print("[self-test] 9e 注入：派生表内层投影多一列：--check 必须变红")
        r = checked("derived_table_column", source, snapshot, crate, tmpdir, source_label,
                    _inject_derived_table_column)
        if r is not None:
            code, problems = r
            if code == 0:
                print("[self-test] FAIL：派生表内层投影加列后 --check 仍然为绿")
                return 1
            if not any("__self_test_inner_col" in p for p in problems):
                print("[self-test] FAIL：派生表内层注入的列没有出现在漂移清单里")
                for p in problems[:20]:
                    print(f"  {p}")
                return 1
            print(f"[self-test]   RED as required: --check exit={code}，派生表内层列已计入")
        # 集合运算分支解析失败曾被 `except SqlParseError: continue` 静默跳过：
        # 该分支的列整块消失，门禁仍绿。含 SELECT 的分支必须 fail-loud。
        print("[self-test] 9f 注入：集合运算分支的投影无法静态解析：必须 fail-loud")
        r = checked("set_op_branch_dynamic", source, snapshot, crate, tmpdir, source_label,
                    _inject_set_op_branch_dynamic_column)
        if r is not None:
            code, problems = r
            if code == 0:
                print("[self-test] FAIL：无法解析的集合运算分支被静默跳过（--check 仍为绿）")
                return 1
            if not any("__self_test_branch_col" in p for p in problems):
                print("[self-test] FAIL：漂移清单没有点名注入的分支列")
                for p in problems[:20]:
                    print(f"  {p}")
                return 1
            print(f"[self-test]   RED as required: --check exit={code}，分支列已 fail-loud")
        # t243：IN/EXISTS/标量子查询的投影此前整块不可见（旧实现只在 WHERE 段剥离
        # 子查询，SELECT/ON/HAVING 里的子查询列既不检查也不记录）。
        print("[self-test] 9g 注入：子查询投影多一列：--check 必须变红")
        r = checked("subquery_column", source, snapshot, crate, tmpdir, source_label,
                    _inject_subquery_column)
        if r is not None:
            code, problems = r
            if code == 0:
                print("[self-test] FAIL：子查询投影加列后 --check 仍然为绿")
                return 1
            if not any("__self_test_sub_col" in p for p in problems):
                print("[self-test] FAIL：子查询里注入的列没有出现在漂移清单里")
                for p in problems[:20]:
                    print(f"  {p}")
                return 1
            print(f"[self-test]   RED as required: --check exit={code}，子查询投影列已计入")
        # t253：from_row 里 row.get 的列名来自变量时曾被静默跳过（字段列来源
        # 消失但门禁仍绿）。
        print("[self-test] 9h 注入：from_row 列名改成变量：--check 必须变红")
        r = checked("from_row_column_variable", source, snapshot, crate, tmpdir, source_label,
                    _inject_from_row_column_variable, injector_wants_path=True)
        if r is not None:
            code, problems = r
            if code == 0:
                print("[self-test] FAIL：from_row 列名变量被静默跳过（--check 仍为绿）")
                return 1
            if not any("__self_test_col" in p for p in problems):
                print("[self-test] FAIL：漂移清单没有点名注入的列名变量")
                for p in problems[:20]:
                    print(f"  {p}")
                return 1
            print(f"[self-test]   RED as required: --check exit={code}，from_row 列名变量已 fail-loud")
        # t267：INSERT ... SELECT 的 SELECT 投影此前整块不可见（只看 RETURNING）。
        print("[self-test] 9i 注入：INSERT ... SELECT 投影多一列：--check 必须变红")
        r = checked("insert_select_column", source, snapshot, crate, tmpdir, source_label,
                    _inject_insert_select_column)
        if r is not None:
            code, problems = r
            if code == 0:
                print("[self-test] FAIL：INSERT ... SELECT 投影加列后 --check 仍然为绿")
                return 1
            if not any("__self_test_insert_col" in p for p in problems):
                print("[self-test] FAIL：插入源注入的列没有出现在漂移清单里")
                for p in problems[:20]:
                    print(f"  {p}")
                return 1
            print(f"[self-test]   RED as required: --check exit={code}，插入源投影列已计入")
        # 单元边界：顶层 UNION/EXCEPT/INTERSECT 各分支都要计入；CTE 括号内不得误拆。
        union_parsed = parse_select("SELECT a FROM t UNION ALL SELECT b, c FROM u")
        if union_parsed.columns != ["a", "b", "c"] or union_parsed.tables != ["t", "u"]:
            print(f"[self-test] FAIL：UNION 分支解析错误：{union_parsed}")
            return 1
        for op in ("EXCEPT", "INTERSECT"):
            op_parsed = parse_select(f"SELECT a FROM t {op} SELECT b FROM u")
            if op_parsed.columns != ["a", "b"] or op_parsed.tables != ["t", "u"]:
                print(f"[self-test] FAIL：{op} 分支解析错误：{op_parsed}")
                return 1
        cte_parsed = parse_select(
            "WITH x AS (SELECT a FROM t UNION ALL SELECT b FROM u) SELECT a FROM x"
        )
        if cte_parsed.columns != ["a"] or cte_parsed.tables != ["x"]:
            print(f"[self-test] FAIL：CTE 内 UNION 被误拆成外层分支：{cte_parsed}")
            return 1
        print("[self-test]   边界 OK：顶层集合运算分支全计入，CTE 内集合运算不误拆")
        # 分支解析失败：VALUES 分支（无投影列）允许跳过；含 SELECT 的分支必须抛错。
        values_parsed = parse_select("SELECT a FROM t UNION VALUES (1)")
        if values_parsed.columns != ["a"] or values_parsed.tables != ["t"]:
            print(f"[self-test] FAIL：VALUES 分支被误当成可解析投影：{values_parsed}")
            return 1
        try:
            parse_select("SELECT a FROM t UNION SELECT {cols} FROM u")
        except SqlParseError as exc:
            if "{cols}" not in str(exc):
                print(f"[self-test] FAIL：分支错误信息没有点名出错的投影：{exc}")
                return 1
        else:
            print("[self-test] FAIL：集合运算分支的动态投影被静默跳过（应 fail-loud）")
            return 1
        print("[self-test]   边界 OK：VALUES 分支跳过，含 SELECT 的坏分支 fail-loud")
        derived_parsed = parse_select(
            "SELECT x FROM (SELECT a FROM t JOIN (SELECT b FROM u) v ON true) s"
        )
        if sorted(derived_parsed.columns) != ["a", "b", "x"] \
                or sorted(derived_parsed.tables) != ["t", "u"]:
            print(f"[self-test] FAIL：派生表内层投影解析错误：{derived_parsed}")
            return 1
        print("[self-test]   边界 OK：嵌套派生表内层投影全计入，CTE 体仍不误拆")
        # 子查询投影并入本 handler，内层表按内层归属（不被记到外层表头上）。
        sub_parsed = parse_select("SELECT (SELECT xid FROM x_task) AS m FROM x_work")
        if sorted(sub_parsed.columns) != ["m", "xid"] \
                or sorted(sub_parsed.tables) != ["x_task", "x_work"]:
            print(f"[self-test] FAIL：子查询投影解析错误：{sub_parsed}")
            return 1
        print("[self-test]   边界 OK：子查询投影并入，内层表独立归属")
        # row.get(idx)：唯一投影时按顺序映射，多条不同投影时 fail-loud。
        positional_scope = Scope(
            name="__self_test_positional",
            body=tokenize(
                'let row = client.query_one("SELECT COUNT(*)::bigint FROM x_task", &[]).await?;'
                " let n: i64 = row.get(0);"))
        pos_inv, pos_problems = inventory_scope(positional_scope, {}, {})
        if pos_problems or pos_inv.row_columns != {"count"}:
            print(f"[self-test] FAIL：row.get(0) 未按唯一投影映射："
                  f"problems={sorted(pos_problems)} cols={sorted(pos_inv.row_columns)}")
            return 1
        ambiguous_scope = Scope(
            name="__self_test_positional_ambiguous",
            body=tokenize(
                'let row = client.query_one("SELECT COUNT(*) FROM x_task", &[]).await?;'
                ' let other = client.query_one("SELECT xid FROM x_work", &[]).await?;'
                " let n = r2.get(0);"))
        _, amb_problems = inventory_scope(ambiguous_scope, {}, {})
        if not any("无法对应唯一投影列" in p for p in amb_problems):
            print(f"[self-test] FAIL：多条不同投影下 row.get(0) 未 fail-loud：{sorted(amb_problems)}")
            return 1
        print("[self-test]   边界 OK：位置索引按唯一投影映射，多投影时 fail-loud")
        # INSERT ... SELECT：投影列进 select_columns（行来源），同时记 consumed
        # （由 INSERT 消费，不算 unused）；$N 绑定值不当作列名。
        ins_inv, ins_problems = inventory_scope(
            Scope(
                name="__self_test_insert_select",
                body=tokenize(
                    'client.execute("INSERT INTO x_task (id) SELECT xid, $1 FROM '
                    'x_work WHERE person = $2", &[]).await?;')),
            {},
            {},
        )
        if ins_problems or ins_inv.select_columns != {"xid"} \
                or ins_inv.select_tables != {"x_work"} \
                or ins_inv.consumed_keys != {"id"}:
            print(f"[self-test] FAIL：INSERT ... SELECT 解析错误："
                  f"problems={sorted(ins_problems)} cols={sorted(ins_inv.select_columns)} "
                  f"tables={sorted(ins_inv.select_tables)} consumed={sorted(ins_inv.consumed_keys)}")
            return 1
        print("[self-test]   边界 OK：INSERT ... SELECT 投影计入且标记为 consumed")

        print("[self-test] 9b 边界：投影占位不可静态确定时 fail-loud，FROM 之后才允许中性替换")
        toks = tokenize('let sql = format!("SELECT {} FROM t WHERE id = {}", COLS, w);')
        str_idx = next(i for i, t in enumerate(toks) if t.kind == "str")
        got = _resolve_format_sql(toks, str_idx, {"COLS": "a, b"})
        if got != "SELECT a, b FROM t WHERE id = $1":
            print(f"[self-test] FAIL：FROM 之后的表达式实参应做中性替换，实际 {got!r}")
            return 1
        toks = tokenize('let sql = format!("SELECT {COLS} FROM t WHERE id = {}", w);')
        str_idx = next(i for i, t in enumerate(toks) if t.kind == "str")
        got = _resolve_format_sql(toks, str_idx, {"COLS": "a, b"})
        if got != "SELECT a, b FROM t WHERE id = $1":
            print(f"[self-test] FAIL：隐式捕获的常量应被展开，实际 {got!r}")
            return 1
        toks = tokenize('let sql = format!("SELECT {} FROM t", w);')
        str_idx = next(i for i, t in enumerate(toks) if t.kind == "str")
        resolved = _resolve_format_sql(toks, str_idx, {})
        if resolved != "SELECT $1 FROM t":
            print(f"[self-test] FAIL：投影未知占位应中性替换成 $1，实际 {resolved!r}")
            return 1
        try:
            parse_select(resolved)
        except SqlParseError:
            pass
        else:
            print("[self-test] FAIL：投影里的未知占位被静默展开（应 fail-loud）")
            return 1
        print("[self-test]   boundary OK：投影 fail-loud，非投影中性替换")

        # t219：format! 投影里的占位无法静态确定，但投影项带显式 AS 别名时
        # 输出列名就是别名（与表达式无关）⇒ 可解析；没有别名仍 fail-loud。
        print("[self-test] 4f 边界：format! 投影占位带 AS 别名可解析，无别名仍 fail-loud")
        inv, problems = inventory_scope(
            Scope(
                name="__self_test_format_alias",
                body=tokenize(
                    'let sql = format!("SELECT {col} AS value, COUNT(*) AS cnt '
                    'FROM {table} WHERE {col} IS NOT NULL");'
                ),
            ),
            {},
            {},
        )
        if problems:
            print(f"[self-test] FAIL：带别名的投影占位仍被判无法解析：{sorted(problems)}")
            return 1
        if inv.select_columns != {"value", "cnt"}:
            print(f"[self-test] FAIL：别名列集合错误：{sorted(inv.select_columns)}")
            return 1
        inv, problems = inventory_scope(
            Scope(
                name="__self_test_format_no_alias",
                body=tokenize('let sql = format!("SELECT {cols} FROM x_task");'),
            ),
            {},
            {},
        )
        if not any("dynamic SELECT projection" in p for p in problems):
            print("[self-test] FAIL：无别名的动态投影不再 fail-loud")
            return 1
        print("[self-test]   boundary OK：别名投影可解析，无别名仍 fail-loud")

        # 元数据短路（多快照场景）：快照 source/crate/schema_version 配错说明
        # 比较的不是同一对象，必须只报元数据问题并 fail-loud，不能刷屏数百条
        # 无意义的 handler/unparsed DRIFT 把真正根因淹没。这里端到端造一份
        # source 被改错的快照，直接跑 run_check 验证短路行为。
        print("[self-test] 10 元数据短路：快照 source 配错时 --check 必须变红且只报元数据")
        wrong_meta = json.loads(snapshot.read_text(encoding="utf-8"))
        wrong_meta["source"] = "__self_test_wrong_source__"
        wrong_snapshot = tmpdir / "wrong_meta.snapshot.json"
        wrong_snapshot.write_text(
            json.dumps(wrong_meta, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
            encoding="utf-8",
        )
        meta_code, meta_problems, _ = run_check(
            source, wrong_snapshot, crate, source_label=source_label, warn_unparsed=False
        )
        if meta_code == 0:
            print("[self-test] FAIL：快照元数据配错后 --check 仍为绿")
            return 1
        if not meta_problems or not all(p.startswith("元数据") for p in meta_problems):
            print(f"[self-test] FAIL：元数据错配没有短路到只报元数据，实际 {meta_problems[:5]}")
            return 1
        if len(meta_problems) > 3:
            print(
                f"[self-test] FAIL：元数据错配仍刷屏 {len(meta_problems)} 条漂移"
                "（应短路只报少量元数据问题）"
            )
            return 1
        print(
            f"[self-test]   RED as required: --check exit={meta_code}，"
            f"只报 {len(meta_problems)} 条元数据问题"
        )

        # --write 的 --crate / --source 一致性：错配必须在写快照前 fail-loud，
        # 不能静默产出「crate=A 但 source=B」的自相矛盾快照。
        print("[self-test] 11 --write 参数错配：--crate 与 --source 不一致时必须拒绝写出")
        inferred = _inferred_crate(source)
        if inferred is not None:
            wrong_crate = inferred + "__self_test_mismatch__"
            bad_out = tmpdir / "should_not_be_written.json"
            write_code = run_write(source, bad_out, wrong_crate)
            if write_code == 0:
                print("[self-test] FAIL：--crate/--source 错配后 --write 仍成功")
                return 1
            if bad_out.exists():
                print("[self-test] FAIL：--crate/--source 错配仍写出了快照文件")
                return 1
            print(f"[self-test]   RED as required: --write exit={write_code}，未写出文件")
            # 一致参数的 --write 必须正常成功（避免校验误伤合法调用）。
            good_out = tmpdir / "should_be_written.json"
            good_code = run_write(source, good_out, inferred)
            if good_code != 0 or not good_out.exists():
                print("[self-test] FAIL：--crate/--source 一致时 --write 被误伤")
                return 1
            print("[self-test]   GREEN as required: 一致参数 --write exit=0，快照已写出")
        else:
            print("[self-test] SKIP：--write 参数错配 —— source 不在 crates/<crate>/src 结构下")

        # summary 派生指标：手改快照 summary 让它"好看"但 handler 列表不变，
        # 门禁必须发现（否则指标可被静默篡改骗绿）。
        print("[self-test] 12 篡改 summary 指标：--check 必须变红且点名被改的 key")
        bad_sum = json.loads(snapshot.read_text(encoding="utf-8"))
        sum_keys = bad_sum.get("summary", {})
        tampered_key = next(
            (k for k in ("unbacked_keys", "unused_columns", "unparsed") if k in sum_keys),
            None,
        )
        if tampered_key is not None:
            # 改成必然不同于当前值的数（当前计数 >= 0，取 0 若已是 0 则取 1）。
            cur = sum_keys[tampered_key]
            sum_keys[tampered_key] = 1 if cur == 0 else 0
            bad_sum_snapshot = tmpdir / "bad_summary.snapshot.json"
            bad_sum_snapshot.write_text(
                json.dumps(bad_sum, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
                encoding="utf-8",
            )
            sum_code, sum_problems, _ = run_check(
                source, bad_sum_snapshot, crate, source_label=source_label, warn_unparsed=False
            )
            if sum_code == 0:
                print("[self-test] FAIL：篡改 summary 指标后 --check 仍为绿")
                return 1
            if not any(p.startswith(f"summary {tampered_key}") for p in sum_problems):
                print(f"[self-test] FAIL：漂移清单未点名 summary {tampered_key}：{sum_problems[:5]}")
                return 1
            print(f"[self-test]   RED as required: --check exit={sum_code}，点名 summary {tampered_key}")
        else:
            print("[self-test] SKIP：篡改 summary —— 快照无 unbacked_keys/unused_columns/unparsed 指标")

        # summary 键集对称比对：从快照里整块删掉一个指标 key（让难看的计数
        # 消失）也是篡改。t109 的比对只取两边共有 key 交集，删掉 key 后它
        # 不在交集里就被跳过、门禁被骗绿（本地复现 compare 返回 0）。这里
        # 端到端造一份缺 key 的快照，要求 --check 变红且点名缺失的 key。
        print("[self-test] 13 删除 summary 整个 key：--check 必须变红且点名缺失 key")
        key_sum = json.loads(snapshot.read_text(encoding="utf-8"))
        sum_keys = key_sum.get("summary", {})
        drop_key = next(
            (k for k in ("unbacked_keys", "unused_columns", "unparsed") if k in sum_keys),
            None,
        )
        if drop_key is not None:
            removed = sum_keys.pop(drop_key)
            key_snapshot = tmpdir / "missing_summary_key.snapshot.json"
            key_snapshot.write_text(
                json.dumps(key_sum, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
                encoding="utf-8",
            )
            key_code, key_problems, _ = run_check(
                source, key_snapshot, crate, source_label=source_label, warn_unparsed=False
            )
            if key_code == 0:
                print("[self-test] FAIL：删除 summary key 后 --check 仍为绿")
                return 1
            if not any(f"summary 快照缺失 key: {drop_key}" in p for p in key_problems):
                print(f"[self-test] FAIL：漂移清单未点名缺失的 summary key {drop_key}：{key_problems[:5]}")
                return 1
            print(
                f"[self-test]   RED as required: --check exit={key_code}，"
                f"点名缺失 key {drop_key}（原值 {removed}）"
            )
        else:
            print("[self-test] SKIP：删除 summary key —— 快照无可删的指标 key")

        # t219：豁免是人工注解，必须仍对应一个当前候选；失效豁免不能让门禁骗绿。
        print("[self-test] 14 失效豁免：exemptions 的 scope 不再是候选时 --check 必须变红")
        ex_snapshot = json.loads(snapshot.read_text(encoding="utf-8"))
        ex_snapshot.setdefault("exemptions", {})["__self_test_stale_exemption__"] = (
            "自检：该 scope 不是 unparsed 候选"
        )
        ex_path = tmpdir / "stale_exemption.snapshot.json"
        ex_path.write_text(
            json.dumps(ex_snapshot, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
            encoding="utf-8",
        )
        ex_code, ex_problems, _ = run_check(
            source, ex_path, crate, source_label=source_label, warn_unparsed=False
        )
        if ex_code == 0:
            print("[self-test] FAIL：失效豁免没有让 --check 变红")
            return 1
        if not any("__self_test_stale_exemption__" in p for p in ex_problems):
            print(f"[self-test] FAIL：漂移清单没有点名失效豁免：{ex_problems[:5]}")
            return 1
        print(f"[self-test]   RED as required: --check exit={ex_code}，点名失效豁免")

    # t885：函数体里构造的 DTO 字面量也必须计键（旧口径只在有 SELECT/RETURNING 时计）。
    print("[self-test] 9j 注入：无 SELECT 的 DTO 字面量 handler：必须被计入且 --check 变红")
    r = checked("dto_literal_without_select", source, snapshot, crate, tmpdir, source_label,
                _inject_dto_literal_without_select)
    if r is not None:
        code, problems = r
        if code == 0:
            print("[self-test] FAIL：DTO 字面量构造被漏计（--check 仍为绿）")
            return 1
        if not any("__self_test_dto_literal_handler" in p for p in problems):
            print("[self-test] FAIL：漂移清单没有点名注入的 handler")
            for p in problems[:20]:
                print(f"  {p}")
            return 1
        print(f"[self-test]   RED as required: --check exit={code}，DTO 字面量已计键")

    # t952：返回 Result<Value, AppError> 的 handler 同样是响应生产者。
    print("[self-test] 9k 注入：Value 返回值的 DTO 字面量 handler：必须计入序列化键")
    r = checked("dto_literal_value_return", source, snapshot, crate, tmpdir, source_label,
                _inject_dto_literal_value_return)
    if r is not None:
        code, problems = r
        if code == 0:
            print("[self-test] FAIL：Value 返回值的 DTO 字面量被漏计（--check 仍为绿）")
            return 1
        if (not any("__self_test_dto_literal_value_handler" in p for p in problems)
                or not any(re.match(r"summary (serialized_keys|unbacked_keys|handlers_with_serialized_keys):", p) for p in problems)):
            print("[self-test] FAIL：漂移清单没有点名注入 handler 与 serialized_keys 汇总变化")
            for p in problems[:20]:
                print(f"  {p}")
            return 1
        print(f"[self-test]   RED as required: --check exit={code}，Value 返回值 DTO 键已计")

    print("[self-test] PASS：基线绿，已执行的注入步骤（SELECT 列 / 序列化键 / 不可解析 handler / "
           "非白名单 Map 动态 insert 键 / json! 动态键 / "
           "SQL 字面量投影（须保持绿）/ "
           "DTO rename_all / rename_all(serialize=...) / turbofish 条目 / 丢 row 列来源 / "
            "format! 常量列 / RETURNING 列 / 集合运算后续分支列 / 集合运算分支 fail-loud / "
            "派生表内层投影列 / 子查询投影列 / from_row 列名变量 / 位置索引映射 / "
            "INSERT ... SELECT 投影 / "
           "format! 别名投影边界 / 元数据短路 / --write 参数错配 / summary 指标篡改 / "
           "失效豁免 / Value 返回值 DTO 字面量）"
          "除字面量投影外均让门禁变红；summary 键集对称比对（删整个 key 也必须红）；"
          "无对应结构的步骤按能力门控 SKIP；投影占位边界仍 fail-loud")
    return 0

def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="字段清单快照：handler SELECT 列 vs 序列化键（--check 漂移即失败）"
    )
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true", help="与快照比对，漂移则 exit 1")
    mode.add_argument("--write", action="store_true", help="更新快照")
    mode.add_argument("--self-test", action="store_true", help="自检：注入改动后 --check 必须失败")
    parser.add_argument("--source", type=Path, default=None,
                        help="Rust 源文件或源码目录（默认 crate 的 src 目录）")
    parser.add_argument("--snapshot", type=Path, default=None, help="快照 JSON")
    parser.add_argument("--crate", default=DEFAULT_CRATE, help="crate 名（写入快照元数据）")
    args = parser.parse_args(argv)

    # --crate 同时决定默认的 source/snapshot（多快照场景：cms / mcp 各有独立快照）；
    # 显式传 --source/--snapshot 时以显式值为准（CI 就是这种用法）。
    source = args.source
    if source is None:
        source = (DEFAULT_SOURCE if args.crate == DEFAULT_CRATE
                  else BACKEND_ROOT / "crates" / args.crate / "src")
    snapshot = args.snapshot
    if snapshot is None:
        if args.crate == DEFAULT_CRATE:
            snapshot = DEFAULT_SNAPSHOT
        else:
            candidate = SCRIPT_DIR / f"field_inventory.{args.crate}.snapshot.json"
            snapshot = (candidate if candidate.exists()
                        else BACKEND_ROOT / f"field_inventory.{args.crate}.snapshot.json")

    try:
        if args.write:
            return run_write(source, snapshot, args.crate)
        if args.self_test:
            return run_self_test(source, snapshot, args.crate)
        code, _, _ = run_check(source, snapshot, args.crate)
        return code
    except (OSError, ScanError, SqlParseError) as exc:
        print(f"field-inventory: ERROR {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
