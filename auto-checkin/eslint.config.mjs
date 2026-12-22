// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// auto-checkin 最小 eslint 门禁（t916 接入）。
// 依赖刻意收敛到 eslint 本体一个包：本仓为 npm 项目且离线缓存只覆盖 eslint 本体，
// 不引入 @eslint/js / globals / typescript-eslint（其 tgz 不在离线缓存）。
// eslint 10 移除了 eslint.configs.recommended，所需规则全部显式列出（见下 rules）。
// 浏览器/node/webextensions 全局手工列全（app.js 与 coverage-ratchet.mjs 实际用到的集合）。

// src/public/app.js 用到的浏览器全局 + webextensions 全局；scripts/coverage-ratchet.mjs 用到 node 全局。
const browser = {
  location: 'readonly', sessionStorage: 'readonly', history: 'readonly', document: 'readonly',
  window: 'readonly', fetch: 'readonly', URL: 'readonly', URLSearchParams: 'readonly',
  setInterval: 'readonly', setTimeout: 'readonly', clearInterval: 'readonly', clearTimeout: 'readonly',
  console: 'readonly', localStorage: 'readonly', navigator: 'readonly', alert: 'readonly',
  // webextensions（浏览器扩展）全局
  browser: 'readonly', chrome: 'readonly',
}
const node = {
  process: 'readonly', console: 'readonly', __dirname: 'readonly', __filename: 'readonly',
  Buffer: 'readonly', setTimeout: 'readonly', clearTimeout: 'readonly',
  setInterval: 'readonly', clearInterval: 'readonly', URL: 'readonly',
}

export default [
  { ignores: ['**/node_modules/**', 'coverage/**', 'data/**', 'logs/**', 'screenshots/**', 'sessions/**'] },
  {
    files: ['src/public/**/*.js'],
    languageOptions: { ecmaVersion: 2022, sourceType: 'script', globals: browser },
    rules: {
      'no-undef': 'error',
      'no-irregular-whitespace': 'error',
      'no-useless-escape': 'error',
      'no-regex-spaces': 'error',
      'no-empty': ['error', { allowEmptyCatch: true }],
      eqeqeq: ['error', 'always', { null: 'ignore' }],
      'no-var': 'error',
    },
  },
  {
    files: ['scripts/**/*.mjs'],
    languageOptions: { ecmaVersion: 2022, sourceType: 'module', globals: node },
    rules: {
      'no-undef': 'error',
      'no-irregular-whitespace': 'error',
      'no-useless-escape': 'error',
      'no-regex-spaces': 'error',
      'no-empty': ['error', { allowEmptyCatch: true }],
      eqeqeq: ['error', 'always', { null: 'ignore' }],
      'no-var': 'error',
    },
  },
]
