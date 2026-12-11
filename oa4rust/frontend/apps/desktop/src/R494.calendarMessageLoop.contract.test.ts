// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R494 日历留言前端读写闭环契约：
 * - 门面 messageList 必须仍发 GET /calendar_assemble_control/message/list（原字面不改）；
 * - 门面新增 messageCreate 发 POST /calendar_assemble_control/message，body 用 calendarId/title/body；
 * - CalendarApp.vue 必须同时存在读调用与写调用，且写成功后重新拉取列表；
 * - 用户可见文案不得暴露端点路径、字段列名或后端文件名。
 * 反证：注释掉 CalendarApp 任一调用，本文件必须变红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => {
  const calls: Array<{ method: string; path: string; body?: unknown }> = []
  return { calls }
})

vi.mock('@oa4rust/sdk', () => {
  const record = (method: string) => (path: string, body?: unknown) => {
    H.calls.push({ method, path, body })
    return Promise.resolve({ type: 'success', data: [] })
  }
  const api = {
    get: record('GET'),
    post: record('POST'),
    put: record('PUT'),
    delete: record('DELETE'),
    patch: record('PATCH'),
    upload: record('UPLOAD'),
  }
  return { api }
})

const VIEW = readFileSync(resolve(import.meta.dirname, 'views/CalendarApp.vue'), 'utf8')
/** 去掉注释后再断言「调用存在」：注释掉的调用不得让契约保持绿色。 */
const CODE = VIEW.replace(/\/\*[\s\S]*?\*\//g, ' ').replace(/(^|[^:])\/\/[^\n]*/g, '$1')
const FACADE = readFileSync(resolve(import.meta.dirname, '../../../packages/apis/src/index.ts'), 'utf8')

/** 取 template 文本节点：去注释、{{…}} 与标签（含属性），只留用户可见文案。 */
function templateText(source: string): string {
  const start = source.indexOf('<template>')
  const end = source.lastIndexOf('</template>')
  const tpl = start >= 0 && end > start ? source.slice(start, end) : ''
  return tpl
    .replace(/<!--[\s\S]*?-->/g, ' ')
    .replace(/\{\{[\s\S]*?\}\}/g, ' ')
    .replace(/<[^>"']*(?:(?:"[^"]*"|'[^']*')[^>"']*)*>/g, ' ')
}

/** 取指定函数的花括号平衡体。 */
function functionBody(name: string): string {
  const start = CODE.indexOf(`async function ${name}(`)
  expect(start, `CalendarApp 缺少函数 ${name}`).toBeGreaterThan(-1)
  const open = CODE.indexOf('{', start)
  let depth = 0
  for (let i = open; i < CODE.length; i++) {
    if (CODE[i] === '{') depth += 1
    else if (CODE[i] === '}') {
      depth -= 1
      if (depth === 0) return CODE.slice(open + 1, i)
    }
  }
  throw new Error(`${name} 未闭合`)
}

describe('R494 日历留言前端读写闭环', () => {
  beforeEach(() => {
    H.calls.length = 0
  })

  it('门面 messageList 仍发 GET /calendar_assemble_control/message/list', async () => {
    const { calendarDeepApi } = await import('../../../packages/apis/src/index')
    await calendarDeepApi.messageList()
    expect(H.calls).toEqual([{ method: 'GET', path: '/calendar_assemble_control/message/list', body: undefined }])
  })

  it('门面 messageCreate 发 POST /calendar_assemble_control/message 且透传 calendarId/title/body', async () => {
    const { calendarDeepApi } = await import('../../../packages/apis/src/index')
    const payload = { calendarId: 'cal-1', title: '周会提醒', body: '下午三点' }
    await calendarDeepApi.messageCreate(payload)
    expect(H.calls).toEqual([{ method: 'POST', path: '/calendar_assemble_control/message', body: payload }])
  })

  it('门面源码：messageList 原字面未改，仅新增 messageCreate', () => {
    expect(FACADE, 'messageList 原字面被改').toContain(
      "messageList: () => api.get('/calendar_assemble_control/message/list')",
    )
    expect(FACADE, '缺少 messageCreate').toContain(
      "messageCreate: (data: unknown) => api.post('/calendar_assemble_control/message', data)",
    )
  })

  it('CalendarApp 同时有读调用与写调用，写成功后重新拉取列表', () => {
    expect(CODE, '缺少留言读调用').toContain("api.get('/calendar_assemble_control/message/list')")
    expect(CODE, '缺少留言写调用').toContain("api.post('/calendar_assemble_control/message'")
    expect(VIEW, '缺少留言列表渲染').toContain('v-for="m in calMessages"')
    const write = functionBody('createMessage')
    expect(write.indexOf("api.post('/calendar_assemble_control/message'"), '写后未刷新列表').toBeLessThan(
      write.indexOf('await loadMessages()'),
    )
  })

  it('用户可见文案不暴露端点路径、字段列名或后端文件名', () => {
    const text = templateText(VIEW)
    expect(text.trim(), '模板文本不应为空（提取失败会让守卫空转）').not.toBe('')
    expect(text, '出现 HTTP 方法 + 路由路径').not.toMatch(/\b(?:GET|POST|PUT|DELETE|PATCH)\s+\//)
    expect(text, '出现端点路径').not.toContain('calendar_assemble_control')
    expect(text, '出现字段列名').not.toMatch(/calendarId|cal_message|createTime/)
    expect(text, '出现后端文件名').not.toContain('u2.rs')
  })
})
