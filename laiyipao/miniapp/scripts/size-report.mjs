#!/usr/bin/env node
// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * H5 产物体积报告（仅记录，无预算闸门）。
 *
 * ## 量的是什么
 *
 * 本项目是 H5-only（package.json 只有 build:h5），产物在 dist/build/h5。
 * 这里量**整个产物目录**的总字节数（index.html + assets/*.js/css + static/），
 * 也就是实际部署出去的全部内容。
 *
 * ## 为什么取消预算
 *
 * 用户决策（m00833）：「取消体积预算，只看运行流畅」。
 * 本脚本继续记录实测体积供性能排查，但不再设置上限、不再因体积退出 1；
 * 运行流畅（INP p75 ≤150ms、CLS ≤0.05、长任务 ≤50ms、canvas ≤1、DPR ≤2、
 * 离屏即停、0 webfont/0 外链）由 CSP/a11y/白名单与 pc-shell 运行时守卫负责。
 *
 * ## 用法
 *
 *   pnpm build:h5 && pnpm size         # 只报告
 *   pnpm build:h5 && pnpm size:check   # 兼容旧命令；同样只记录实测，永不因体积退出 1
 *
 * ## 为什么是独立脚本而不是一个 vitest 用例
 *
 * 它需要先有 dist，而构建要十几秒 —— 把构建塞进单元测试会让整个测试套件
 * 依赖打包器。源码层的结构性规则（比如「不许整包注册」）由单元测试守，
 * 本脚本负责**量**。
 */
import { existsSync, readdirSync, statSync } from 'node:fs'
import { join, dirname, relative } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const dist = join(root, 'dist', 'build', 'h5')

// 用户决策（m00833）：取消体积预算，只看运行流畅；不再导出 BUDGET，也不做体积上限判定。

if (!existsSync(dist)) {
  console.error('找不到 dist/build/h5 —— 请先 `pnpm build:h5`。')
  process.exit(2)
}

const kb = (n) => Math.round(n / 1024)

/**
 * ⚠️ 陈旧产物检查。
 *
 * 本脚本**只读 dist**，不构建。忘记 build 时它会拿上一次的产物
 * 给出一个**看起来完全正常的错误数字**。
 *
 * 数字错了但**没有任何报错**，这比崩溃更难发现 ——
 * 所以这里显式比对：产物比任何源文件旧，就拒绝出报告。
 */
function newestMtime(dir, skip = new Set()) {
  let newest = 0
  let newestRel = ''
  const walk = (d) => {
    for (const name of readdirSync(d)) {
      if (skip.has(name)) continue
      const p = join(d, name)
      const st = statSync(p)
      if (st.isDirectory()) {
        walk(p)
      } else if (st.mtimeMs > newest) {
        newest = st.mtimeMs
        newestRel = relative(root, p)
      }
    }
  }
  walk(dir)
  return { newest, newestRel }
}

const distMtime = statSync(join(dist, 'index.html')).mtimeMs
const src = newestMtime(join(root, 'src'), new Set(['components.d.ts']))
const cfg = newestMtime(root, new Set(['node_modules', 'dist', '.git', 'coverage', 'scripts']))
const newestSrc = Math.max(src.newest, cfg.newest)
if (distMtime < newestSrc) {
  console.error('*** 产物比源文件旧 —— 这份产物是上一次构建的，报告会是错的。***')
  console.error(`    最新的源文件：${src.newestRel || cfg.newestRel}`)
  console.error('    请先 `pnpm build:h5`。')
  process.exit(2)
}

const files = []
const walk = (d) => {
  for (const name of readdirSync(d)) {
    const p = join(d, name)
    const st = statSync(p)
    if (st.isDirectory()) walk(p)
    else files.push({ path: p, size: st.size })
  }
}
walk(dist)

const total = files.reduce((a, f) => a + f.size, 0)
const byExt = new Map()
for (const f of files) {
  const ext = f.path.slice(f.path.lastIndexOf('.') + 1) || '(no-ext)'
  byExt.set(ext, (byExt.get(ext) ?? 0) + f.size)
}

console.log('=== H5 产物（dist/build/h5）===')
for (const [ext, size] of [...byExt.entries()].sort((a, b) => b[1] - a[1])) {
  console.log(`  .${ext.padEnd(8)} ${kb(size).toString().padStart(6)} KB`)
}
console.log('  ' + '-'.repeat(30))
console.log(
  `  合计 ${kb(total)} KB（${files.length} 个文件）  仅记录实测，无体积预算上限`,
)

console.log('')
console.log('=== 最大的 5 个文件 ===')
for (const f of files.sort((a, b) => b.size - a.size).slice(0, 5)) {
  console.log(`  ${relative(dist, f.path).padEnd(40)} ${kb(f.size)} KB`)
}

// `--check` 保留为兼容入口，但体积不再导致失败（m00833）：只记录实测。
if (process.argv.includes('--check')) {
  console.log('')
  console.log('体积预算已按用户决策取消；产物体积仅记录实测，不判失败。')
}
