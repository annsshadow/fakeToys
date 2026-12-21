// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * BPMN 导入/导出面板：真挂载 BpmnIoPanel，验证
 * ① 导出触发 .bpmn 下载且内容是 BPMN XML；② 导入成功替换画布并保存；
 * ③ 导入非法 XML 显示错误、画布不变、不保存。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, type App } from 'vue'
import { exportBpmn, type BpmnCanvasDefinition } from '../../../../packages/core/src/bpmn-export'
import BpmnIoPanel from './BpmnIoPanel.vue'

const canvasA: BpmnCanvasDefinition = {
  nodes: [
    { id: 'start-1', type: 'start', label: '开始', x: 80, y: 80, w: 36, h: 36 },
    { id: 'approve-1', type: 'approval', label: '经理审批', x: 260, y: 80, w: 100, h: 80 },
  ],
  edges: [{ id: 'flow-1', from: 'start-1', to: 'approve-1' }],
}

const canvasB: BpmnCanvasDefinition = {
  nodes: [
    { id: 'start-9', type: 'start', label: '新开始', x: 40, y: 40, w: 36, h: 36 },
    { id: 'end-9', type: 'end', label: '新结束', x: 300, y: 40, w: 36, h: 36 },
  ],
  edges: [{ id: 'flow-9', from: 'start-9', to: 'end-9', condition: 'ok' }],
}

let app: App | null = null
let host: HTMLElement

function mountPanel(definition: BpmnCanvasDefinition = canvasA) {
  const state = { definition, saved: [] as BpmnCanvasDefinition[] }
  app = createApp(BpmnIoPanel, {
    definition,
    processName: '请假 流程/A',
    'onUpdate:definition': (next: BpmnCanvasDefinition) => {
      state.definition = next
    },
    onSave: (next: BpmnCanvasDefinition) => {
      state.saved.push(next)
    },
  })
  host = document.createElement('div')
  document.body.appendChild(host)
  app.mount(host)
  return state
}

function dropFile(input: HTMLInputElement, file: File): void {
  Object.defineProperty(input, 'files', { value: { 0: file, length: 1, item: (i: number) => (i === 0 ? file : null) }, configurable: true })
  input.dispatchEvent(new Event('change'))
}

beforeEach(() => {
  let lastBlob: Blob | null = null
  vi.stubGlobal('URL', Object.assign(URL, { createObjectURL: vi.fn((blob: Blob) => { lastBlob = blob; return 'blob:mock' }), revokeObjectURL: vi.fn() }))
  vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (this: HTMLAnchorElement) {
    ;(globalThis as Record<string, unknown>).__downloaded = { name: this.download, blob: lastBlob }
  })
})

afterEach(() => {
  app?.unmount()
  app = null
  host?.remove()
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
  delete (globalThis as Record<string, unknown>).__downloaded
})

describe('BpmnIoPanel', () => {
  it('导出：触发 .bpmn 下载，内容含 <bpmn:process，文件名来自流程名清洗', async () => {
    mountPanel()
    const button = host.querySelector('[data-testid="bpmn-export"]') as HTMLButtonElement
    button.click()
    await nextTick()
    const downloaded = (globalThis as Record<string, unknown>).__downloaded as { name: string; blob: Blob }
    expect(downloaded.name).toBe('请假 流程_A.bpmn')
    const xml = await downloaded.blob.text()
    expect(xml).toContain('<bpmn:process')
    expect(host.querySelector('[data-testid="bpmn-notice"]')?.textContent).toContain('已导出')
  })

  it('导入成功：替换画布并走保存回调', async () => {
    const state = mountPanel()
    const input = host.querySelector('[data-testid="bpmn-import-input"]') as HTMLInputElement
    dropFile(input, new File([exportBpmn(canvasB, { includeDiagram: true })], 'b.bpmn', { type: 'application/xml' }))
    await vi.waitFor(() => expect(state.saved.length).toBe(1))
    expect(state.definition).toEqual(canvasB)
    expect(state.saved[0]).toEqual(canvasB)
    expect(host.querySelector('[data-testid="bpmn-notice"]')?.textContent).toContain('已导入 2 个节点')
    expect(host.querySelector('[data-testid="bpmn-warnings"]')).toBeNull()
  })

  it('导入非法 XML：显示 BpmnImportError 原因，画布不变且不保存', async () => {
    const state = mountPanel()
    const input = host.querySelector('[data-testid="bpmn-import-input"]') as HTMLInputElement
    dropFile(input, new File(['<not-bpmn />'], 'bad.bpmn', { type: 'application/xml' }))
    await vi.waitFor(() => expect(host.querySelector('[data-testid="bpmn-error"]')).not.toBeNull())
    expect(host.querySelector('[data-testid="bpmn-error"]')?.textContent).toContain('BPMN 导入拒绝元素')
    expect(state.definition).toEqual(canvasA)
    expect(state.saved).toEqual([])
  })

  it('导入重复 id 的 XML：错误提示出现，画布原子不变', async () => {
    const state = mountPanel()
    const input = host.querySelector('[data-testid="bpmn-import-input"]') as HTMLInputElement
    dropFile(input, new File([`<?xml version="1.0"?><bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="d"><bpmn:process id="p"><bpmn:startEvent id="dup" /><bpmn:endEvent id="dup" /></bpmn:process></bpmn:definitions>`], 'dup.bpmn', { type: 'application/xml' }))
    await vi.waitFor(() => expect(host.querySelector('[data-testid="bpmn-error"]')?.textContent).toContain('id 重复'))
    expect(state.definition).toEqual(canvasA)
    expect(state.saved).toEqual([])
  })

  it('导入悬空连线的 XML：错误提示出现，画布原子不变', async () => {
    const state = mountPanel()
    const input = host.querySelector('[data-testid="bpmn-import-input"]') as HTMLInputElement
    dropFile(input, new File([`<?xml version="1.0"?><bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="d"><bpmn:process id="p"><bpmn:startEvent id="s" /><bpmn:sequenceFlow id="f" sourceRef="s" targetRef="ghost" /></bpmn:process></bpmn:definitions>`], 'dangling.bpmn', { type: 'application/xml' }))
    await vi.waitFor(() => expect(host.querySelector('[data-testid="bpmn-error"]')?.textContent).toContain('不存在'))
    expect(state.definition).toEqual(canvasA)
    expect(state.saved).toEqual([])
  })

  it('导入不健康但合法的 XML：role=status 列出 warnings（最多 5 条 + 计数）', async () => {
    mountPanel()
    const input = host.querySelector('[data-testid="bpmn-import-input"]') as HTMLInputElement
    const xml = `<?xml version="1.0"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:oa4="http://oa4rust.local/schema/bpmn/extension" id="d">
  <bpmn:process id="p">
    <bpmn:startEvent id="s1" />
    <bpmn:exclusiveGateway id="gw" />
    <bpmn:task id="t1"><bpmn:extensionElements><oa4:unknown flag="x" /></bpmn:extensionElements></bpmn:task>
    <bpmn:task id="t2" />
    <bpmn:task id="t3" />
  </bpmn:process>
</bpmn:definitions>`
    dropFile(input, new File([xml], 'unhealthy.bpmn', { type: 'application/xml' }))
    await vi.waitFor(() => expect(host.querySelector('[data-testid="bpmn-warnings"]')).not.toBeNull())
    const bar = host.querySelector('[data-testid="bpmn-warnings"]') as HTMLElement
    expect(bar.getAttribute('role')).toBe('status')
    expect(bar.querySelectorAll('li').length).toBe(6)
    expect(bar.textContent).toContain('另有 2 条')
  })
})
