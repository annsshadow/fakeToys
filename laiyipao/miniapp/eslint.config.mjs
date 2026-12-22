// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import js from '@eslint/js'
import tseslint from 'typescript-eslint'
import globals from 'globals'

// 最小规则集探针（t905）：js recommended 打底，但关闭对 TS 误报的
// no-undef/no-unused-vars —— TS 的 noUnusedLocals/noUnusedParameters 已覆盖，
// 且 vue-tsc/tsc 的判定更准。不启用 tseslint recommended，其 no-explicit-any
// 在本仓历史代码有近千处，非本单范围（详见 note）。
export default tseslint.config(
  { ignores: ['**/node_modules/**', '**/dist/**', '**/*.d.ts'] },
  js.configs.recommended,
  {
    files: ['**/*.js', '**/*.mjs'],
    languageOptions: {
      ecmaVersion: 2022,
      globals: { ...globals.node, ...globals.browser },
    },
  },
  {
    files: ['**/*.ts'],
    languageOptions: {
      parser: tseslint.parser,
      ecmaVersion: 2022,
      globals: { ...globals.node, ...globals.browser },
    },
    rules: {
      'no-undef': 'off',
      'no-unused-vars': 'off',
      'no-irregular-whitespace': 'error',
      'no-useless-escape': 'error',
      'no-regex-spaces': 'error',
      'no-empty': ['error', { allowEmptyCatch: true }],
      eqeqeq: ['error', 'always', { null: 'ignore' }],
      'no-var': 'error',
    },
  },
)
