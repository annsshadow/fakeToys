// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * BPMN 2.0 导出：自有流程画布 JSON → BPMN 2.0 XML（纯函数，不接 UI）。
 *
 * 画布结构来自 desktop 的 process-definition.ts：
 * - 节点：{ id, type, label?, x, y, ... }，type 是画布显示类型（start/task/approval/gate_xor/...）
 * - 连线：{ id, from, to, label?, condition? }
 *
 * 只导出可无损表达的元素；不支持的自定义构造（子流程、定时器、脚本、合并网关等）
 * 一律抛 UnsupportedBpmnElementError（带元素 id 与原因），绝不静默丢弃。
 * 坐标 x/y 目前不导出（BPMN DI 属于可选图示交换，本模块只产出语义模型）。
 */

export interface BpmnCanvasNode {
  id: string
  type: string
  label?: string
  [key: string]: unknown
}

export interface BpmnCanvasEdge {
  id: string
  from: string
  to: string
  label?: string
  condition?: string
  [key: string]: unknown
}

export interface BpmnCanvasDefinition {
  nodes: BpmnCanvasNode[]
  edges: BpmnCanvasEdge[]
}

/** 画布元素无法无损映射到 BPMN 时抛出；message 同时带元素 id 与原因。 */
export class UnsupportedBpmnElementError extends Error {
  readonly elementId: string

  constructor(elementId: string, reason: string) {
    super(`BPMN 导出拒绝元素「${elementId}」：${reason}`)
    this.name = 'UnsupportedBpmnElementError'
    this.elementId = elementId
  }
}

const BPMN_NAMESPACE = 'http://www.omg.org/spec/BPMN/20100524/MODEL'
const XSI_NAMESPACE = 'http://www.w3.org/2001/XMLSchema-instance'

/**
 * 画布节点类型 → BPMN 流元素。
 *
 * 只收录有确定语义的映射：审批（approval）是需要人办理的 userTask，普通任务（task）
 * 是抽象 task；异或/并行网关同名映射。其余类型（gate_or/merge/subprocess/timer/
 * script/service/invoke/publish/cancel...）没有单义的 BPMN 对应，显式拒绝。
 */
const NODE_TAG: Readonly<Record<string, string>> = {
  start: 'bpmn:startEvent',
  end: 'bpmn:endEvent',
  task: 'bpmn:task',
  approval: 'bpmn:userTask',
  gate_xor: 'bpmn:exclusiveGateway',
  gate_and: 'bpmn:parallelGateway',
  parallel: 'bpmn:parallelGateway',
}

function escapeXml(value: string): string {
  return value
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&apos;')
}

function nameAttribute(label: unknown): string {
  return typeof label === 'string' && label ? ` name="${escapeXml(label)}"` : ''
}

function assertUniqueIds(ids: readonly string[]): void {
  const seen = new Set<string>()
  for (const id of ids) {
    if (!id) throw new UnsupportedBpmnElementError('<空 id>', '元素 id 不能为空')
    if (seen.has(id)) throw new UnsupportedBpmnElementError(id, '元素 id 重复')
    seen.add(id)
  }
}

/**
 * 把画布定义导出为 BPMN 2.0 XML 字符串。
 *
 * 输出是确定性的：definitions/process 使用固定 id，节点与连线按输入数组顺序排列。
 */
export function exportBpmn(definition: BpmnCanvasDefinition): string {
  assertUniqueIds([...definition.nodes.map((node) => node.id), ...definition.edges.map((edge) => edge.id)])
  const nodeIds = new Set(definition.nodes.map((node) => node.id))

  const lines = [
    '<?xml version="1.0" encoding="UTF-8"?>',
    `<bpmn:definitions xmlns:bpmn="${BPMN_NAMESPACE}" xmlns:xsi="${XSI_NAMESPACE}" id="Definitions_1" ` +
      'targetNamespace="http://bpmn.io/schema/bpmn">',
    '  <bpmn:process id="Process_1" isExecutable="false">',
  ]

  for (const node of definition.nodes) {
    const tag = NODE_TAG[node.type]
    if (!tag) throw new UnsupportedBpmnElementError(node.id, `不支持的节点类型「${node.type}」`)
    lines.push(`    <${tag} id="${escapeXml(node.id)}"${nameAttribute(node.label)} />`)
  }

  for (const edge of definition.edges) {
    if (!nodeIds.has(edge.from)) {
      throw new UnsupportedBpmnElementError(edge.id, `连线起点「${edge.from}」不存在`)
    }
    if (!nodeIds.has(edge.to)) {
      throw new UnsupportedBpmnElementError(edge.id, `连线终点「${edge.to}」不存在`)
    }
    const open = `    <bpmn:sequenceFlow id="${escapeXml(edge.id)}"${nameAttribute(edge.label)} ` +
      `sourceRef="${escapeXml(edge.from)}" targetRef="${escapeXml(edge.to)}"`
    if (typeof edge.condition === 'string' && edge.condition) {
      lines.push(`${open}>`)
      lines.push(
        '      <bpmn:conditionExpression xsi:type="bpmn:tFormalExpression">' +
          `${escapeXml(edge.condition)}</bpmn:conditionExpression>`,
      )
      lines.push('    </bpmn:sequenceFlow>')
    } else {
      lines.push(`${open} />`)
    }
  }

  lines.push('  </bpmn:process>', '</bpmn:definitions>')
  return `${lines.join('\n')}\n`
}
