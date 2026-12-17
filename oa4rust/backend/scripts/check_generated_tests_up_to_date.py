#!/usr/bin/env python3
# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""O14 门禁：tests_generated.rs 必须与生成器输出逐字一致。

做法：把生成器跑到临时目录（不改工作树），再与已提交产物逐字节比对。
不一致 → exit 1，并打印第一处差异的 crate / 行号。

同时守住几条“生成物不能被绕过”的硬约束：
  1. 生成器本身必须被 git 跟踪（openapi-paths 的教训：脚本没入库 = 门禁空转）。
  2. 每个产物 crate 的 lib.rs 必须由生成器写入了 `mod tests_generated;`。
  3. 集合规模下限：产物文件数 ≥ 65、`#[tokio::test]` 总数 ≥ 1200。
     防止生成器某次改动把整批用例“生成”成空壳后，逐字比对反而全绿。
     产物数下限随删 crate 同步下调（R169 起）：R169 删除了生产零消费的 ai/mind/preview 三个 crate
     及其 tests_generated.rs（91 → 88 个产物文件），下限若仍停在 90 会误判为“空壳”。
     本轮核心 OA 裁剪删除 19 个非 OA crate（bbs/meeting/portal/process_designer/
     program_center/console 等）及其 tests_generated.rs，产物数 84 → 65，故下限合法下调至 65；
     非 0 下限仍能挡住整批生成空壳的退化。下调下限时必须同步下调这里，
     否则删 crate 的改动会让门禁永久红灯。
"""

import os
import subprocess
import sys
import tempfile

BACKEND_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), '..'))
GENERATOR = os.path.join(BACKEND_DIR, 'scripts', 'generate_handler_tests.py')
CRATES_DIR = os.path.join(BACKEND_DIR, 'crates')

MIN_FILES = 65
MIN_TESTS = 1200

failures = []


def fail(msg):
    failures.append(msg)


def verify_pool_type_rules():
    """L354 判据回归自检：可选 Session 不得再被判成「必需 Session」。

    旧版生成器把 Option<Extension<Session>> 也判成 session，直接把 handler
    写成 SKIPPED，既丢测试又让产物/生成器长期对不上。这里把判据本身钉住，
    避免只靠「重生成产物」把症状盖过去。
    """
    sys.path.insert(0, os.path.dirname(GENERATOR))
    try:
        import generate_handler_tests as generator
    except Exception as e:
        fail(f'无法导入生成器做判据自检：{e}')
        return

    optional = generator.get_pool_type(
        ['session: Option<Extension<shared::session::Session>>'])
    if optional == 'session':
        fail('生成器判据退化：可选 Session 不应判成 session')
    required = generator.get_pool_type(
        ['session: Extension<shared::session::Session>'])
    if required != 'session':
        fail(f'生成器判据退化：必需 Session 应判 session，实得 {required!r}')
    plain = generator.get_pool_type(['pool: Extension<Pool>'])
    if plain != 'pool':
        fail(f'生成器判据退化：普通 Pool 应判 pool，实得 {plain!r}')


def verify_crate_prefix_route_rules():
    """R215 判据回归自检：带 crate:: 等模块前缀的路由必须提取纯 handler 名。

    旧版 extract_routes 第 3 捕获组是 (\\w+)，遇 get(crate::foo) 只捕获 crate，
    真实 handler 名被截断，产物被误判 not-accessible。这里对内存 fixture 直接
    调 extract_routes，钉住前缀不得截断 handler 名这一判据。
    """
    sys.path.insert(0, os.path.dirname(GENERATOR))
    try:
        import generate_handler_tests as generator
    except Exception as e:
        fail(f'无法导入生成器做 crate:: 前缀判据自检：{e}')
        return

    with tempfile.TemporaryDirectory(prefix='r215-crate-prefix-') as fixture_dir:
        src_dir = os.path.join(fixture_dir, 'src')
        os.makedirs(src_dir)
        routes_rs = os.path.join(src_dir, 'routes.rs')
        fixture = [
            'pub fn fixture_routes() -> Router {',
            '    Router::new()',
            '        .route("/x", get(crate::list_control_rules))',
            '        .route("/y", post(crate::attendanceadmin_list_all))',
            '        .route("/z", get(plain_handler))',
            '}',
            '',
        ]
        with open(routes_rs, 'w', encoding='utf-8') as f:
            f.write('\n'.join(fixture))
        extracted = generator.extract_routes(fixture_dir)

    for handler in ('list_control_rules', 'attendanceadmin_list_all', 'plain_handler'):
        if handler not in extracted:
            fail(f'extract_routes 判据退化：crate:: 前缀路由应提取纯 handler 名 {handler!r}，实得 {sorted(extracted)!r}')
    if 'crate' in extracted:
        fail(f'extract_routes 判据退化：不应出现伪 key crate，实得 {sorted(extracted)!r}')


def verify_multiline_route_rules():
    """R217 判据回归自检：跨行（multiline / cross-line）.route(...) 注册必须被提取。

    旧版 extract_routes 要求 .route( 后紧跟双引号，遇到 .route( 换行 "path" 换行
    delete(crate::delete_control_rule) 就匹配不到，真实 handler 被误判 not-accessible
    而落入 SKIPPED，且 R215 的 crate:: 前缀不得回退成只捕获 crate。这里用内存 fixture
    直接调 extract_routes，钉住跨行空白容忍判据。
    """
    sys.path.insert(0, os.path.dirname(GENERATOR))
    try:
        import generate_handler_tests as generator
    except Exception as e:
        fail(f'无法导入生成器做跨行 route 判据自检：{e}')
        return

    with tempfile.TemporaryDirectory(prefix='r217-multiline-') as fixture_dir:
        src_dir = os.path.join(fixture_dir, 'src')
        os.makedirs(src_dir)
        routes_rs = os.path.join(src_dir, 'routes.rs')
        fixture = [
            'pub fn fixture_routes() -> Router {',
            '    Router::new()',
            '        .route(',
            '            "/attendance/assemble/control/rule/{id}",',
            '            delete(crate::delete_control_rule),',
            '        )',
            '        .route("/single", get(crate::plain_handler))',
            '}',
            '',
        ]
        with open(routes_rs, 'w', encoding='utf-8') as f:
            f.write('\n'.join(fixture))
        extracted = generator.extract_routes(fixture_dir)

    for handler in ('delete_control_rule', 'plain_handler'):
        if handler not in extracted:
            fail(f'extract_routes 判据退化：跨行 route 应提取纯 handler 名 {handler!r}，实得 {sorted(extracted)!r}')
    if 'crate' in extracted:
        fail(f'extract_routes 判据退化：不应出现伪 key crate，实得 {sorted(extracted)!r}')


def verify_dynamic_route_rules():
    """R218 判据回归自检：&fmt / format! 动态路由首参必须被 extract_routes 提取。

    旧版 extract_routes 首参强制双引号字面量，遇 &fmt("attachment/{id}") /
    format!("{p}/...") 直接匹配不到，真实 handler 被误判 not-accessible 落入
    SKIPPED。这里用内存 fixture 直接调生成器 resolve_route_path / extract_routes，
    钉住动态首参必须解析、且 R215 crate:: 前缀与 R217 跨行不得回退。
    """
    sys.path.insert(0, os.path.dirname(GENERATOR))
    try:
        import generate_handler_tests as generator
    except Exception as e:
        fail(f'无法导入生成器做 &fmt/format! 动态判据自检：{e}')
        return

    if not hasattr(generator, 'resolve_route_path'):
        fail('生成器缺少 resolve_route_path：动态路由首参无法解析')
        return

    with tempfile.TemporaryDirectory(prefix='r218-fmt-') as fixture_dir:
        src_dir = os.path.join(fixture_dir, 'src')
        os.makedirs(src_dir)
        routes_rs = os.path.join(src_dir, 'routes.rs')
        fixture = [
            'pub const API_BASE: &str = "/bbs/assemble/control";',
            'pub fn fixture_routes() -> Router {',
            '    let p = "/query/service/processing";',
            '    Router::new()',
            '        .route(&fmt("attachment/{id}"), get(u2::u2_attachment_get))',
            '        .route(format!("{p}/design/search").as_str(), post(plain_format_handler))',
            '        .route("/single", get(crate::plain_literal))',
            '}',
            '',
        ]
        with open(routes_rs, 'w', encoding='utf-8') as f:
            f.write('\n'.join(fixture))
        extracted = generator.extract_routes(fixture_dir)

    for handler in ('u2_attachment_get', 'plain_format_handler', 'plain_literal'):
        if handler not in extracted:
            fail(f'extract_routes 判据退化：动态/字面路由应提取 handler {handler!r}，实得 {sorted(extracted)!r}')
    for fake in ('crate', 'u2'):
        if fake in extracted:
            fail(f'extract_routes 判据退化：不应出现伪 key {fake!r}，实得 {sorted(extracted)!r}')


def rel(path):
    return os.path.relpath(path, BACKEND_DIR).replace('\\', '/')


def main():
    verify_pool_type_rules()
    verify_crate_prefix_route_rules()
    verify_multiline_route_rules()
    verify_dynamic_route_rules()

    if not os.path.isfile(GENERATOR):
        fail(f'生成器不存在：{rel(GENERATOR)}')
        return

    # 1) 生成器必须被 git 跟踪（干净克隆 / CI 上不能是某个人的本地文件）。
    root_run = subprocess.run(['git', 'rev-parse', '--show-toplevel'],
                              cwd=BACKEND_DIR, capture_output=True, text=True)
    if root_run.returncode != 0:
        fail('无法定位 git 仓库根目录（生成器跟踪检查无法执行）')
    else:
        repo_root = root_run.stdout.strip()
        tracked = subprocess.run(
            ['git', 'ls-files', '--error-unmatch',
             'oa4rust/backend/scripts/generate_handler_tests.py'],
            cwd=repo_root, capture_output=True, text=True)
        if tracked.returncode != 0:
            fail('generate_handler_tests.py 未被 git 跟踪（干净克隆 / CI 上会空转）')

    with tempfile.TemporaryDirectory(prefix='o14-gen-') as out_dir:
        run = subprocess.run(
            [sys.executable, GENERATOR, '--out-dir', out_dir],
            cwd=BACKEND_DIR, capture_output=True, text=True)
        if run.returncode != 0:
            fail(f'生成器执行失败（exit={run.returncode}）：{(run.stderr or run.stdout).strip()[-400:]}')
            return

        generated = {}
        for root, _, files in os.walk(out_dir):
            for name in files:
                if name == 'tests_generated.rs':
                    crate = os.path.basename(root)
                    generated[crate] = os.path.join(root, name)

        committed = {}
        for crate in os.listdir(CRATES_DIR):
            path = os.path.join(CRATES_DIR, crate, 'src', 'tests_generated.rs')
            if os.path.isfile(path):
                committed[crate] = path

        missing = sorted(set(committed) - set(generated))
        extra = sorted(set(generated) - set(committed))
        for crate in missing:
            fail(f'{crate}: 已提交产物存在，但生成器不再产出（产物被手工创建？）')
        for crate in extra:
            fail(f'{crate}: 生成器产出了文件，但仓库里没有（未提交的产物）')

        total_tests = 0
        for crate in sorted(set(generated) & set(committed)):
            with open(generated[crate], 'rb') as f:
                gen_bytes = f.read()
            with open(committed[crate], 'rb') as f:
                repo_bytes = f.read()
            total_tests += gen_bytes.count(b'#[tokio::test]')
            if gen_bytes != repo_bytes:
                gen_lines = gen_bytes.decode('utf-8', 'replace').split('\n')
                repo_lines = repo_bytes.decode('utf-8', 'replace').split('\n')
                for i in range(max(len(gen_lines), len(repo_lines))):
                    g = gen_lines[i] if i < len(gen_lines) else '<EOF>'
                    r = repo_lines[i] if i < len(repo_lines) else '<EOF>'
                    if g != r:
                        fail(f'{crate}: 产物与生成器不一致（首个差异在第 {i + 1} 行）\n'
                             f'    committed: {r}\n'
                             f'    generated: {g}')
                        break

            lib_rs = os.path.join(CRATES_DIR, crate, 'src', 'lib.rs')
            if os.path.isfile(lib_rs):
                with open(lib_rs, encoding='utf-8') as f:
                    if 'mod tests_generated;' not in f.read():
                        fail(f'{crate}: lib.rs 缺少 `mod tests_generated;` 声明（应由生成器负责）')

        # 3) 集合规模下限：防止“生成器产出空壳但逐字比对绿”。
        if len(generated) < MIN_FILES:
            fail(f'产物数 {len(generated)} 低于下限 {MIN_FILES}（生成器可能只产出了空壳）')
        if total_tests < MIN_TESTS:
            fail(f'#[tokio::test] 总数 {total_tests} 低于下限 {MIN_TESTS}（测试集合异常收缩）')

    if failures:
        print('tests_generated.rs 与生成器不一致：')
        for msg in failures:
            # ASCII 前缀：GBK 等窄编码控制台打印 U+2717 会抛 UnicodeEncodeError，
            # 把真实差异吞掉（只剩 traceback）。前缀本身不携带语义，内容在 msg。
            print('  [FAIL] ' + msg)
        sys.exit(1)

    print(f'OK: {len(generated)} 个产物与生成器逐字一致（{total_tests} 条 tokio 测试，'
          f'下限 {MIN_TESTS}）')


if __name__ == '__main__':
    main()
