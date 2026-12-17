#!/usr/bin/env python3
# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""R7 只读挂写方法交叉验证：对 write_routes_readonly_on_writemethod.tsv 中
R7 桶的全部 handler 提取函数体，剥离注释/字符串后检查写 SQL 关键字
（INSERT/UPDATE/DELETE + sea_orm ORM 写）。输出疑似含写但被尺子判只读的候选，
供人工复核。这是对尺子 writeEvidence 的独立交叉验证（简化判据）。

基线同步与噪音口径：
  * 已删 crate 的行自动排除：核心 OA 裁剪后磁盘上可能残留空的 src/tests 目录
    （git 不跟踪空目录），crate 是否存活按「有 Cargo.toml 或 src 下任意 .rs」判断；
    基线里属于已删 crate 的行已同步剔除，脚本仍保留自动排除作为兜底。
  * 未提取函数体分两类并打印原因：同名碰撞（全仓多处同名，宁缺勿滥）与
    过期基线（路由与 handler 均已不在现存源码中）；不再当隐形噪音。

`--self-test` 在当前源码的临时副本里注入一条写 SQL，必须点名对应路由；
还原后必须复绿：证明「候选为 0」不是判据失效。
"""
import re
import shutil
import sys
import tempfile
from pathlib import Path

BACKEND = Path(__file__).resolve().parents[1]
CRATES = BACKEND / "crates"
ARTIFACT = BACKEND / "docs/audits/artifacts/write_routes_readonly_on_writemethod.tsv"

WRITE_RE = re.compile(
    r"\b(INSERT\s+INTO|DELETE\s+FROM|UPDATE\s+(?:\\?[\"`]?[A-Za-z_]\w*|\{))",
    re.IGNORECASE,
)
ENTITY_WRITE_RE = re.compile(
    r"\bEntity::(insert|insert_many|update_many|delete_many|delete_by_id)\s*\("
)
ACTIVE_MODEL_RE = re.compile(
    r"let\s+(?:mut\s+)?([a-z_]\w*)\s*:\s*(?:[\w:]+::)?ActiveModel\s*="
)


def strip_rust(src: str) -> str:
    out = []
    i, n = 0, len(src)
    while i < n:
        c = src[i]
        if c == "/" and i + 1 < n and src[i + 1] == "/":
            while i < n and src[i] != "\n":
                i += 1
        elif c == "/" and i + 1 < n and src[i + 1] == "*":
            i += 2
            while i + 1 < n and not (src[i] == "*" and src[i + 1] == "/"):
                i += 1
            i += 1
        elif c == '"':
            out.append(c)
            i += 1
            while i < n:
                out.append(src[i])
                if src[i] == "\\":
                    i += 1
                    if i < n:
                        out.append(src[i])
                        i += 1
                    continue
                if src[i] == '"':
                    i += 1
                    break
                i += 1
        elif c == "'":
            out.append(c)
            i += 1
            while i < n:
                out.append(src[i])
                if src[i] == "\\":
                    i += 1
                    if i < n:
                        out.append(src[i])
                        i += 1
                    continue
                if src[i] == "'":
                    i += 1
                    break
                i += 1
        else:
            out.append(c)
        i += 1
    return "".join(out)


def find_fn_body(text: str, name: str) -> str | None:
    needle = f"fn {name}("
    pos = 0
    while True:
        rel = text.find(needle, pos)
        if rel < 0:
            return None
        # 边界：fn 前不能是标识符字符
        if rel > 0 and (text[rel - 1].isalnum() or text[rel - 1] in "_:"):
            pos = rel + len(needle)
            continue
        start = rel + len(needle)  # '(' 之后
        depth = 1
        i = start
        in_str = in_char = esc = False
        while i < len(text) and depth > 0:
            c = text[i]
            if in_str:
                if esc:
                    esc = False
                elif c == "\\":
                    esc = True
                elif c == '"':
                    in_str = False
            elif in_char:
                if esc:
                    esc = False
                elif c == "\\":
                    esc = True
                elif c == "'":
                    in_char = False
            else:
                if c == '"':
                    in_str = True
                elif c == "'":
                    in_char = True
                elif c == "(":
                    depth += 1
                elif c == ")":
                    depth -= 1
                elif c == "/" and i + 1 < len(text) and text[i + 1] == "/":
                    while i < len(text) and text[i] != "\n":
                        i += 1
                elif c == "/" and i + 1 < len(text) and text[i + 1] == "*":
                    i += 2
                    while i + 1 < len(text) and not (text[i] == "*" and text[i + 1] == "/"):
                        i += 1
            i += 1
        if depth != 0:
            pos = rel + len(needle)
            continue
        # 参数结束，找 '{'
        j = i
        while j < len(text):
            c = text[j]
            if c == "/" and j + 1 < len(text) and text[j + 1] == "/":
                while j < len(text) and text[j] != "\n":
                    j += 1
            elif c == "/" and j + 1 < len(text) and text[j + 1] == "*":
                j += 2
                while j + 1 < len(text) and not (text[j] == "*" and text[j + 1] == "/"):
                    j += 1
            elif c == "{":
                break
            elif c == "}":
                pos = rel + len(needle)
                break
            j += 1
        if j >= len(text) or text[j] != "{":
            pos = rel + len(needle)
            continue
        # 括号配平提取 body
        depth = 0
        k = j
        in_str = in_char = esc = False
        while k < len(text):
            c = text[k]
            if in_str:
                if esc:
                    esc = False
                elif c == "\\":
                    esc = True
                elif c == '"':
                    in_str = False
            elif in_char:
                if esc:
                    esc = False
                elif c == "\\":
                    esc = True
                elif c == "'":
                    in_char = False
            else:
                if c == '"':
                    in_str = True
                elif c == "'":
                    in_char = True
                elif c == "{":
                    depth += 1
                elif c == "}":
                    depth -= 1
                    if depth == 0:
                        return text[rel : k + 1]
                elif c == "/" and k + 1 < len(text) and text[k + 1] == "/":
                    while k < len(text) and text[k] != "\n":
                        k += 1
                elif c == "/" and k + 1 < len(text) and text[k + 1] == "*":
                    k += 2
                    while k + 1 < len(text) and not (text[k] == "*" and text[k + 1] == "/"):
                        k += 1
            k += 1
        pos = rel + len(needle)


def crate_files(crate: str, crates: Path = CRATES):
    src = crates / crate / "src"
    if not src.is_dir():
        return
    for p in sorted(src.rglob("*.rs")):
        yield p


_ALIVE_CACHE: dict[tuple[str, str], bool] = {}


def crate_is_alive(crate: str, crates: Path = CRATES) -> bool:
    """crate 是否仍有源码（Cargo.toml 或 src 下任意 .rs）。

    核心 OA 裁剪会删掉非 OA crate 的源码，但磁盘上可能残留空的 src/tests 目录
    （git 不跟踪空目录）。只按目录存在性判断会把已删 crate 当成活的，继续拿
    不存在的代码做交叉验证，甚至让跨 crate 同名回退张冠李戴。
    """
    key = (str(crates), crate)
    if key not in _ALIVE_CACHE:
        base = crates / crate
        src = base / "src"
        _ALIVE_CACHE[key] = (base / "Cargo.toml").is_file() or (
            src.is_dir() and any(src.rglob("*.rs"))
        )
    return _ALIVE_CACHE[key]


def route_exists(crate: str, path: str, crates: Path = CRATES) -> bool:
    """路由是否仍出现在 crate 源码里（部署前缀 /api 不计，参数取静态前缀）。"""
    norm = path[4:] if path.startswith("/api") else path
    prefix = norm.split("{")[0].rstrip("/")
    if not prefix:
        return False
    for p in crate_files(crate, crates):
        if prefix in p.read_text(encoding="utf-8", errors="replace"):
            return True
    return False


def all_fn_bodies(name: str, crates: Path = CRATES):
    """全仓扫描同名 fn，返回 [(crate, body), ...]（按 crate 排序）。

    与尺子缺陷 30 对齐：R7 表里的 handler 可能是跨 crate 委托
    （如 organization_assemble_authentication 的 `auth::sso::*`），
    在路由所在 crate 内没有字面函数体。回退到全仓查找，但只接受
    **唯一同名命中**，避免同名碰撞导致用错函数体。
    """
    hits = []
    for crate_dir in sorted(crates.iterdir()):
        if not crate_dir.is_dir():
            continue
        src = crate_dir / "src"
        if not src.is_dir():
            continue
        for p in sorted(src.rglob("*.rs")):
            b = find_fn_body(p.read_text(encoding="utf-8", errors="replace"), name)
            if b:
                hits.append((crate_dir.name, b))
    return hits


def has_write(body: str) -> bool:
    code = strip_rust(body)
    if WRITE_RE.search(code):
        return True
    if ENTITY_WRITE_RE.search(code):
        return True
    for m in ACTIVE_MODEL_RE.finditer(code):
        var = m.group(1)
        pat = re.compile(rf"\b{var}\.(insert|update|delete|save)\s*\(")
        if pat.search(code):
            return True
    return False


def scan(artifact: Path = ARTIFACT, crates: Path = CRATES) -> dict:
    """扫描一遍 R7 基线：排除已删 crate，提取 handler 函数体并找只读挂写。"""
    rows = []
    with open(artifact, encoding="utf-8") as f:
        for line in f:
            parts = line.rstrip("\n").split("\t")
            if len(parts) == 5 and parts[4] == "R7":
                rows.append(parts)

    stale = [r for r in rows if not crate_is_alive(r[0], crates)]
    rows = [r for r in rows if crate_is_alive(r[0], crates)]

    candidates = []
    checked = 0
    cross_crate = 0
    unresolved = []
    cache = {}
    for crate, method, path, handler, _bucket in rows:
        if (crate, handler) not in cache:
            body = None
            hits = []
            for p in crate_files(crate, crates):
                txt = p.read_text(encoding="utf-8", errors="replace")
                b = find_fn_body(txt, handler)
                if b:
                    body = b
                    break
            if body is None:
                # 尺子缺陷 30 对齐：跨 crate 委托 handler 在路由 crate 内无函数体，
                # 全仓回退找唯一同名命中（同名碰撞时宁缺勿滥，记入 unresolved）。
                hits = all_fn_bodies(handler, crates)
                if len(hits) == 1:
                    body = hits[0][1]
                    cross_crate += 1
            cache[(crate, handler, "hits")] = hits
            cache[(crate, handler)] = body
        body = cache[(crate, handler)]
        if body is None:
            hits = cache.get((crate, handler, "hits"), [])
            if len(hits) > 1:
                reason = f"同名碰撞（全仓 {len(hits)} 处: {','.join(c for c, _ in hits)}）"
            elif route_exists(crate, path, crates):
                reason = "路由存在但 handler 非同名函数（闭包/别名/跨 crate 委托）"
            else:
                reason = "过期基线：路由与 handler 均已不在现存源码中"
            unresolved.append((crate, method, path, handler, reason))
            continue
        checked += 1
        if has_write(body):
            candidates.append((crate, method, path, handler))
    return {
        "total": len(rows) + len(stale),
        "alive": len(rows),
        "stale": stale,
        "checked": checked,
        "cross_crate": cross_crate,
        "unresolved": unresolved,
        "candidates": candidates,
    }


def report(stats: dict) -> None:
    stale = stats["stale"]
    unresolved = stats["unresolved"]
    candidates = stats["candidates"]
    print(
        f"R7 只读挂写交叉验证：{stats['total']} 条"
        f"（已删 crate {len(stale)} 条已排除，参与 {stats['alive']} 条），"
        f"成功提取 {stats['checked']} 条函数体"
        f"（其中跨 crate 回退 {stats['cross_crate']} 条）"
    )
    if stale:
        stale_crates = sorted({r[0] for r in stale})
        print(
            f"已删 crate 排除 {len(stale)} 条，涉及 {len(stale_crates)} 个 crate："
            + ", ".join(stale_crates)
        )
    if unresolved:
        print(f"未提取 {len(unresolved)} 条（现存 crate）：")
        for u in unresolved:
            print("\t".join(u))
        by_reason: dict[str, int] = {}
        for *_, reason in unresolved:
            key = reason.split("（")[0]
            by_reason[key] = by_reason.get(key, 0) + 1
        print(
            "未提取分类统计："
            + "；".join(f"{k} {v} 条" for k, v in sorted(by_reason.items()))
        )
    if candidates:
        # 门禁判据（check-warnings.mjs）：输出含「疑似含写候选」即失败。
        print(f"疑似含写候选 {len(candidates)} 条（门禁失败）：")
        for c in candidates:
            print("\t".join(c))
    else:
        print("通过：0 条疑似含写")


INJECT_NEEDLE = (
    "pub async fn cache_receive(Json(body): Json<Value>) "
    "-> Result<Json<ActionResult<Value>>, AppError> {"
)
INJECT_LINE = '\n    let _ = sqlx::query("UPDATE x_probe SET a = 1");'


def self_test() -> int:
    """注入自检：在临时副本的真实只读路由里挂一条写 SQL，必须被点名；还原后复绿。"""
    tmp = Path(tempfile.mkdtemp(prefix="r7_cross_check_selftest_"))
    checks: list[tuple[bool, str]] = []
    try:
        crates = tmp / "crates"
        shutil.copytree(CRATES / "base", crates / "base")
        artifact = tmp / "baseline.tsv"
        artifact.write_text(
            "crate\tmethod\tpath\thandler\tbucket\n"
            "base\tPOST\t/api/base/cache\tcache_receive\tR7\n",
            encoding="utf-8",
        )
        clean = scan(artifact, crates)
        checks.append(
            (
                not clean["candidates"] and not clean["unresolved"],
                "未注入时 0 候选、0 未提取",
            )
        )
        target = crates / "base" / "src" / "lib.rs"
        original = target.read_text(encoding="utf-8")
        injected = original.replace(INJECT_NEEDLE, INJECT_NEEDLE + INJECT_LINE, 1)
        checks.append((injected != original, "注入点存在"))
        target.write_text(injected, encoding="utf-8")
        dirty = scan(artifact, crates)
        named = [c for c in dirty["candidates"] if c[3] == "cache_receive"]
        checks.append(
            (
                bool(named),
                "注入 UPDATE 后候选点名 base POST /api/base/cache cache_receive",
            )
        )
        target.write_text(original, encoding="utf-8")
        restored = scan(artifact, crates)
        checks.append((not restored["candidates"], "还原后复绿"))
    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    ok = True
    for passed, label in checks:
        print(("  PASS " if passed else "  FAIL ") + label)
        ok = ok and passed
    return 0 if ok else 1


def main() -> int:
    if "--self-test" in sys.argv[1:]:
        return self_test()
    stats = scan()
    report(stats)
    return 1 if stats["candidates"] else 0


if __name__ == "__main__":
    sys.exit(main())
