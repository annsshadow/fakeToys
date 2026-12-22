// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 流程 BPMN 页面：真挂载视图，验证导入成功后仅替换本地画布并明示未落库
 * （后端 designer/save 端点已随安全整改下线），导入非法 XML 时显示错误且画布不变。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, type App } from 'vue'
import { exportBpmn, type BpmnCanvasDefinition } from '../../../../packages/core/src/bpmn-export'
import ProcessBpmnView from './ProcessBpmnView.vue'

vi.mock('../../../../packages/apis/src/domainFacades', () => ({
  processStartService: {
    startableProcesses: vi.fn(async () => ({ type: 'success', data: [{ id: 'p-1', name: '请假 流程/A' }] })),
    getProcessDefinition: vi.fn(async () => ({
      type: 'success',
      data: { begin: { id: 'a-1', name: '开始', type: 'begin', position: '80,80' }, manualList: [], routeList: [] },
    })),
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
  it('导入成功：画布替换，并明确提示仅本地预览未落库', async () => {
    const input = host.querySelector('[data-testid="bpmn-import-input"]') as HTMLInputElement
    dropFile(input, new File([exportBpmn(importedCanvas, { includeDiagram: true })], 'a.bpmn', { type: 'application/xml' }))
    await vi.waitFor(() => expect(host.querySelector('[data-testid="bpmn-canvas-summary"]')?.textContent).toContain('2 个节点'))
    expect(host.querySelector('[data-testid="bpmn-notice"]')?.textContent).toContain('未落库')
    expect(host.querySelector('[data-testid="bpmn-page-error"]')).toBeNull()
  })

  it('导入非法 XML：显示错误、画布不变、不保存', async () => {
    const before = host.querySelector('[data-testid="bpmn-canvas-summary"]')?.textContent
    const input = host.querySelector('[data-testid="bpmn-import-input"]') as HTMLInputElement
    dropFile(input, new File(['<not-bpmn />'], 'bad.bpmn', { type: 'application/xml' }))
    await vi.waitFor(() => expect(host.querySelector('[data-testid="bpmn-error"]')).not.toBeNull())
    expect(host.querySelector('[data-testid="bpmn-error"]')?.textContent).toContain('BPMN 导入拒绝元素')
    expect(host.querySelector('[data-testid="bpmn-canvas-summary"]')?.textContent).toBe(before)
    expect(host.querySelector('[data-testid="bpmn-notice"], [data-testid="bpmn-error"]')?.textContent).toContain('BPMN 导入拒绝元素')
  })

})
