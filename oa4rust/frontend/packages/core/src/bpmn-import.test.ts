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
