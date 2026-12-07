// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * t16 契约：FileManager.vue shareFile 真执行，必须经 /api/share 反馈成功/失败/不可分享，
 * 不得再是静默空实现；按钮字面串与契约锚点保持不回退。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, './FileManager.vue'), 'utf8')

function bodyOf(signature: string): string {
  const start = src.indexOf(signature)
  if (start < 0) throw new Error(`未找到函数: ${signature}`)
  const open = src.indexOf('{', start)
  let depth = 0
  for (let i = open; i < src.length; i++) {
    if (src[i] === '{') depth++
    else if (src[i] === '}') {
      depth--
      if (depth === 0) return src.slice(open + 1, i)
    }
  }
  throw new Error(`花括号未配对: ${signature}`)
}
function stripTs(body: string): string {
  return body.replace(/const resp: any/g, 'const resp').replace(/catch \(e: any\)/g, 'catch (e)').replace(/\(f: FileItem\)/g, '(f)')
}
const AsyncFn = Object.getPrototypeOf(async () => {}).constructor
const succeeded = new Function('resp', bodyOf('function writeSucceeded(').replace(/resp: any/g, 'resp')) as (r: unknown) => boolean

interface CtxOpts {
  resp?: unknown
  reject?: Error
  file?: { id?: string; name: string } | null
}
function makeCtx(opts: CtxOpts) {
  const messages: { success: string[]; error: string[] } = { success: [], error: [] }
  const toast = {
    success: (m: string): void => { messages.success.push(m) },
    error: (m: string): void => { messages.error.push(m) },
  }
  const calls: Array<{ path: string; payload: unknown }> = []
  const api = {
    post: async (path: string, payload: unknown): Promise<unknown> => {
      calls.push({ path, payload })
      if (opts.reject) throw opts.reject
      return opts.resp
    },
  }
  let refreshed = 0
  const run = async (): Promise<void> => {
    const body = stripTs(bodyOf('async function shareFile('))
    const fn = new AsyncFn('f', 'toast', 'api', 'writeSucceeded', 'loadSharedFiles', body) as (f: unknown, toast: unknown, api: unknown, writeSucceeded: unknown, loadSharedFiles: unknown) => Promise<void>
    await fn(opts.file, toast, api, succeeded, async (): Promise<void> => { refreshed++ })
  }
  return { messages, calls, run, getRefreshed: (): number => refreshed }
}

describe('t16 shareFile 真执行反馈契约', () => {
  it('无 ID：不调用 /api/share，直接错误提示（不可静默）', async () => {
    const c = makeCtx({ file: { name: 'x' } })
    await c.run()
    expect(c.calls).toHaveLength(0)
    expect(c.messages.error.join('|')).toContain('缺少可分享 ID')
  })
  it('成功信封：调用 /api/share 且按后端校验带 fileId/name/shareType，并给成功反馈', async () => {
    const c = makeCtx({ file: { id: 'f16', name: '报告.pdf' }, resp: { type: 'success', data: { id: 's1', fileId: 'f16', shareType: 'public' } } })
    await c.run()
    expect(c.calls).toHaveLength(1)
    expect(c.calls[0]?.path).toBe('/api/share')
    expect(c.calls[0]?.payload).toMatchObject({ fileId: 'f16', name: '报告.pdf', shareType: 'public' })
    expect(c.messages.success.join('|')).toContain('报告.pdf')
    expect(c.getRefreshed()).toBe(1)
  })
  it('type:error：透传后端 message，不弹成功', async () => {
    const c = makeCtx({ file: { id: 'f16', name: 'x' }, resp: { type: 'error', message: 'share already exists' } })
    await c.run()
    expect(c.messages.success).toHaveLength(0)
    expect(c.messages.error.join('|')).toContain('share already exists')
  })
  it('非2xx：catch 错误反馈，不误报成功', async () => {
    const c = makeCtx({ file: { id: 'f16', name: 'x' }, reject: new Error('HTTP 500') })
    await c.run()
    expect(c.messages.success).toHaveLength(0)
    expect(c.messages.error.join('|')).toContain('分享失败')
  })
})

describe('t16 文件操作路径统一（源码锚点）', () => {
  it('主下载改为真实存在端点，不再指向 /api/file/core/entity/file/{id}/download', () => {
    expect(src).toContain("window.open(`/api/file/assemble/control/file/${f.id}/download`, '_blank', 'noopener,noreferrer')")
    expect(src).not.toContain('/api/file/core/entity/file/${f.id}/download')
  })
  it('uploadFileCore 与上传弹窗共用 /api/file/assemble/control/file/upload，不再调用旧基础端点', () => {
    expect(src).toContain("await api.upload('/api/file/assemble/control/file/upload', form)")
    expect(src).not.toContain("api.upload('/api/file/upload', form)")
    expect(src).toContain(".uploadWithProgress('/api/file/assemble/control/file/upload', formData")
  })
  it('测试入口仅开发模式可见，生产构建不暴露，但保留源码契约锚点', () => {
    expect(src).toContain('<button v-if="isDev" class="modern-btn ghost" data-testid="file-create-json" @click="createRecyclableFile">')
    expect(src).toContain('const isDev = import.meta.env.DEV')
  })
})
