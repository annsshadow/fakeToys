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
 * 坐标 x/y 默认不导出（BPMN DI 属于可选图示交换）；传 `{ includeDiagram: true }`
 * 时附带标准 BPMN DI（形状坐标/尺寸与连线 waypoints），供 bpmn-import 往返还原。
 */

export interface BpmnWaypoint {
  x: number
  y: number
}

export interface BpmnCanvasNode {
  id: string
  type: string
  label?: string
  x?: number
  y?: number
  w?: number
  h?: number
  /** 导入时保留的未知 extensionElements 原始 XML。 */
  _extensions?: BpmnUnknownExtension[]
  [key: string]: unknown
}

/** 未知的 BPMN 扩展元素：保留限定名与原始 XML，导出时原样回写。 */
export interface BpmnUnknownExtension {
  /** 限定名（如 oa4:unknown）。 */
  name: string
  /** 元素本身的序列化 XML（含必要的命名空间声明）。 */
  xml: string
}

export interface BpmnCanvasEdge {
  id: string
  from: string
  to: string
  label?: string
  condition?: string
  waypoints?: BpmnWaypoint[]
  [key: string]: unknown
}

export interface BpmnCanvasDefinition {
  nodes: BpmnCanvasNode[]
  edges: BpmnCanvasEdge[]
}

export interface BpmnExportOptions {
  /** 是否附带 BPMN DI（坐标/尺寸/waypoints）；默认 false，只输出语义模型。 */
  includeDiagram?: boolean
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
const BPMNDI_NAMESPACE = 'http://www.omg.org/spec/BPMN/20100524/DI'
const DC_NAMESPACE = 'http://www.omg.org/spec/DD/20100524/DC'
const DI_NAMESPACE = 'http://www.omg.org/spec/DD/20100524/DI'
const XSI_NAMESPACE = 'http://www.w3.org/2001/XMLSchema-instance'
/** oa4 业务扩展命名空间：节点级业务字段以 oa4:field 承载。 */
const OA4_EXTENSION_NAMESPACE = 'http://oa4rust.local/schema/bpmn/extension'

/** 已由 BPMN 语义/图示承载的节点键；其余键都作为业务字段写入 extensionElements。 */
const CORE_NODE_KEYS = new Set(['id', 'type', 'label', 'x', 'y', 'w', 'h', '_extensions'])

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

/** 没给 w/h 时按 BPMN 惯例给形状默认尺寸：事件 36×36、网关 50×50、活动 100×80。 */
function defaultSize(tag: string): { width: number; height: number } {
  if (tag.endsWith('Event')) return { width: 36, height: 36 }
  if (tag.endsWith('Gateway')) return { width: 50, height: 50 }
  return { width: 100, height: 80 }
}

function nameAttribute(label: unknown): string {
  return typeof label === 'string' && label ? ` name="${escapeXml(label)}"` : ''
}

/** 业务字段值 → { type, text }：保留原始 JSON 类型，容器类型走 json。 */
function encodeExtensionValue(nodeId: string, key: string, value: unknown): { type: string; text: string } {
  if (value === null) return { type: 'null', text: '' }
  if (typeof value === 'string') return { type: 'string', text: value }
  if (typeof value === 'boolean') return { type: 'boolean', text: String(value) }
  if (typeof value === 'number') {
    if (!Number.isFinite(value)) throw new UnsupportedBpmnElementError(nodeId, `业务字段「${key}」不是有限数字`)
    return { type: 'number', text: String(value) }
  }
  const text = JSON.stringify(value)
  if (text === undefined) throw new UnsupportedBpmnElementError(nodeId, `业务字段「${key}」无法序列化为 JSON`)
  return { type: 'json', text }
}

/** 节点业务字段与未知扩展 → bpmn:extensionElements 行；没有内容时返回空数组。 */
function nodeExtensionLines(node: BpmnCanvasNode): string[] {
  const fields = Object.keys(node).filter((key) => !CORE_NODE_KEYS.has(key) && node[key] !== undefined)
  const unknown = Array.isArray(node._extensions) ? node._extensions : []
  if (!fields.length && !unknown.length) return []
  const lines = ['      <bpmn:extensionElements>']
  for (const key of fields) {
    const { type, text } = encodeExtensionValue(node.id, key, node[key])
    const attributes = `name="${escapeXml(key)}" type="${type}"`
    lines.push(text ? `        <oa4:field ${attributes}>${escapeXml(text)}</oa4:field>` : `        <oa4:field ${attributes} />`)
  }
  for (const extension of unknown) {
    if (!extension || typeof extension.xml !== 'string' || !extension.xml.trim()) continue
    for (const line of extension.xml.split('\n')) lines.push(`        ${line.trim()}`)
  }
  lines.push('      </bpmn:extensionElements>')
  return lines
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
 * `includeDiagram: true` 时追加标准 BPMN DI（BPMNShape 用节点 x/y/w/h，BPMNEdge
 * 只对带 waypoints 的连线输出），bpmn-import 据此无损还原画布坐标。
 */
export function exportBpmn(definition: BpmnCanvasDefinition, options: BpmnExportOptions = {}): string {
  assertUniqueIds([...definition.nodes.map((node) => node.id), ...definition.edges.map((edge) => edge.id)])
  const nodeIds = new Set(definition.nodes.map((node) => node.id))
  const includeDiagram = options.includeDiagram === true
  const shapeLines: string[] = []
  const edgeLines: string[] = []
  const extensionLinesByNode = new Map(definition.nodes.map((node) => [node.id, nodeExtensionLines(node)]))
  const extensionNamespace = [...extensionLinesByNode.values()].some((lines) => lines.length)
    ? ` xmlns:oa4="${OA4_EXTENSION_NAMESPACE}"`
    : ''

  const namespaces = includeDiagram
    ? ` xmlns:bpmn="${BPMN_NAMESPACE}" xmlns:bpmndi="${BPMNDI_NAMESPACE}" xmlns:dc="${DC_NAMESPACE}"` +
      ` xmlns:di="${DI_NAMESPACE}" xmlns:xsi="${XSI_NAMESPACE}"${extensionNamespace}`
    : ` xmlns:bpmn="${BPMN_NAMESPACE}" xmlns:xsi="${XSI_NAMESPACE}"${extensionNamespace}`
  const lines = [
    '<?xml version="1.0" encoding="UTF-8"?>',
    `<bpmn:definitions${namespaces} id="Definitions_1" targetNamespace="http://bpmn.io/schema/bpmn">`,
    '  <bpmn:process id="Process_1" isExecutable="false">',
  ]

  for (const node of definition.nodes) {
    const tag = NODE_TAG[node.type]
    if (!tag) throw new UnsupportedBpmnElementError(node.id, `不支持的节点类型「${node.type}」`)
    const extensionLines = extensionLinesByNode.get(node.id) ?? []
    if (extensionLines.length) {
      lines.push(`    <${tag} id="${escapeXml(node.id)}"${nameAttribute(node.label)}>`)
      lines.push(...extensionLines)
      lines.push(`    </${tag}>`)
    } else {
      lines.push(`    <${tag} id="${escapeXml(node.id)}"${nameAttribute(node.label)} />`)
    }
    if (includeDiagram) {
      if (typeof node.x !== 'number' || typeof node.y !== 'number') {
        throw new UnsupportedBpmnElementError(node.id, '缺少坐标 x/y，无法导出 BPMN DI')
      }
      const fallback = defaultSize(tag)
      const width = typeof node.w === 'number' ? node.w : fallback.width
      const height = typeof node.h === 'number' ? node.h : fallback.height
      shapeLines.push(`      <bpmndi:BPMNShape id="Shape_${escapeXml(node.id)}" bpmnElement="${escapeXml(node.id)}">`)
      shapeLines.push(`        <dc:Bounds x="${node.x}" y="${node.y}" width="${width}" height="${height}" />`)
      shapeLines.push('      </bpmndi:BPMNShape>')
    }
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
    if (includeDiagram && Array.isArray(edge.waypoints) && edge.waypoints.length) {
      for (const point of edge.waypoints) {
        if (!point || typeof point.x !== 'number' || typeof point.y !== 'number') {
          throw new UnsupportedBpmnElementError(edge.id, 'waypoints 含非法坐标')
        }
      }
      edgeLines.push(`      <bpmndi:BPMNEdge id="Edge_${escapeXml(edge.id)}" bpmnElement="${escapeXml(edge.id)}">`)
      for (const point of edge.waypoints) edgeLines.push(`        <di:waypoint x="${point.x}" y="${point.y}" />`)
      edgeLines.push('      </bpmndi:BPMNEdge>')
    }
  }

  lines.push('  </bpmn:process>')
  if (includeDiagram) {
    lines.push(
      '  <bpmndi:BPMNDiagram id="BPMNDiagram_1">',
      '    <bpmndi:BPMNPlane id="BPMNPlane_1" bpmnElement="Process_1">',
      ...shapeLines,
      ...edgeLines,
      '    </bpmndi:BPMNPlane>',
      '  </bpmndi:BPMNDiagram>',
    )
  }
  lines.push('</bpmn:definitions>')
  return `${lines.join('\n')}\n`
}
