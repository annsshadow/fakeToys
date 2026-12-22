// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment jsdom
/**
 * BPMN 2.0 导入测试：往返 golden（画布 A → export(含 DI) → import 深度等于 A）、
 * 手工 BPMN 样例导入，以及不支持元素/缺端点/非法条件的显式拒绝。
 */
import { describe, expect, it } from 'vitest'
import { type BpmnCanvasDefinition, exportBpmn } from './bpmn-export'
import { BpmnImportError, importBpmn, validateCanvas } from './bpmn-import'

const canvasA: BpmnCanvasDefinition = {
  nodes: [
    { id: 'start-1', type: 'start', label: '开始', x: 80, y: 80, w: 36, h: 36 },
    { id: 'approve-1', type: 'approval', label: '经理审批', x: 200, y: 60, w: 100, h: 80 },
    { id: 'decide-1', type: 'gate_xor', label: '金额判断', x: 360, y: 75, w: 50, h: 50 },
    { id: 'end-1', type: 'end', label: '结束', x: 500, y: 80, w: 36, h: 36 },
  ],
  edges: [
    { id: 'flow-1', from: 'start-1', to: 'approve-1' },
    {
      id: 'flow-2',
      from: 'approve-1',
      to: 'decide-1',
      label: '继续',
      waypoints: [
        { x: 300, y: 100 },
        { x: 360, y: 100 },
      ],
    },
    { id: 'flow-3', from: 'decide-1', to: 'end-1', condition: 'amount > 0' },
  ],
}

function bpmnDocument(body: string): string {
  return `<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
  id="Definitions_1" targetNamespace="http://bpmn.io/schema/bpmn">
  <bpmn:process id="Process_1" isExecutable="false">
${body}
  </bpmn:process>
</bpmn:definitions>`
}

describe('BPMN 2.0 导入（XML → 画布 JSON）', () => {
  it('往返 golden：画布 A → export(含 DI) → import 深度等于 A（含坐标、尺寸、条件、waypoints）', () => {
    const xml = exportBpmn(canvasA, { includeDiagram: true })
    expect(importBpmn(xml)).toEqual(canvasA)
  })

  it('手工 BPMN 样例导入：节点默认网格排布，条件表达式还原', () => {
    const xml = bpmnDocument(`
    <bpmn:startEvent id="start" name="开始" />
    <bpmn:userTask id="approve" name="审批" />
    <bpmn:exclusiveGateway id="gw" name="判断" />
    <bpmn:endEvent id="end" name="结束" />
    <bpmn:sequenceFlow id="f1" sourceRef="start" targetRef="approve" />
    <bpmn:sequenceFlow id="f2" sourceRef="approve" targetRef="gw" />
    <bpmn:sequenceFlow id="f3" sourceRef="gw" targetRef="end" name="通过">
      <bpmn:conditionExpression xsi:type="bpmn:tFormalExpression">ok == true</bpmn:conditionExpression>
    </bpmn:sequenceFlow>`)
    expect(importBpmn(xml)).toEqual({
      nodes: [
        { id: 'start', type: 'start', x: 80, y: 80, label: '开始' },
        { id: 'approve', type: 'approval', x: 260, y: 80, label: '审批' },
        { id: 'gw', type: 'gate_xor', x: 440, y: 80, label: '判断' },
        { id: 'end', type: 'end', x: 620, y: 80, label: '结束' },
      ],
      edges: [
        { id: 'f1', from: 'start', to: 'approve' },
        { id: 'f2', from: 'approve', to: 'gw' },
        { id: 'f3', from: 'gw', to: 'end', label: '通过', condition: 'ok == true' },
      ],
    })
  })

  it('未知元素显式拒绝，错误带元素 id 与原因', () => {
    const xml = bpmnDocument('    <bpmn:subProcess id="sp-1" />')
    expect(() => importBpmn(xml)).toThrowError(BpmnImportError)
    expect(() => importBpmn(xml)).toThrowError(/sp-1/)
    expect(() => importBpmn(xml)).toThrowError(/不支持的 BPMN 元素「bpmn:subProcess」/)
  })

  it('sequenceFlow 缺 sourceRef/targetRef 时拒绝', () => {
    expect(() => importBpmn(bpmnDocument('    <bpmn:sequenceFlow id="flow-x" targetRef="start" />'))).toThrowError(
      /flow-x.*缺少 sourceRef/,
    )
    expect(() => importBpmn(bpmnDocument('    <bpmn:sequenceFlow id="flow-y" sourceRef="start" />'))).toThrowError(
      /flow-y.*缺少 targetRef/,
    )
  })

  it('sequenceFlow 端点引用不存在的节点时拒绝', () => {
    const xml = bpmnDocument(`
    <bpmn:startEvent id="start" />
    <bpmn:sequenceFlow id="flow-z" sourceRef="start" targetRef="ghost" />`)
    expect(() => importBpmn(xml)).toThrowError(/flow-z.*targetRef「ghost」不存在/)
  })

  it('conditionExpression 非法（xsi:type 不对）时拒绝', () => {
    const xml = bpmnDocument(`
    <bpmn:startEvent id="start" />
    <bpmn:endEvent id="end" />
    <bpmn:sequenceFlow id="flow-c" sourceRef="start" targetRef="end">
      <bpmn:conditionExpression xsi:type="bpmn:tScript">bad()</bpmn:conditionExpression>
    </bpmn:sequenceFlow>`)
    expect(() => importBpmn(xml)).toThrowError(/flow-c.*xsi:type/)
  })

  it('元素 id 重复时拒绝', () => {
    const xml = bpmnDocument(`
    <bpmn:startEvent id="dup" />
    <bpmn:endEvent id="dup" />`)
    expect(() => importBpmn(xml)).toThrowError(/dup.*id 重复/)
  })

  it('导入携带未知扩展与健康问题时在结果里给出 warnings', () => {
    const xml = bpmnDocument(`
    <bpmn:startEvent id="start" />
    <bpmn:exclusiveGateway id="gw">
      <bpmn:extensionElements xmlns:oa4="http://oa4rust.local/schema/bpmn/extension">
        <oa4:unknown flag="x" />
      </bpmn:extensionElements>
    </bpmn:exclusiveGateway>`)
    const result = importBpmn(xml)
    expect(result.warnings?.map((warning) => warning.code)).toEqual(
      expect.arrayContaining(['unknown-extension', 'gateway-without-outgoing', 'isolated-node']),
    )
  })
})

describe('画布健康检查 validateCanvas', () => {
  it('报告重复节点 id、悬空连线、网关无出边、孤立节点', () => {
    const warnings = validateCanvas({
      nodes: [
        { id: 'a', type: 'start', x: 0, y: 0 },
        { id: 'a', type: 'task', x: 80, y: 0 },
        { id: 'g', type: 'gate_xor', x: 160, y: 0 },
        { id: 'lone', type: 'task', x: 240, y: 0 },
      ],
      edges: [{ id: 'e1', from: 'a', to: 'ghost' }],
    })
    expect(warnings.map((warning) => warning.code)).toEqual(
      expect.arrayContaining(['duplicate-node-id', 'dangling-edge', 'gateway-without-outgoing', 'isolated-node']),
    )
  })

  it('健康画布没有告警', () => {
    expect(validateCanvas(canvasA)).toEqual([])
  })
})

const OA4 = 'xmlns:oa4="http://oa4rust.local/schema/bpmn/extension"'

function diDocument(body: string, diagram: string): string {
  return `<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI" xmlns:dc="http://www.omg.org/spec/DD/20100524/DC" xmlns:di="http://www.omg.org/spec/DD/20100524/DI" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" id="d">
  <bpmn:process id="p">
${body}
  </bpmn:process>
  ${diagram}
</bpmn:definitions>`
}

describe('BPMN 2.0 导入：非法输入与扩展字段边界', () => {
  it('元素缺少 id 时拒绝', () => {
    expect(() => importBpmn(bpmnDocument('    <bpmn:startEvent />'))).toThrowError(/<无 id>.*缺少 id/)
  })

  it('XML 解析失败时拒绝', () => {
    expect(() => importBpmn('<bpmn:definitions')).toThrowError(/XML 解析失败/)
  })

  it('process 数量不为 1 时拒绝（0 个与 2 个）', () => {
    const none = `<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="d" />`
    expect(() => importBpmn(none)).toThrowError(/必须恰好包含一个 bpmn:process，实际 0/)
    const two = `<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="d"><bpmn:process id="p1" /><bpmn:process id="p2" /></bpmn:definitions>`
    expect(() => importBpmn(two)).toThrowError(/必须恰好包含一个 bpmn:process，实际 2/)
  })

  it('process 下非 BPMN 命名空间子元素与不支持子元素均拒绝', () => {
    expect(() => importBpmn(bpmnDocument(`    <oa4:field xmlns:oa4="http://oa4rust.local/schema/bpmn/extension" name="x" />`))).toThrowError(/不支持的元素/)
    expect(() => importBpmn(bpmnDocument('    <bpmn:startEvent id="s"><bpmn:conditionalEventDefinition /></bpmn:startEvent>'))).toThrowError(/s.*不支持的子元素/)
  })

  it('documentation/incoming/outgoing 辅助元素被忽略并汇总告警', () => {
    const xml = bpmnDocument(`
    <bpmn:documentation>流程说明</bpmn:documentation>
    <bpmn:startEvent id="s"><bpmn:outgoing>f1</bpmn:outgoing></bpmn:startEvent>
    <bpmn:endEvent id="e"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f1" sourceRef="s" targetRef="e" />`)
    const result = importBpmn(xml)
    expect(result.nodes.map((node) => node.id)).toEqual(['s', 'e'])
    expect(result.warnings).toContainEqual({
      code: 'ignored-elements',
      message: '忽略了 3 个 BPMN 辅助元素（documentation/incoming/outgoing）',
    })
  })

  it('sequenceFlow 的子元素校验：documentation 可跳过，重复条件/条件带子元素/空条件/其他子元素均拒绝', () => {
    const withDoc = bpmnDocument(`
    <bpmn:startEvent id="s" />
    <bpmn:endEvent id="e" />
    <bpmn:sequenceFlow id="f" sourceRef="s" targetRef="e">
      <bpmn:documentation>说明</bpmn:documentation>
      <bpmn:conditionExpression xsi:type="bpmn:tFormalExpression">x &gt; 1</bpmn:conditionExpression>
    </bpmn:sequenceFlow>`)
    expect(importBpmn(withDoc).edges[0].condition).toBe('x > 1')

    const wrap = (inner: string) =>
      bpmnDocument(`
    <bpmn:startEvent id="s" />
    <bpmn:endEvent id="e" />
    <bpmn:sequenceFlow id="f" sourceRef="s" targetRef="e">${inner}</bpmn:sequenceFlow>`)
    const cond = '<bpmn:conditionExpression xsi:type="bpmn:tFormalExpression">ok</bpmn:conditionExpression>'
    expect(() => importBpmn(wrap(cond + cond))).toThrowError(/重复的 conditionExpression/)
    expect(() =>
      importBpmn(wrap('<bpmn:conditionExpression xsi:type="bpmn:tFormalExpression"><bpmn:x /></bpmn:conditionExpression>')),
    ).toThrowError(/不能包含子元素/)
    expect(() => importBpmn(wrap('<bpmn:conditionExpression xsi:type="bpmn:tFormalExpression">   </bpmn:conditionExpression>'))).toThrowError(/内容为空/)
    expect(() => importBpmn(wrap('<bpmn:extensionElements />'))).toThrowError(/不支持子元素/)
  })

  it('sequenceFlow 的 sourceRef 指向不存在节点时拒绝', () => {
    const xml = bpmnDocument(`
    <bpmn:endEvent id="e" />
    <bpmn:sequenceFlow id="f" sourceRef="ghost" targetRef="e" />`)
    expect(() => importBpmn(xml)).toThrowError(/f.*sourceRef「ghost」不存在/)
  })

  it('oa4:field 扩展字段按类型还原（string/number/boolean/null/json）', () => {
    const xml = bpmnDocument(`
    <bpmn:startEvent id="s">
      <bpmn:extensionElements ${OA4}>
        <oa4:field name="title" type="string">你好</oa4:field>
        <oa4:field name="score" type="number">42.5</oa4:field>
        <oa4:field name="ok" type="boolean">true</oa4:field>
        <oa4:field name="off" type="boolean">false</oa4:field>
        <oa4:field name="nothing" type="null" />
        <oa4:field name="meta" type="json">{"a":[1,2]}</oa4:field>
      </bpmn:extensionElements>
    </bpmn:startEvent>`)
    const node = importBpmn(xml).nodes[0] as Record<string, unknown>
    expect(node).toMatchObject({ title: '你好', score: 42.5, ok: true, off: false, nothing: null, meta: { a: [1, 2] } })
    expect(node._extensions).toBeUndefined()
  })

  it('oa4:field 非法值/未知类型/重复字段时拒绝', () => {
    const field = (attrs: string, text = '') =>
      bpmnDocument(`
    <bpmn:startEvent id="s">
      <bpmn:extensionElements ${OA4}><oa4:field name="v" ${attrs}>${text}</oa4:field></bpmn:extensionElements>
    </bpmn:startEvent>`)
    expect(() => importBpmn(field('type="number"', 'abc'))).toThrowError(/扩展字段「v」不是合法数字/)
    expect(() => importBpmn(field('type="boolean"', 'yes'))).toThrowError(/扩展字段「v」不是合法布尔值/)
    expect(() => importBpmn(field('type="json"', '{bad'))).toThrowError(/扩展字段「v」不是合法 JSON/)
    expect(() => importBpmn(field('type="date"', '2026-01-01'))).toThrowError(/类型「date」不支持/)
    const dup = bpmnDocument(`
    <bpmn:startEvent id="s">
      <bpmn:extensionElements ${OA4}><oa4:field name="v">a</oa4:field><oa4:field name="v">b</oa4:field></bpmn:extensionElements>
    </bpmn:startEvent>`)
    expect(() => importBpmn(dup)).toThrowError(/重复字段「v」/)
  })

  it('validateCanvas 报告连线起点不存在', () => {
    const warnings = validateCanvas({
      nodes: [{ id: 'a', type: 'start', x: 0, y: 0 }],
      edges: [{ id: 'e1', from: 'ghost', to: 'a' }],
    })
    expect(warnings).toContainEqual({ code: 'dangling-edge', elementId: 'e1', message: '连线「e1」起点「ghost」不存在' })
  })
})

describe('BPMN 2.0 导入：BPMN DI 校验', () => {
  const body = '    <bpmn:startEvent id="s" />\n    <bpmn:endEvent id="e" />\n    <bpmn:sequenceFlow id="f" sourceRef="s" targetRef="e" />'
  const shape = (inner: string) => `<bpmndi:BPMNShape id="sh" bpmnElement="s">${inner}</bpmndi:BPMNShape>`
  const bounds = '<dc:Bounds x="1" y="2" width="3" height="4" />'
  const diagram = (inner: string) => `<bpmndi:BPMNDiagram id="dg"><bpmndi:BPMNPlane id="pl" bpmnElement="p">${inner}</bpmndi:BPMNPlane></bpmndi:BPMNDiagram>`

  it('BPMNShape 的 Bounds 属性不是数字时拒绝', () => {
    const xml = diDocument(body, diagram(shape('<dc:Bounds x="bad" y="0" width="10" height="10" />')))
    expect(() => importBpmn(xml)).toThrowError(/属性「x」不是合法数字：「bad」/)
  })

  it('BPMNShape 引用不存在节点 / 重复 BPMNShape / 不支持子元素 / 缺 Bounds 均拒绝', () => {
    expect(() => importBpmn(diDocument(body, diagram('<bpmndi:BPMNShape id="sh" bpmnElement="ghost">' + bounds + '</bpmndi:BPMNShape>')))).toThrowError(/引用的节点「ghost」不存在/)
    expect(() => importBpmn(diDocument(body, diagram(shape(bounds) + shape(bounds))))).toThrowError(/有重复的 BPMNShape/)
    expect(() => importBpmn(diDocument(body, diagram(shape('<bpmn:documentation>x</bpmn:documentation>'))))).toThrowError(/BPMNShape 不支持子元素/)
    expect(() => importBpmn(diDocument(body, diagram(shape(''))))).toThrowError(/缺少 dc:Bounds/)
  })

  it('BPMNEdge 引用不存在连线 / 重复 BPMNEdge / 不支持子元素均拒绝', () => {
    const edge = (inner: string) => `<bpmndi:BPMNEdge id="ed" bpmnElement="f">${inner}</bpmndi:BPMNEdge>`
    expect(() => importBpmn(diDocument(body, diagram('<bpmndi:BPMNEdge id="ed" bpmnElement="ghost"><di:waypoint x="0" y="0" /></bpmndi:BPMNEdge>')))).toThrowError(/引用的连线「ghost」不存在/)
    expect(() => importBpmn(diDocument(body, diagram(edge('<di:waypoint x="0" y="0" />') + edge('<di:waypoint x="1" y="1" />'))))).toThrowError(/有重复的 BPMNEdge/)
    expect(() => importBpmn(diDocument(body, diagram(edge('<bpmn:documentation>x</bpmn:documentation>'))))).toThrowError(/BPMNEdge 不支持子元素/)
  })

  it('BPMNDiagram / BPMNPlane / definitions 的不支持子元素均拒绝', () => {
    expect(() => importBpmn(diDocument(body, '<bpmndi:BPMNDiagram id="dg"><bpmndi:BPMNLabel id="l" /></bpmndi:BPMNDiagram>'))).toThrowError(/BPMNDiagram 不支持子元素/)
    expect(() => importBpmn(diDocument(body, diagram('<bpmn:task id="t" />')))).toThrowError(/BPMNPlane 不支持子元素/)
    expect(() => importBpmn(diDocument(body, diagram('<bpmndi:BPMNLabel id="l" />')))).toThrowError(/BPMNPlane 不支持子元素/)
    const extra = `<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="d"><bpmn:process id="p" /><bpmn:collaboration id="c" /></bpmn:definitions>`
    expect(() => importBpmn(extra)).toThrowError(/definitions 不支持子元素/)
  })
})
