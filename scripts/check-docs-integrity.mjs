// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/** 文档完整性门禁：把「文档里写的路径」变成可验证的断言。
 *
 * 三个判据：
 *   ① solutions-module     docs/shared/solutions/*.md 的 frontmatter `module` 里
 *                          凡严格路径形态的 token，必须真实存在。
 *   ② solutions-path       solutions 内部引用统一走 `docs/shared/solutions/`，
 *                          不得残留旧前缀 `docs/solutions/`。
 *   ③ solutions-link       solutions 内部互链（`docs/shared/solutions/xxx.md`）
 *                          必须指向真实文件。
 *
 * 为什么只查 frontmatter 的 `module`，不查正文里的路径：
 * 正文大量使用**子项目相对路径**（`api/main.py`、`web/src/App.tsx`），
 * 相对的是子项目根而不是仓库根，从仓库根判存在会得到 5000+ 假阳性
 * （2026-12-14 实测 5029/6407）。而 `module` 字段的约定是**仓库根相对**，
 * 判据才成立。宁可只守一个真判据，也不加一个天天误报的假判据。
 *
 * 反静默：解析不到任何 frontmatter / 一个 token 都没检查到 → FAIL。
 * 「源文件结构变了」不能被当成「没有失效路径」放行。
 *
 * 独立可跑：node scripts/check-docs-integrity.mjs
 * 也作为 check-warnings.mjs 的 `docs-integrity` 检查项。
 */

import { execSync } from 'node:child_process'
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { dirname, join, relative, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..')
// DOCS_INTEGRITY_SOLUTIONS 只给自测用（scripts/tests/ 下注入夹具目录），
// 让「门禁确实会红」可以被证明，而不必污染真实 docs/ 目录。
const SOLUTIONS = process.env.DOCS_INTEGRITY_SOLUTIONS
  ? resolve(process.env.DOCS_INTEGRITY_SOLUTIONS)
  : join(ROOT, 'docs', 'shared', 'solutions')

/** 严格路径形态：只允许 ASCII 路径安全字符，且必须含 `/`。 */
const PATH_TOKEN = /^[A-Za-z0-9._/-]+$/

/** module 值里用来切分多个路径的分隔符（约定是 ` + `）。 */
const MODULE_SEP = /\s\+\s/

function walkMarkdown(dir, out = []) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, e.name)
    if (e.isDirectory()) walkMarkdown(p, out)
    else if (e.name.endsWith('.md')) out.push(p)
  }
  return out
}

function rel(p) {
  const r = relative(ROOT, p).split('\\').join('/')
  // 自测夹具在仓库外（临时目录），relative 会给出 `../` 或盘符路径；
  // 报告里用文件名更可读，也不把本机绝对路径写进输出。
  return r.startsWith('..') || /^[A-Za-z]:/.test(r) ? p.split(/[\\/]/).pop() : r
}

/** ① frontmatter `module` 里的仓库根相对路径必须存在。 */function checkSolutionsModule(files) {
  const hits = []
  let tokenCount = 0
  let withModule = 0

  for (const f of files) {
    const text = readFileSync(f, 'utf8')
    const fm = text.match(/^---\r?\n([\s\S]*?)\r?\n---/)
    if (!fm) continue
    const m = fm[1].match(/^module:\s*(.+)$/m)
    if (!m) continue
    withModule++

    const raw = m[1].trim().replace(/^["']|["']$/g, '')
    if (raw === 'general') continue

    for (const piece of raw.split(MODULE_SEP)) {
      const tok = piece.trim().replace(/\/$/, '')
      // 含中文 / 括号 / 通配符的是自由文本描述（如 `oa4rust/backend（Cargo workspace）`、
      // `全仓+ .github/workflows`），不是路径断言 —— 跳过，不猜。
      if (!tok || !PATH_TOKEN.test(tok) || !tok.includes('/') || tok.includes('*')) continue
      tokenCount++
      if (!existsSync(join(ROOT, tok))) hits.push(`${rel(f)}: module 路径不存在 ${tok}`)
    }
  }

  // 反静默：一份 frontmatter 都解析不到，说明目录结构或格式已变，判据失效。
  if (files.length === 0) hits.push('docs/shared/solutions 下没有 .md（目录已移动？）')
  if (withModule === 0) hits.push('没有任何文件解析到 frontmatter `module` 字段（格式已变，判据失效）')

  return { hits, tokenCount, withModule }
}

/** ② solutions 内部不得残留旧前缀 `docs/solutions/`。 */
function checkSolutionsPath(files) {
  const hits = []
  for (const f of files) {
    const text = readFileSync(f, 'utf8')
    // 只匹配旧前缀；`docs/shared/solutions/` 里不含 `docs/solutions/` 子串，不会误命中。
    if (text.includes('docs/solutions/')) hits.push(`${rel(f)}: 残留旧路径前缀 docs/solutions/`)
  }
  return { hits }
}

/**
 * 正文里以 `docs/` 开头的路径 token 也是**仓库根相对**（与子项目相对路径不同，
 * 那些形如 `api/main.py`、不带 `docs/` 前缀）。这条判据实测有效：
 * 2026-12-14 首跑在 63 份 solutions 里抓到 39 处真实失效引用。
 *
 * 豁免规则只有一条，且必须写在同一行：该行含「已移除 / 已删除 / 已退休 / 历史」
 * 之类的**显式历史标注**。这样「记录一段已经不存在的历史」不会被判失败，
 * 而「把活链接写成死路径」照样红。豁免不跨行，避免一行标注洗白整段。
 */
const HISTORICAL_MARK = /已移除|已删除|已退休|已废弃|历史|不再存在|deprecated|removed/i

function checkSolutionsBodyPaths(files) {
  const hits = []
  let tokenCount = 0
  const PATHY = /\.(md|py|go|rs|ts|tsx|vue|js|mjs|cjs|toml|json|yaml|yml|sql|sh|list)$/i

  for (const f of files) {
    const lines = readFileSync(f, 'utf8').split(/\r?\n/)
    for (const line of lines) {
      if (HISTORICAL_MARK.test(line)) continue
      for (const m of line.matchAll(/`([^`\n]+)`/g)) {
        const tok = m[1].trim().replace(/:\d+(-\d+)?$/, '')
        if (!tok.startsWith('docs/')) continue
        if (!PATH_TOKEN.test(tok) || tok.includes('*')) continue
        if (!PATHY.test(tok) && !tok.endsWith('/')) continue
        tokenCount++
        const bare = tok.replace(/\/$/, '')
        if (!existsSync(join(ROOT, bare))) {
          hits.push(`${rel(f)}: 正文路径不存在 ${bare}（若为历史陈述，在该行标注「已移除」）`)
        }
      }
    }
  }

  return { hits, tokenCount }
}

/** ③ solutions 内部互链必须指向真实文件。 */
function checkSolutionsLink(files) {
  const hits = []
  let linkCount = 0
  const re = /`(docs\/shared\/solutions\/[A-Za-z0-9._/-]+\.md)`/g

  for (const f of files) {
    const text = readFileSync(f, 'utf8')
    for (const m of text.matchAll(re)) {
      linkCount++
      if (!existsSync(join(ROOT, m[1]))) hits.push(`${rel(f)}: 互链指向不存在的文件 ${m[1]}`)
    }
  }

  // 这里**故意不设**「零互链即 FAIL」：零互链 = 零死链，判失败会逼人加假链接消红，
  // 正是本仓反复记录的坏门禁形态。计数照常打印在汇总行，掉到 0 一眼可见。
  return { hits, linkCount }
}

function main() {
  const files = existsSync(SOLUTIONS) ? walkMarkdown(SOLUTIONS) : []

  const module = checkSolutionsModule(files)
  const path = checkSolutionsPath(files)
  const body = checkSolutionsBodyPaths(files)
  const link = checkSolutionsLink(files)

  const total = module.hits.length + path.hits.length + body.hits.length + link.hits.length
  console.log(
    `docs-integrity: ${files.length} 份 solutions，` +
      `${module.withModule} 份有 module 字段，` +
      `校验 ${module.tokenCount} 个 module 路径、${body.tokenCount} 个正文路径、${link.linkCount} 条互链，` +
      `失效 ${total}`,
  )

  for (const h of module.hits) console.log(`    module 失效：${h}`)
  for (const h of path.hits) console.log(`    路径失效：${h}`)
  for (const h of body.hits) console.log(`    路径失效：${h}`)
  for (const h of link.hits) console.log(`    互链失效：${h}`)

  if (total > 0) process.exit(1)
}

main()
