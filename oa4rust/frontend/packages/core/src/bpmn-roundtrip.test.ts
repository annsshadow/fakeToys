// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment jsdom
/**
 * 导入/导出往返：同一画布 JSON → exportBpmn(含 DI) → importBpmn → 再 export，
 * 用 DOM 解析比较两次 XML 的节点/网关/连线语义（不比字符串）。
 */
import { describe, expect, it } from 'vitest'
import { type BpmnCanvasDefinition, exportBpmn } from './bpmn-export'
import { importBpmn } from './bpmn-import'

const BPMN_NS = 'http://www.omg.org/spec/BPMN/20100524/MODEL'

const canvas: BpmnCanvasDefinition = {
  nodes: [
    { id: 'start', type: 'start', label: '开始', x: 80, y: 80, w: 36, h: 36 },
    { id: 'approve', type: 'approval', label: '经理审批', x: 200, y: 60, w: 100, h: 80 },
    { id: 'xor', type: 'gate_xor', label: '通过？', x: 360, y: 75, w: 50, h: 50 },
    { id: 'and', type: 'gate_and', label: '并行处理', x: 360, y: 200, w: 50, h: 50 },
    { id: 'task', type: 'task', label: '归档', x: 520, y: 60, w: 100, h: 80 },
    { id: 'end', type: 'end', label: '结束', x: 700, y: 80, w: 36, h: 36 },
  ],
  edges: [
    { id: 'f1', from: 'start', to: 'approve' },
    { id: 'f2', from: 'approve', to: 'xor' },
    { id: 'f3', from: 'xor', to: 'task', label: '通过', condition: '${days > 3}' },
    { id: 'f4', from: 'xor', to: 'and', label: '驳回' },
    { id: 'f5', from: 'and', to: 'task' },
    { id: 'f6', from: 'task', to: 'end' },
  ],
}

interface NodeModel {
  id: string | null
  tag: string
  name: string | null
}

interface FlowModel {
  id: string | null
  from: string | null
  to: string | null
  name: string | null
  condition: string | null
}

/** 用 DOM 解析出 process 内的节点（含网关的具体 BPMN 标签）与连线语义。 */
function processModel(xml: string): { nodes: NodeModel[]; flows: FlowModel[] } {
  const document = new DOMParser().parseFromString(xml, 'application/xml')
  expect(document.querySelector('parsererror')?.textContent ?? '').toBe('')
  const process = document.getElementsByTagNameNS(BPMN_NS, 'process')[0]
  expect(process).toBeTruthy()
  const children = Array.from(process.children)
  const nodes = children
    .filter((element) => element.namespaceURI === BPMN_NS && element.localName !== 'sequenceFlow' && element.localName !== 'documentation')
    .map((element) => ({ id: element.getAttribute('id'), tag: element.localName, name: element.getAttribute('name') }))
    .sort((a, b) => (a.id ?? '').localeCompare(b.id ?? ''))
  const flows = children
    .filter((element) => element.localName === 'sequenceFlow')
    .map((element) => ({
      id: element.getAttribute('id'),
      from: element.getAttribute('sourceRef'),
      to: element.getAttribute('targetRef'),
      name: element.getAttribute('name'),
      condition: Array.from(element.children).find((child) => child.localName === 'conditionExpression')?.textContent ?? null,
    }))
    .sort((a, b) => (a.id ?? '').localeCompare(b.id ?? ''))
  return { nodes, flows }
}

describe('BPMN 导入/导出往返', () => {
  it('export → import → export 后节点/网关/连线语义等价（DOM 比较）', () => {
    const firstXml = exportBpmn(canvas, { includeDiagram: true })
    const imported = importBpmn(firstXml)

    // 画布类型往返：并行网关归一为 gate_and（导出时 parallelGateway 与其同义）。
    expect(imported.nodes.map((node) => [node.id, node.type]).sort()).toEqual(
      canvas.nodes.map((node) => [node.id, node.type]).sort(),
    )
    expect(imported.edges.map((edge) => [edge.id, edge.from, edge.to]).sort()).toEqual(
      canvas.edges.map((edge) => [edge.id, edge.from, edge.to]).sort(),
    )

    const secondXml = exportBpmn(imported, { includeDiagram: true })
    expect(processModel(secondXml)).toEqual(processModel(firstXml))

    // 网关标签明确：互斥网关与并行网关都保留为各自的 BPMN 元素。
    const tags = processModel(secondXml).nodes.map((node) => node.tag)
    expect(tags).toEqual(expect.arrayContaining(['exclusiveGateway', 'parallelGateway']))
  })
})
