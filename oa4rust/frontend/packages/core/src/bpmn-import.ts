// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * BPMN 2.0 导入：BPMN 2.0 XML → 自有流程画布 JSON（纯函数，不接 UI）。
 *
 * 与 bpmn-export.ts 成对：支持其导出的全部流元素（startEvent/endEvent/task/
 * userTask/exclusiveGateway/parallelGateway/sequenceFlow/conditionExpression），
 * 并读取可选 BPMN DI（BPMNShape 的 dc:Bounds、BPMNEdge 的 di:waypoint）还原坐标、
 * 尺寸与连线折点。没有 DI 的节点按与 process-definition.ts 相同的默认网格排布。
 *
 * 不支持的元素（子流程、定时器、脚本网关、扩展元素……）一律抛 BpmnImportError
 * （带元素 id 与原因），绝不静默丢弃。
 *
 * 运行环境需要 DOMParser（浏览器或 jsdom）。
 */

import type {
  BpmnCanvasDefinition,
  BpmnCanvasEdge,
  BpmnCanvasNode,
  BpmnUnknownExtension,
  BpmnWaypoint,
} from './bpmn-export'

export class BpmnImportError extends Error {
  readonly elementId: string

  constructor(elementId: string, reason: string) {
    super(`BPMN 导入拒绝元素「${elementId}」：${reason}`)
    this.name = 'BpmnImportError'
    this.elementId = elementId
  }
}

/** 导入告警：不阻断导入，但需要让用户看见（未知扩展、被忽略元素、画布健康问题）。 */
export interface BpmnImportWarning {
  code: string
  message: string
}

export interface BpmnImportResult extends BpmnCanvasDefinition {
  /** 仅在确有告警时出现，避免污染既有深度相等断言。 */
  warnings?: BpmnImportWarning[]
}

export interface CanvasHealthWarning extends BpmnImportWarning {
  elementId?: string
}

const BPMN_NAMESPACE = 'http://www.omg.org/spec/BPMN/20100524/MODEL'
const BPMNDI_NAMESPACE = 'http://www.omg.org/spec/BPMN/20100524/DI'
const DC_NAMESPACE = 'http://www.omg.org/spec/DD/20100524/DC'
const DI_NAMESPACE = 'http://www.omg.org/spec/DD/20100524/DI'
const XSI_NAMESPACE = 'http://www.w3.org/2001/XMLSchema-instance'
const OA4_EXTENSION_NAMESPACE = 'http://oa4rust.local/schema/bpmn/extension'

/** 已由 BPMN 语义/图示承载的节点键；同名扩展字段视为未知扩展。 */
const CORE_NODE_KEYS = new Set(['id', 'type', 'label', 'x', 'y', 'w', 'h'])

/** 画布上带网关语义的类型：必须有至少一条出边。 */
const GATEWAY_TYPES = new Set(['gate_xor', 'gate_and', 'gate_or', 'parallel', 'merge', 'split'])

/** BPMN 流元素 → 画布节点类型；parallelGateway 统一还原为 gate_and（导出时 parallel 与之同义）。 */
const TAG_TO_NODE: Readonly<Record<string, string>> = {
  startEvent: 'start',
  endEvent: 'end',
  task: 'task',
  userTask: 'approval',
  exclusiveGateway: 'gate_xor',
  parallelGateway: 'gate_and',
}

function childElements(element: Element): Element[] {
  return Array.from(element.children)
}

function isBpmn(element: Element, localName: string): boolean {
  return element.namespaceURI === BPMN_NAMESPACE && element.localName === localName
}

function elementId(element: Element): string {
  return element.getAttribute('id') ?? ''
}

function requireId(element: Element): string {
  const id = elementId(element)
  if (!id) throw new BpmnImportError('<无 id>', `元素「${element.tagName}」缺少 id`)
  return id
}

/** 与 process-definition.ts 的 position() 兜底网格一致，避免无 DI 的节点全堆在 0,0。 */
function defaultPosition(index: number): { x: number; y: number } {
  return { x: 80 + (index % 4) * 180, y: 80 + Math.floor(index / 4) * 110 }
}

function readNumber(element: Element, attribute: string, id: string): number {
  const raw = element.getAttribute(attribute)
  const value = raw === null ? Number.NaN : Number(raw)
  if (!Number.isFinite(value)) {
    throw new BpmnImportError(id, `属性「${attribute}」不是合法数字：「${raw ?? ''}」`)
  }
  return value
}

function readCondition(flow: Element, flowId: string): string | undefined {
  let condition: string | undefined
  for (const child of childElements(flow)) {
    if (isBpmn(child, 'documentation')) continue
    if (isBpmn(child, 'conditionExpression')) {
      if (condition !== undefined) throw new BpmnImportError(flowId, 'sequenceFlow 有重复的 conditionExpression')
      const type = child.getAttributeNS(XSI_NAMESPACE, 'type') ?? child.getAttribute('xsi:type') ?? ''
      if (type !== 'bpmn:tFormalExpression') {
        throw new BpmnImportError(flowId, `conditionExpression 的 xsi:type 必须是 bpmn:tFormalExpression，实际「${type}」`)
      }
      if (childElements(child).length) throw new BpmnImportError(flowId, 'conditionExpression 不能包含子元素')
      const text = child.textContent ?? ''
      if (!text.trim()) throw new BpmnImportError(flowId, 'conditionExpression 内容为空')
      condition = text
      continue
    }
    throw new BpmnImportError(flowId, `sequenceFlow 不支持子元素「${child.tagName}」`)
  }
  return condition
}

function decodeExtensionValue(type: string, text: string, nodeId: string, field: string): unknown {
  switch (type) {
    case 'string':
      return text
    case 'number': {
      const value = Number(text)
      if (!Number.isFinite(value)) throw new BpmnImportError(nodeId, `扩展字段「${field}」不是合法数字：「${text}」`)
      return value
    }
    case 'boolean':
      if (text === 'true') return true
      if (text === 'false') return false
      throw new BpmnImportError(nodeId, `扩展字段「${field}」不是合法布尔值：「${text}」`)
    case 'null':
      return null
    case 'json':
      try {
        return JSON.parse(text)
      } catch {
        throw new BpmnImportError(nodeId, `扩展字段「${field}」不是合法 JSON`)
      }
    default:
      throw new BpmnImportError(nodeId, `扩展字段「${field}」的类型「${type}」不支持`)
  }
}

/**
 * 画布健康检查（纯函数，只报告不拒绝）。
 *
 * 覆盖：节点 id 唯一、连线 source/target 存在、网关至少一条出边、无孤立节点。
 */
export function validateCanvas(canvas: BpmnCanvasDefinition): CanvasHealthWarning[] {
  const warnings: CanvasHealthWarning[] = []
  const nodeIds = new Set<string>()
  for (const node of canvas.nodes) {
    if (nodeIds.has(node.id)) {
      warnings.push({ code: 'duplicate-node-id', elementId: node.id, message: `节点 id「${node.id}」重复` })
    }
    nodeIds.add(node.id)
  }
  const connected = new Set<string>()
  const outgoing = new Map<string, number>()
  for (const edge of canvas.edges) {
    if (!nodeIds.has(edge.from)) {
      warnings.push({ code: 'dangling-edge', elementId: edge.id, message: `连线「${edge.id}」起点「${edge.from}」不存在` })
    } else {
      connected.add(edge.from)
      outgoing.set(edge.from, (outgoing.get(edge.from) ?? 0) + 1)
    }
    if (!nodeIds.has(edge.to)) {
      warnings.push({ code: 'dangling-edge', elementId: edge.id, message: `连线「${edge.id}」终点「${edge.to}」不存在` })
    } else {
      connected.add(edge.to)
    }
  }
  for (const node of canvas.nodes) {
    if (GATEWAY_TYPES.has(node.type) && !(outgoing.get(node.id) ?? 0)) {
      warnings.push({ code: 'gateway-without-outgoing', elementId: node.id, message: `网关「${node.id}」没有出边` })
    }
    if (!connected.has(node.id)) {
      warnings.push({ code: 'isolated-node', elementId: node.id, message: `节点「${node.id}」没有任何连线（孤立节点）` })
    }
  }
  return warnings
}

/**
 * 读取节点上的 bpmn:extensionElements。
 *
 * oa4:field 还原为节点业务字段（保留键名与类型）；其余未知扩展元素序列化后
 * 放进节点的 _extensions 并告警，导出时再原样回写，避免静默丢弃。
 */
function readExtensions(
  element: Element,
  nodeId: string,
  node: BpmnCanvasNode,
  warnings: BpmnImportWarning[],
): void {
  const extensions: BpmnUnknownExtension[] = Array.isArray(node._extensions)
    ? (node._extensions as BpmnUnknownExtension[])
    : []
  for (const child of childElements(element)) {
    const isField = child.namespaceURI === OA4_EXTENSION_NAMESPACE && child.localName === 'field'
    const name = isField ? (child.getAttribute('name') ?? '') : ''
    if (isField && name && !CORE_NODE_KEYS.has(name) && !childElements(child).length) {
      if (Object.prototype.hasOwnProperty.call(node, name)) {
        throw new BpmnImportError(nodeId, `extensionElements 有重复字段「${name}」`)
      }
      const type = child.getAttribute('type') ?? 'string'
      node[name] = decodeExtensionValue(type, child.textContent ?? '', nodeId, name)
      continue
    }
    extensions.push({ name: child.tagName, xml: new XMLSerializer().serializeToString(child) })
    console.warn(`BPMN 导入：节点「${nodeId}」的扩展元素「${child.tagName}」无法识别，已保留到 _extensions`)
    warnings.push({
      code: 'unknown-extension',
      message: `未知扩展元素「${child.tagName}」已保留到 _extensions`,
    })
  }
  if (extensions.length) node._extensions = extensions
}

function readShape(shape: Element, nodeById: Map<string, BpmnCanvasNode>, seen: Set<string>): void {
  const shapeId = elementId(shape) || '<无 id>'
  const target = shape.getAttribute('bpmnElement') ?? ''
  const node = nodeById.get(target)
  if (!node) throw new BpmnImportError(shapeId, `BPMNShape 引用的节点「${target}」不存在`)
  if (seen.has(target)) throw new BpmnImportError(shapeId, `节点「${target}」有重复的 BPMNShape`)
  seen.add(target)

  let bounds: Element | undefined
  for (const child of childElements(shape)) {
    if (child.namespaceURI === DC_NAMESPACE && child.localName === 'Bounds') {
      bounds = child
      continue
    }
    throw new BpmnImportError(shapeId, `BPMNShape 不支持子元素「${child.tagName}」`)
  }
  if (!bounds) throw new BpmnImportError(shapeId, 'BPMNShape 缺少 dc:Bounds')
  node.x = readNumber(bounds, 'x', shapeId)
  node.y = readNumber(bounds, 'y', shapeId)
  node.w = readNumber(bounds, 'width', shapeId)
  node.h = readNumber(bounds, 'height', shapeId)
}

function readEdge(edgeElement: Element, edgeById: Map<string, BpmnCanvasEdge>, seen: Set<string>): void {
  const edgeElementId = elementId(edgeElement) || '<无 id>'
  const target = edgeElement.getAttribute('bpmnElement') ?? ''
  const edge = edgeById.get(target)
  if (!edge) throw new BpmnImportError(edgeElementId, `BPMNEdge 引用的连线「${target}」不存在`)
  if (seen.has(target)) throw new BpmnImportError(edgeElementId, `连线「${target}」有重复的 BPMNEdge`)
  seen.add(target)

  const waypoints: BpmnWaypoint[] = []
  for (const child of childElements(edgeElement)) {
    if (child.namespaceURI === DI_NAMESPACE && child.localName === 'waypoint') {
      waypoints.push({
        x: readNumber(child, 'x', edgeElementId),
        y: readNumber(child, 'y', edgeElementId),
      })
      continue
    }
    throw new BpmnImportError(edgeElementId, `BPMNEdge 不支持子元素「${child.tagName}」`)
  }
  if (waypoints.length) edge.waypoints = waypoints
}

function readDiagram(
  definitions: Element,
  nodeById: Map<string, BpmnCanvasNode>,
  edgeById: Map<string, BpmnCanvasEdge>,
): void {
  const shapesSeen = new Set<string>()
  const edgesSeen = new Set<string>()

  for (const child of childElements(definitions)) {
    if (isBpmn(child, 'process') || isBpmn(child, 'documentation')) continue
    if (child.namespaceURI === BPMNDI_NAMESPACE && child.localName === 'BPMNDiagram') {
      for (const plane of childElements(child)) {
        if (plane.namespaceURI !== BPMNDI_NAMESPACE || plane.localName !== 'BPMNPlane') {
          throw new BpmnImportError(elementId(plane) || '<无 id>', `BPMNDiagram 不支持子元素「${plane.tagName}」`)
        }
        for (const item of childElements(plane)) {
          if (item.namespaceURI !== BPMNDI_NAMESPACE) {
            throw new BpmnImportError(elementId(item) || '<无 id>', `BPMNPlane 不支持子元素「${item.tagName}」`)
          }
          if (item.localName === 'BPMNShape') {
            readShape(item, nodeById, shapesSeen)
          } else if (item.localName === 'BPMNEdge') {
            readEdge(item, edgeById, edgesSeen)
          } else {
            throw new BpmnImportError(elementId(item) || '<无 id>', `BPMNPlane 不支持子元素「${item.tagName}」`)
          }
        }
      }
      continue
    }
    throw new BpmnImportError(elementId(child) || '<无 id>', `definitions 不支持子元素「${child.tagName}」`)
  }
}

/**
 * 把 BPMN 2.0 XML 解析为画布定义。
 *
 * 节点与连线保持文档顺序；节点坐标来自 BPMN DI，缺失时使用默认网格。
 */
export function importBpmn(xml: string): BpmnImportResult {
  // codeql[js/xss-through-dom]
  // 仅以 application/xml 解析本地导入的 BPMN 文件，不执行脚本、不写回 HTML；DOMParser 的 HTML 污点规则不适用于此。
  const document = new DOMParser().parseFromString(xml, 'application/xml')
  const parseError = document.querySelector('parsererror')
  if (parseError) {
    throw new BpmnImportError('<document>', `XML 解析失败：${parseError.textContent?.trim() ?? ''}`)
  }
  const definitions = document.documentElement
  if (!isBpmn(definitions, 'definitions')) {
    throw new BpmnImportError(
      elementId(definitions) || '<root>',
      `根元素必须是 bpmn:definitions，实际为「${definitions.tagName}」`,
    )
  }

  const processes = childElements(definitions).filter((element) => isBpmn(element, 'process'))
  if (processes.length !== 1) {
    throw new BpmnImportError(elementId(definitions) || '<definitions>', `必须恰好包含一个 bpmn:process，实际 ${processes.length}`)
  }

  const nodes: BpmnCanvasNode[] = []
  const edges: BpmnCanvasEdge[] = []
  const warnings: BpmnImportWarning[] = []
  let ignoredAuxiliary = 0
  const nodeById = new Map<string, BpmnCanvasNode>()
  const edgeById = new Map<string, BpmnCanvasEdge>()
  const ids = new Set<string>()
  const registerId = (id: string): void => {
    if (ids.has(id)) throw new BpmnImportError(id, '元素 id 重复')
    ids.add(id)
  }

  for (const child of childElements(processes[0])) {
    if (child.namespaceURI !== BPMN_NAMESPACE) {
      throw new BpmnImportError(elementId(child) || '<无 id>', `不支持的元素「${child.tagName}」`)
    }
    if (child.localName === 'documentation') {
      ignoredAuxiliary += 1
      continue
    }
    if (child.localName === 'sequenceFlow') {
      const id = requireId(child)
      registerId(id)
      const from = child.getAttribute('sourceRef') ?? ''
      const to = child.getAttribute('targetRef') ?? ''
      if (!from) throw new BpmnImportError(id, 'sequenceFlow 缺少 sourceRef')
      if (!to) throw new BpmnImportError(id, 'sequenceFlow 缺少 targetRef')
      const edge: BpmnCanvasEdge = { id, from, to }
      const name = child.getAttribute('name')
      if (name) edge.label = name
      const condition = readCondition(child, id)
      if (condition !== undefined) edge.condition = condition
      edges.push(edge)
      edgeById.set(id, edge)
      continue
    }
    const type = TAG_TO_NODE[child.localName]
    if (!type) throw new BpmnImportError(elementId(child) || '<无 id>', `不支持的 BPMN 元素「${child.tagName}」`)
    const id = requireId(child)
    registerId(id)
    const position = defaultPosition(nodes.length)
    const node: BpmnCanvasNode = { id, type, x: position.x, y: position.y }
    const name = child.getAttribute('name')
    if (name) node.label = name
    for (const grandchild of childElements(child)) {
      if (isBpmn(grandchild, 'documentation') || isBpmn(grandchild, 'incoming') || isBpmn(grandchild, 'outgoing')) {
        ignoredAuxiliary += 1
        continue
      }
      if (isBpmn(grandchild, 'extensionElements')) {
        readExtensions(grandchild, id, node, warnings)
        continue
      }
      throw new BpmnImportError(id, `不支持的子元素「${grandchild.tagName}」`)
    }
    nodes.push(node)
    nodeById.set(id, node)
  }

  for (const edge of edges) {
    if (!nodeById.has(edge.from)) throw new BpmnImportError(edge.id, `sequenceFlow 的 sourceRef「${edge.from}」不存在`)
    if (!nodeById.has(edge.to)) throw new BpmnImportError(edge.id, `sequenceFlow 的 targetRef「${edge.to}」不存在`)
  }

  readDiagram(definitions, nodeById, edgeById)
  if (ignoredAuxiliary) {
    warnings.push({
      code: 'ignored-elements',
      message: `忽略了 ${ignoredAuxiliary} 个 BPMN 辅助元素（documentation/incoming/outgoing）`,
    })
  }
  warnings.push(...validateCanvas({ nodes, edges }))
  return warnings.length ? { nodes, edges, warnings } : { nodes, edges }
}
