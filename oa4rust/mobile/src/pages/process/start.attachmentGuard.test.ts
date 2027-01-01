// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t30 · 附件上传的函数级在途守卫。
 *
 * 业务缺口：uploadAttachment() 只写 uploadingKey，从不检查它；pickAttachment() 也不看
 * 是否已有上传在途。于是「A 字段上传中再点 B 字段」会并发两次上传，且 uploadingKey 被
 * 覆盖后，先完成的请求会把后一个的「上传中」状态提前清掉。复现：发起流程 → 附件字段 A
 * 选文件 → 上传中 → 立刻点附件字段 B 选文件。
 *
 * 本测试抽取真实 pickAttachment/uploadAttachment 片段在 vm 驱动。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { beforeEach, describe, expect, it } from 'vitest'

const here = path.dirname(fileURLToPath(import.meta.url))
const source = readFileSync(path.join(here, 'start.vue'), 'utf8')

let code = ''

beforeEach(async () => {
  const open = source.indexOf('>', source.indexOf('<script setup'))
  const close = source.indexOf('</script>', open)
  const body = source.slice(open + 1, close)
  const start = body.indexOf('function pickAttachment')
  expect(start, 'start.vue 必须有 pickAttachment').toBeGreaterThan(-1)
  const end = body.indexOf('function removeAttachment', start)
  expect(end, 'removeAttachment 作为抽取边界').toBeGreaterThan(start)
  const js = (
    await transformWithEsbuild(body.slice(start, end), 't30-start.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  code = `${js}\nmodule.exports = { pickAttachment, uploadAttachment }`
})

interface Harness {
  pickAttachment: (field: { key: string; readonly: boolean }) => void
  uploadAttachment: (field: { key: string; readonly: boolean }, filePath: string, fileName: string) => Promise<void>
  uploads: number
  pickers: number
  toasts: string[]
  uploadingKey: { value: string }
  attachments: { value: Record<string, Array<{ id: string; name: string }>> }
  release: () => void
}

function run(): Harness {
  let release!: () => void
  const gate = new Promise<void>((resolve) => {
    release = resolve
  })
  // 同一个对象既给沙箱闭包又返回给用例：不能 spread 复制，否则计数值会停在初始快照。
  const h = {
    uploads: 0,
    pickers: 0,
    toasts: [] as string[],
    uploadingKey: { value: '' },
    attachments: { value: {} as Record<string, Array<{ id: string; name: string }>> },
    release,
    pickAttachment: (_field: { key: string; readonly: boolean }) => {},
    uploadAttachment: (_field: { key: string; readonly: boolean }, _path: string, _name: string) =>
      Promise.resolve(),
  }
  const sandbox: Record<string, any> = {
    exports: {},
    module: { exports: {} },
    Error,
    Promise,
    uploadingKey: h.uploadingKey,
    attachments: h.attachments,
    attachmentGate: { begin: () => 1, isLatest: () => true },
    selectedProcessId: { value: 'p-1' },
    errors: { value: {} },
    myFolder: () => 'root',
    fileApi: {
      upload: async () => {
        h.uploads += 1
        await gate
        return { data: { id: 'att-' + h.uploads, name: 'file' } }
      },
    },
    uni: {
      showToast: (o: { title?: string }) => h.toasts.push(String(o.title ?? '')),
      chooseMessageFile: (o: { success?: (r: unknown) => void }) => {
        h.pickers += 1
        o.success?.({ tempFiles: [{ path: '/tmp/picked.txt', name: 'picked.txt' }] })
      },
    },
  }
  vm.createContext(sandbox)
  new vm.Script(code).runInContext(sandbox)
  h.pickAttachment = sandbox.module.exports.pickAttachment
  h.uploadAttachment = sandbox.module.exports.uploadAttachment
  return h
}

async function flush(): Promise<void> {
  for (let i = 0; i < 10; i++) await Promise.resolve()
}

describe('附件上传在途守卫（t30）', () => {
  it('并发调用只发一次上传请求（uploadingKey 不被覆盖）', async () => {
    const h = run()
    const first = h.uploadAttachment({ key: 'f1', readonly: false }, '/tmp/a.txt', 'a.txt')
    const second = h.uploadAttachment({ key: 'f2', readonly: false }, '/tmp/b.txt', 'b.txt')
    await flush()
    expect(h.uploads, '在途期间第二次上传必须被守卫拦下').toBe(1)
    expect(h.uploadingKey.value).toBe('f1')
    h.release()
    await Promise.all([first, second])
    expect(h.uploadingKey.value, '完成后释放').toBe('')
  })

  it('上传在途时不再打开第二个文件选择器，并给出明确提示', async () => {
    const h = run()
    h.uploadingKey.value = 'f1'
    h.pickAttachment({ key: 'f2', readonly: false })
    expect(h.pickers, '在途期间不得再开选择器').toBe(0)
    expect(h.toasts.join(' ')).toContain('上传')
  })

  it('空闲时选择器正常打开，上传成功后附件入库并释放守卫', async () => {
    const h = run()
    h.pickAttachment({ key: 'f1', readonly: false })
    await flush()
    h.release()
    await flush()
    expect(h.pickers).toBe(1)
    expect(h.attachments.value.f1?.length).toBe(1)
    expect(h.uploadingKey.value).toBe('')
  })

  it('只读字段不触发选择器', () => {
    const h = run()
    h.pickAttachment({ key: 'f1', readonly: true })
    expect(h.pickers).toBe(0)
  })
})
