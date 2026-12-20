// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const source = readFileSync(resolve(import.meta.dirname, 'index.ts'), 'utf8')

describe('API path parameters', () => {
  // t831：① 已删 —— 它只测本文件自己定义的 encodePath helper，不涉产品代码（fixture 自证）。
  // t833：② 已删，覆盖者 = index.behavior.test.ts 对全部 11 个端点的真调用断言。

  // ③ 保留：全仓源码负向扫描（行为侧只覆盖已调用的端点；全量端点调用需要路由表，见 note）。
  // t878：容忍方法名与括号之间的空白、以及引号风格差异。
  it('does not leave named path parameters in request URL literals', () => {
    expect(source).not.toMatch(/api\.(?:get|post|put|delete)\s*\(\s*['"][^'"]*:[A-Za-z_]/)
  })

  // t831：④ 已删，覆盖者 = index.behavior.test.ts 的 getrealtime 真调用断言。
})
