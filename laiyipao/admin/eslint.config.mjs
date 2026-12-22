// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import js from '@eslint/js'
import tseslint from 'typescript-eslint'
import globals from 'globals'

// 最小规则集（t905 note 定稿，t911 接入 admin）：js recommended 打底，
// 对 TS 关闭 no-undef/no-unused-vars（TS 的 noUnusedLocals/noUnusedParameters
// 已覆盖，vue-tsc/tsc 判定更准）。不启用 tseslint recommended（其 no-explicit-any
// 在历史代码噪声大，非本单范围）。.vue 模板层 lint 未引入 eslint-plugin-vue，
// 本最小集只覆盖 .ts/.js/.mjs（详见 t905 note 第 5 节）。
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
    plugins: { '@typescript-eslint': tseslint.plugin },
    rules: {
      'no-undef': 'off',
      'no-unused-vars': 'off',
      'no-irregular-whitespace': 'error',
      'no-useless-escape': 'error',
      'no-regex-spaces': 'error',
      'no-empty': ['error', { allowEmptyCatch: true }],
      eqeqeq: ['error', 'always', { null: 'ignore' }],
      'no-var': 'error',
      // admin 仅 2 处 any（t905 实测），可控且值得纳入门禁；miniapp 近千处故不启用。
      '@typescript-eslint/no-explicit-any': 'error',
    },
  },
)
