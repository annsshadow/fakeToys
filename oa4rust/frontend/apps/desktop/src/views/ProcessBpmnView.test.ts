// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 流程 BPMN 页面：真挂载视图，验证导入成功后走既有保存路径（designer/save），
 * 导入非法 XML 时显示错误且画布不变、不保存。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, type App } from 'vue'
import { exportBpmn, type BpmnCanvasDefinition } from '../../../../packages/core/src/bpmn-export'
import ProcessBpmnView from './ProcessBpmnView.vue'

const H = vi.hoisted(() => ({ save: vi.fn(async () => ({ type: 'success' })) }))

vi.mock('../../../../packages/apis/src/domainFacades', () => ({
  processStartService: {
    startableProcesses: vi.fn(async () => ({ type: 'success', data: [{ id: 'p-1', name: '请假 流程/A' }] })),
    getProcessDefinition: vi.fn(async () => ({
      type: 'success',
      data: { begin: { id: 'a-1', name: '开始', type: 'begin', position: '80,80' }, manualList: [], routeList: [] },
    })),
    saveProcessDefinition: H.save,
  },
}))

const importedCanvas: BpmnCanvasDefinition = {
  nodes: [
    { id: 'start-9', type: 'start', label: '新开始', x: 40, y: 40, w: 36, h: 36 },
    { id: 'end-9', type: 'end', label: '新结束', x: 300, y: 40, w: 36, h: 36 },
  ],
  edges: [{ id: 'flow-9', from: 'start-9', to: 'end-9' }],
}

let app: App | null = null
let host: HTMLElement

async function flush(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0))
  await nextTick()
}

function dropFile(input: HTMLInputElement, file: File): void {
  Object.defineProperty(input, 'files', { value: { 0: file, length: 1, item: () => file }, configurable: true })
  input.dispatchEvent(new Event('change'))
}

beforeEach(async () => {
  H.save.mockClear()
  app = createApp(ProcessBpmnView)
  host = document.createElement('div')
  document.body.appendChild(host)
  app.mount(host)
  await flush()
  const select = host.querySelector('[data-testid="bpmn-process-select"]') as HTMLSelectElement
  select.value = 'p-1'
  select.dispatchEvent(new Event('change'))
  await flush()
})

afterEach(() => {
  app?.unmount()
  app = null
  host.remove()
})

describe('ProcessBpmnView', () => {
  it('导入成功：画布替换并调用既有保存路径', async () => {
    const input = host.querySelector('[data-testid="bpmn-import-input"]') as HTMLInputElement
    dropFile(input, new File([exportBpmn(importedCanvas, { includeDiagram: true })], 'a.bpmn', { type: 'application/xml' }))
    await vi.waitFor(() => expect(H.save).toHaveBeenCalledTimes(1))
    const [processId, body] = H.save.mock.calls[0] as unknown as [string, Record<string, unknown>]
    expect(processId).toBe('p-1')
    expect(body.id).toBe('p-1')
    expect(body.name).toBe('请假 流程/A')
    expect((body.activities as Array<Record<string, unknown>>).length).toBe(2)
    expect(host.querySelector('[data-testid="bpmn-canvas-summary"]')?.textContent).toContain('2 个节点')
  })

  it('导入非法 XML：显示错误、画布不变、不保存', async () => {
    const before = host.querySelector('[data-testid="bpmn-canvas-summary"]')?.textContent
    const input = host.querySelector('[data-testid="bpmn-import-input"]') as HTMLInputElement
    dropFile(input, new File(['<not-bpmn />'], 'bad.bpmn', { type: 'application/xml' }))
    await vi.waitFor(() => expect(host.querySelector('[data-testid="bpmn-error"]')).not.toBeNull())
    expect(host.querySelector('[data-testid="bpmn-error"]')?.textContent).toContain('BPMN 导入拒绝元素')
    expect(host.querySelector('[data-testid="bpmn-canvas-summary"]')?.textContent).toBe(before)
    expect(H.save).not.toHaveBeenCalled()
  })

  it('导入后保存失败：明确提示已导入但保存失败，且保留已导入画布', async () => {
    H.save.mockRejectedValueOnce(new Error('网络断开'))
    const input = host.querySelector('[data-testid="bpmn-import-input"]') as HTMLInputElement
    dropFile(input, new File([exportBpmn(importedCanvas, { includeDiagram: true })], 'a.bpmn', { type: 'application/xml' }))
    await vi.waitFor(() => expect(H.save).toHaveBeenCalledTimes(1))
    await vi.waitFor(() => expect(host.querySelector('[data-testid="bpmn-page-error"]')).not.toBeNull())
    expect(host.querySelector('[data-testid="bpmn-page-error"]')?.textContent).toContain('已导入但保存失败')
    expect(host.querySelector('[data-testid="bpmn-canvas-summary"]')?.textContent).toContain('2 个节点')
  })
})
