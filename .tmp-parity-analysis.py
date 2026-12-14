import re, pathlib
from collections import Counter

root = pathlib.Path(r"D:\WORKSPACE\fakeToys")
bt = (root / "oa4rust/backend/crates/parity/src/behavior_tests.rs").read_text(encoding="utf-8")
blocks = re.findall(r"parity_test!\((.*?)\);", bt, re.S)

def sfield(block, key):
    m = re.search(rf'\b{key}:\s*"([^"]*)"', block)
    return m.group(1) if m else None

def ifield(block, key):
    m = re.search(rf'\b{key}:\s*([A-Za-z_][A-Za-z0-9_]*)', block)
    return m.group(1) if m else None

entries = []
for b in blocks:
    entries.append({
        "crate": ifield(b, "crate"),
        "route": sfield(b, "route"),
        "method": ifield(b, "method"),
        "handler": ifield(b, "handler"),
        "test_name": ifield(b, "test_name"),
        "behavior": sfield(b, "behavior"),
    })

print("total spec blocks:", len(entries))
print("behavior counts:", dict(Counter(e["behavior"] for e in entries)))

gen = (root / "oa4rust/backend/crates/parity/src/generated_tests.rs").read_text(encoding="utf-8")
funcs = re.findall(r"async fn (parity__\w+?)(?:_\d+)?\(\) \{(.*?)\n    \}", gen, re.S)
print("generated fn blocks found:", len(funcs))

scan = []
for name, body in funcs:
    m_uri = re.search(r'\.uri\("([^"]*)"\)', body)
    m_meth = re.search(r"Method::(\w+)", body)
    if m_uri and m_meth:
        scan.append((m_uri.group(1), m_meth.group(1).upper(), name))

scan_uris = Counter((u, m) for u, m, _ in scan)

def variants(route):
    r = route.split("?")[0]
    out = {r}
    out.add(re.sub(r"/\d+(?=/|$)", "/test-id", r))
    return out

hits = 0
misses = []
for e in entries:
    matched = None
    for v in variants(e["route"]):
        key = (v, e["method"].upper())
        if key in scan_uris:
            matched = (v, scan_uris[key]); break
    if matched:
        hits += 1
    else:
        misses.append((e["crate"], e["route"], e["method"], e["handler"], e["behavior"]))

print("spec matched by uri+method (digit normalized):", hits, "/", len(entries))
print("--- MISSES (uri+method) ---")
for m in misses:
    print("  ", m)

gen_crate_handler = Counter()
for u, meth, name in scan:
    m = re.match(r"parity__(\w+?)__(\w+)$", name)
    if m:
        gen_crate_handler[(m.group(1), m.group(2))] += 1
hits2 = 0
misses2 = []
for e in entries:
    key = (e["crate"], e["handler"])
    if key in gen_crate_handler:
        hits2 += 1
    else:
        misses2.append((e["crate"], e["handler"], e["route"]))
print("spec matched by (crate,handler):", hits2, "/", len(entries))
print("--- MISSES (crate+handler) ---")
for m in misses2:
    print("  ", m)
