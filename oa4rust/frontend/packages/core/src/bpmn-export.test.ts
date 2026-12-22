// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment jsdom
/**
 * bpmn-export 的 golden 测试：XML 先经 DOMParser 解析成元素树，再逐元素比较
 * （标签、属性集合、直接文本、子元素），因此缩进/自闭合写法等空白差异不会伪红。
 */
import { describe, expect, it } from 'vitest'
import { type BpmnCanvasDefinition, UnsupportedBpmnElementError, exportBpmn } from './bpmn-export'

interface CanonicalElement {
  name: string
  attributes: Array<[string, string]>
  text: string
  children: CanonicalElement[]
}

function canonicalElement(element: Element): CanonicalElement {
  const attributes = Array.from(element.attributes)
    .map((attribute): [string, string] => [attribute.name, attribute.value])
    .sort(([left], [right]) => left.localeCompare(right))
  const text = Array.from(element.childNodes)
    .filter((child) => child.nodeType === 3)
    .map((child) => (child.textContent ?? '').trim())
    .filter(Boolean)
    .join(' ')
  return { name: element.tagName, attributes, text, children: Array.from(element.children).map(canonicalElement) }
}

function canonicalXml(xml: string): CanonicalElement {
  const document = new DOMParser().parseFromString(xml, 'application/xml')
  const parseError = document.querySelector('parsererror')
  if (parseError) throw new Error(`XML 解析失败：${parseError.textContent ?? ''}`)
  return canonicalElement(document.documentElement)
}

const serialCanvas: BpmnCanvasDefinition = {
  nodes: [
    { id: 'start-1', type: 'start', label: '开始', x: 80, y: 80 },
    { id: 'approve-1', type: 'approval', label: '经理审批', x: 260, y: 80 },
    { id: 'end-1', type: 'end', label: '结束', x: 440, y: 80 },
  ],
  edges: [
    { id: 'flow-1', from: 'start-1', to: 'approve-1' },
    { id: 'flow-2', from: 'approve-1', to: 'end-1' },
  ],
}

const serialGolden = `<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
  id="Definitions_1" targetNamespace="http://bpmn.io/schema/bpmn">
  <bpmn:process id="Process_1" isExecutable="false">
    <bpmn:startEvent id="start-1" name="开始" />
    <bpmn:userTask id="approve-1" name="经理审批" />
    <bpmn:endEvent id="end-1" name="结束" />
    <bpmn:sequenceFlow id="flow-1" sourceRef="start-1" targetRef="approve-1" />
    <bpmn:sequenceFlow id="flow-2" sourceRef="approve-1" targetRef="end-1" />
  </bpmn:process>
</bpmn:definitions>
`

const gatewayCanvas: BpmnCanvasDefinition = {
  nodes: [
    { id: 'start-1', type: 'start', label: '开始', x: 80, y: 80 },
    { id: 'decide-1', type: 'gate_xor', label: '金额判断', x: 240, y: 80 },
    { id: 'approve-1', type: 'approval', label: '主管审批', x: 400, y: 20 },
    { id: 'approve-2', type: 'approval', label: '总监审批', x: 400, y: 140 },
    { id: 'join-1', type: 'gate_xor', label: '汇合', x: 560, y: 80 },
    { id: 'end-1', type: 'end', label: '结束', x: 720, y: 80 },
  ],
  edges: [
    { id: 'flow-1', from: 'start-1', to: 'decide-1' },
    { id: 'flow-2', from: 'decide-1', to: 'approve-1', label: '小额', condition: 'amount < 1000' },
    { id: 'flow-3', from: 'decide-1', to: 'approve-2', label: '大额', condition: 'amount >= 1000' },
    { id: 'flow-4', from: 'approve-1', to: 'join-1' },
    { id: 'flow-5', from: 'approve-2', to: 'join-1' },
    { id: 'flow-6', from: 'join-1', to: 'end-1' },
  ],
}

const gatewayGolden = `<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
  id="Definitions_1" targetNamespace="http://bpmn.io/schema/bpmn">
  <bpmn:process id="Process_1" isExecutable="false">
    <bpmn:startEvent id="start-1" name="开始" />
    <bpmn:exclusiveGateway id="decide-1" name="金额判断" />
    <bpmn:userTask id="approve-1" name="主管审批" />
    <bpmn:userTask id="approve-2" name="总监审批" />
    <bpmn:exclusiveGateway id="join-1" name="汇合" />
    <bpmn:endEvent id="end-1" name="结束" />
    <bpmn:sequenceFlow id="flow-1" sourceRef="start-1" targetRef="decide-1" />
    <bpmn:sequenceFlow id="flow-2" name="小额" sourceRef="decide-1" targetRef="approve-1">
      <bpmn:conditionExpression xsi:type="bpmn:tFormalExpression">amount &lt; 1000</bpmn:conditionExpression>
    </bpmn:sequenceFlow>
    <bpmn:sequenceFlow id="flow-3" name="大额" sourceRef="decide-1" targetRef="approve-2">
      <bpmn:conditionExpression xsi:type="bpmn:tFormalExpression">amount &gt;= 1000</bpmn:conditionExpression>
    </bpmn:sequenceFlow>
    <bpmn:sequenceFlow id="flow-4" sourceRef="approve-1" targetRef="join-1" />
    <bpmn:sequenceFlow id="flow-5" sourceRef="approve-2" targetRef="join-1" />
    <bpmn:sequenceFlow id="flow-6" sourceRef="join-1" targetRef="end-1" />
  </bpmn:process>
</bpmn:definitions>
`

describe('BPMN 2.0 导出（画布 JSON → XML）', () => {
  it('简单串行画布导出与 golden 逐元素一致', () => {
    expect(canonicalXml(exportBpmn(serialCanvas))).toEqual(canonicalXml(serialGolden))
  })

  it('含网关分支的画布导出与 golden 逐元素一致（含条件表达式转义）', () => {
    expect(canonicalXml(exportBpmn(gatewayCanvas))).toEqual(canonicalXml(gatewayGolden))
  })

  it('不支持的节点类型显式拒绝，错误带元素 id 与原因', () => {
    const canvas: BpmnCanvasDefinition = { nodes: [{ id: 'sub-1', type: 'subprocess' }], edges: [] }
    expect(() => exportBpmn(canvas)).toThrowError(UnsupportedBpmnElementError)
    expect(() => exportBpmn(canvas)).toThrowError(/sub-1/)
    expect(() => exportBpmn(canvas)).toThrowError(/不支持的节点类型「subprocess」/)
  })

  it('连线引用不存在的节点时拒绝，而不是静默丢线', () => {
    const canvas: BpmnCanvasDefinition = {
      nodes: [{ id: 'start-1', type: 'start' }],
      edges: [{ id: 'flow-x', from: 'start-1', to: 'ghost' }],
    }
    expect(() => exportBpmn(canvas)).toThrowError(/flow-x/)
    expect(() => exportBpmn(canvas)).toThrowError(/连线终点「ghost」不存在/)
  })

  it('元素 id 重复或为空时拒绝', () => {
    expect(() =>
      exportBpmn({
        nodes: [
          { id: 'n-1', type: 'start' },
          { id: 'n-1', type: 'end' },
        ],
        edges: [],
      }),
    ).toThrowError(/n-1.*id 重复/)
    expect(() => exportBpmn({ nodes: [{ id: '', type: 'start' }], edges: [] })).toThrowError(/空 id/)
  })

  it('名称与条件里的 XML 特殊字符被正确转义', () => {
    const xml = exportBpmn({
      nodes: [{ id: 'n-1', type: 'task', label: 'A & B <C>' }],
      edges: [{ id: 'f-1', from: 'n-1', to: 'n-1', condition: "x < 1 && y > 2" }],
    })
    const document = new DOMParser().parseFromString(xml, 'application/xml')
    expect(document.querySelector('parsererror')).toBeNull()
    expect(document.getElementsByTagName('bpmn:task')[0].getAttribute('name')).toBe('A & B <C>')
    expect(document.getElementsByTagName('bpmn:conditionExpression')[0].textContent).toBe('x < 1 && y > 2')
  })
})
