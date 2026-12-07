#!/usr/bin/env python3
# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""O14 生成物清单审计后的补充门禁：其余 Python 生成器的产物漂移检查。

覆盖对象（与 check_openapi_up_to_date.py / check_generated_tests_up_to_date.py
不重叠）：
  - scripts/gen_mcp_tools.py → crates/mcp_server/src/generated_routes.rs
  - scripts/generate_parity_tests.py → crates/parity/src/generated_tests.rs
    （输入 docs/audits/o2server-parity-report.json 已随本门禁一并入库）

判据：快照 → 就地重生成 → 逐字节比对（仅归一化 CRLF/LF）→ 写回快照。
退出码：0 一致；1 漂移；2 生成器执行失败。
"""

import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
JOBS = [
    {
        'name': 'gen_mcp_tools',
        'gen': ROOT / 'scripts' / 'gen_mcp_tools.py',
        'targets': [
            ROOT / 'crates' / 'mcp_server' / 'src' / 'generated_routes.rs',
            ROOT.parent / 'tests' / 'contracts' / 'backend-route-methods.fixture.ts',
            ROOT.parent / 'tests' / 'contracts' / 'backend-registered-routes.fixture.ts',
        ],
    },
    {
        'name': 'generate_parity_tests',
        'gen': ROOT / 'scripts' / 'generate_parity_tests.py',
        'targets': [ROOT / 'crates' / 'parity' / 'src' / 'generated_tests.rs'],
    },
]


def normalized(data: bytes) -> bytes:
    return data.replace(b'\r\n', b'\n')


def verify_parity_route_extraction():
    """R219 判据回归自检：parity 生成器须复用 O16 权威解析。

    旧版 ROUTE_RE 第 3 组遇 crate:: 截成伪 handler，首参只认字面量漏掉 &fmt。
    内存 fixture 直接调 extract_routes_from_crate，钉住 crate:: / &fmt 均提取为
    纯 handler 名、静态路由不退化、伪 key 不得混入，防止只靠重生成产物盖住 bug。
    """
    sys.path.insert(0, str(ROOT / 'scripts'))
    try:
        import generate_parity_tests as generator
    except Exception as e:
        print(f'generate_parity_tests 导入失败（判据自检）：{e}')
        return False
    if not hasattr(generator, 'resolve_route_path') or not hasattr(generator, 'parse_routes_from_file'):
        print('parity 生成器缺少权威解析入口 resolve_route_path/parse_routes_from_file')
        return False

    with tempfile.TemporaryDirectory(prefix='r219-parity-') as fixture_dir:
        src = Path(fixture_dir) / 'src'
        src.mkdir()
        (src / 'routes.rs').write_text('\n'.join([
            'pub const API_BASE: &str = "/api/bbs/assemble/control";',
            'pub fn r() -> Router {',
            '    Router::new()',
            '        .route(',
            '            "/api/a/{id}",',
            '            post(crate::delete_forum_body),',
            '        )',
            '        .route(&fmt("attachment/{id}"), get(u2::u2_attachment_get))',
            '        .route("/api/plain", get(plain_handler))',
            '}',
            '',
        ]), encoding='utf-8')
        extracted = generator.extract_routes_from_crate(Path(fixture_dir))

    handlers = [item[0] for item in extracted]
    for handler in ('delete_forum_body', 'u2_attachment_get', 'plain_handler'):
        if handler not in handlers:
            print(f'parity 判据退化：crate::/&fmt/静态路由应提取纯 handler {handler!r}，实得 {handlers!r}')
            return False
    for fake in ('crate', 'u2'):
        if fake in handlers:
            print(f'parity 判据退化：不应出现伪 key {fake!r}，实得 {handlers!r}')
            return False
    return True


def main() -> int:
    if not verify_parity_route_extraction():
        return 1
    for job in JOBS:
        if not job['gen'].exists():
            print(f'{job["name"]}: 生成器不存在（{job["gen"]}）')
            return 1
        missing = [p for p in job['targets'] if not p.exists()]
        if missing:
            for p in missing:
                print(f'生成物缺失：{p.relative_to(ROOT).as_posix()}')
            return 1

        snapshots = {p: p.read_bytes() for p in job['targets']}
        try:
            proc = subprocess.run(
                [sys.executable, str(job['gen'])],
                capture_output=True, text=True, cwd=str(job['gen'].parent))
            if proc.returncode != 0:
                print(f'{job["name"]}.py 执行失败（退出码 {proc.returncode}）')
                print((proc.stdout or '') + (proc.stderr or ''))
                return 2

            stale = [(p, p.relative_to(ROOT.parent).as_posix())
                     for p, before in snapshots.items()
                     if normalized(p.read_bytes()) != normalized(before)]
            if stale:
                print(f'{job["name"]}: 生成物与生成器不一致：' + ', '.join(rel for _, rel in stale))
                for path, rel in stale:
                    committed = normalized(snapshots[path]).split(b'\n')
                    generated = normalized(path.read_bytes()).split(b'\n')
                    for lineno, (a, b) in enumerate(zip(committed, generated), 1):
                        if a != b:
                            print(f'首个差异：{rel}:{lineno}')
                            print(f'  已提交: {a.decode("utf-8", "replace")[:120]}')
                            print(f'  重新生成: {b.decode("utf-8", "replace")[:120]}')
                            break
                print(f'修复：cd oa4rust/backend && python scripts/{job["name"]}.py（并提交生成物）')
                return 1
        finally:
            for p, before in snapshots.items():
                if p.read_bytes() != before:
                    p.write_bytes(before)

    print('generated-artifacts: 其余 Python 生成器产物一致（%d 组）' % len(JOBS))
    return 0


if __name__ == '__main__':
    sys.exit(main())
