// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// t34：移动端用户可见文案不得暴露 HTTP 方法 + 路径、内部列名或后端模块名。
import { readdirSync, readFileSync } from 'node:fs'
import { join, relative, resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const PAGES = resolve(import.meta.dirname, '.')

const FORBIDDEN: Array<{ label: string; re: RegExp }> = [
  { label: 'HTTP 方法 + 路径', re: /\b(?:GET|POST|PUT|DELETE)\s+\// },
  { label: 'u2_router', re: /\bu2_router\b/ },
  { label: 'leader_id', re: /\bleader_id\b/ },
  { label: 'unitId', re: /\bunitId\b/ },
  { label: '数据库表名/内部存储标识', re: /\b(?:FILE_[A-Z_]+|x_[a-z][a-z0-9_]*|PP_C_[A-Z_]+)\b/ },
]

function vueFiles(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const full = join(dir, entry.name)
    if (entry.isDirectory()) return vueFiles(full)
    return entry.name.endsWith('.vue') ? [full] : []
  })
}

/** 只看用户可见模板：去掉 script 段与 HTML 注释（注释不算文案）。 */
function visibleTemplate(source: string): string {
  const open = source.indexOf('<template>')
  const close = source.lastIndexOf('</template>')
  if (open < 0 || close < open) return ''
  return source.slice(open + '<template>'.length, close).replace(/<!--[\s\S]*?-->/g, '')
}

function violations(text: string): string[] {
  return FORBIDDEN.filter((f) => f.re.test(text)).map((f) => f.label)
}

describe('R492 移动端用户可见文案不得暴露实现细节', () => {
  it('pages 下所有 .vue 模板（去注释）零命中', () => {
    const bad = vueFiles(PAGES).flatMap((file) => {
      const text = visibleTemplate(readFileSync(file, 'utf8'))
      return violations(text).map((v) => relative(PAGES, file) + ': ' + v)
    })
    expect(bad).toEqual([])
  })

  it('正向反证：守卫确实能捕获每一类违规', () => {
    expect(violations('<text>来源：GET /org/team/members</text>')).toEqual(['HTTP 方法 + 路径'])
    expect(violations('<text>POST /x</text>')).toEqual(['HTTP 方法 + 路径'])
    expect(violations('leader_id')).toEqual(['leader_id'])
    expect(violations('unitId')).toEqual(['unitId'])
    expect(violations('u2_router')).toEqual(['u2_router'])
    expect(violations('<text>附件存储 FILE_FILE</text>')).toEqual(['数据库表名/内部存储标识'])
    expect(violations('<text>文档库 x_file</text>')).toEqual(['数据库表名/内部存储标识'])
    expect(violations('<text>PP_C_ATTACHMENT</text>')).toEqual(['数据库表名/内部存储标识'])
    expect(violations('<text>我的附件</text>')).toEqual([])
    expect(violations('<text>来源：公告 · 通讯录人员名册</text>')).toEqual([])
  })

  it('我的团队空态不再暴露后端路由，仍保留如实空态说明', () => {
    const team = readFileSync(resolve(PAGES, 'team/team.vue'), 'utf8')
    expect(team).not.toContain('来源：GET /org/team/members')
    expect(team).toContain('当前账号未关联团队归属，暂无团队成员')
  })

  it('发起流程列表不再显示截断 UUID 副标题，主标题经清洗', () => {
    const start = readFileSync(resolve(PAGES, 'process/start.vue'), 'utf8')
    expect(start).not.toContain('shortProcessId')
    expect(start).not.toContain('h5-start-process-id')
    expect(start).toContain("import { readableProcessName } from '@/services/processDisplayName'")
    expect(start).toContain('name: readableProcessName(row.name)')
    expect(start).toMatch(/data-testid="h5-start-process-meta"[\s\S]*?\{\{ p\.createTime \}\}/)
  })

  it('文档页分节标题不再暴露物理表名，仍保留附件/文件业务词', () => {
    const doc = visibleTemplate(readFileSync(resolve(PAGES, 'doc/doc.vue'), 'utf8'))
    expect(doc).not.toMatch(/FILE_FILE|x_file/)
    expect(doc).toContain('我的附件')
    expect(doc).toContain('我的文件')
  })
})
