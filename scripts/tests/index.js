// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 目录入口：`node --test scripts/tests/` 的位置参数在 Node v24 被按模块解析
 * （目录本身当成模块 → `Cannot find module ...scripts/tests`）。这里聚合本目录
 * 的测试文件，让该写法在本地与 CI 都可运行。
 *
 * 动态读取目录：新增 `*.test.mjs` 无需改这里，也不会被静默漏跑。
 */
import { readdirSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const dir = dirname(fileURLToPath(import.meta.url))
for (const name of readdirSync(dir).filter((f) => f.endsWith('.test.mjs')).sort()) {
  await import(pathToFileURL(join(dir, name)).href)
}
