<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import maplibregl, { type Map as MlMap, type StyleSpecification } from 'maplibre-gl'
import { Copy, Trash2, X } from 'lucide-vue-next'
import { toast } from 'vue-sonner'
import { tilesBridge } from '@/bridge/tiles'
import { geomBridge } from '@/bridge/geom'
import { log } from '@/bridge/log'
import { Button } from '@/components/ui/button'
import { useSourceStore } from '@/stores/sourceStore'
import { useOverlayStore } from '@/stores/overlayStore'
import { useLayerStore } from '@/stores/layerStore'
import { useProjectStore } from '@/stores/projectStore'
import { useTaskStore } from '@/stores/taskStore'
import { useToolStore } from '@/stores/toolStore'
import { bottomUp, parseKey } from '@/lib/stack'
import { pickLabelProperty } from '@/lib/labels'
import { computeMeasure, type LngLat, type MeasureInfo } from '@/lib/measure'
import { formatArea, formatCoord, formatDistance } from '@/lib/utils'
import type { MapLayer, GeometryKind, LayerStyle, Viewport } from '@/types'
import { DEFAULT_STYLE } from '@/types'

const sourceStore = useSourceStore()
const overlayStore = useOverlayStore()
const layerStore = useLayerStore()
const projectStore = useProjectStore()
const taskStore = useTaskStore()
const toolStore = useToolStore()

const container = ref<HTMLElement | null>(null)
let map: MlMap | null = null
let mapLoaded = false
let protocolRegistered = false
let rebuildTimer: number | undefined
let syncTimer: number | undefined

/** 鼠标在画布内的像素位置与贴边翻转标记，用于跟随光标的坐标提示 */
const hoverPoint = ref<{ x: number; y: number; flipX: boolean; flipY: boolean } | null>(null)
/** 拖动地图期间隐藏坐标提示，避免跟随抖动 */
const mapDragging = ref(false)
const COORD_TIP_FLIP_X = 150
const COORD_TIP_FLIP_Y = 48

const coordTip = computed(() => {
  const p = hoverPoint.value
  const c = toolStore.cursor
  if (!p || !c || mapDragging.value || toolStore.isMeasure) return null
  const tx = p.flipX ? 'calc(-100% - 12px)' : '12px'
  const ty = p.flipY ? 'calc(-100% - 12px)' : '14px'
  return {
    text: formatCoord(c[0], c[1]),
    style: { left: `${p.x}px`, top: `${p.y}px`, transform: `translate(${tx}, ${ty})` },
  }
})

const DRAFT_SOURCE = '__draft'
const DRAFT_LAYER_LINE = '__draft-line'
const DRAFT_LAYER_POINT = '__draft-point'
const MEASURE_SOURCE = '__measure'
const MEASURE_LAYER_FILL = '__measure-fill'
const MEASURE_LAYER_CASING = '__measure-casing'
const MEASURE_LAYER_LINE = '__measure-line'
const MEASURE_LAYER_RUBBER = '__measure-rubber'
const MEASURE_LAYER_POINT = '__measure-point'
const MEASURE_LAYER_ORDER = [
  MEASURE_LAYER_FILL, MEASURE_LAYER_CASING, MEASURE_LAYER_LINE, MEASURE_LAYER_RUBBER, MEASURE_LAYER_POINT,
] as const
const OVL_SOURCE_PREFIX = 'ovl-src-'
const OVL_LAYER_PREFIX = 'ovl-'

/** 量测拖拽的顶点序号（用 ref 让 measureInfo 在拖拽期间隐藏实时橡皮筋） */
const dragIndex = ref<number | null>(null)
let dragIdx: number | null = null
let dragStartPoint: { x: number; y: number } | null = null
let dragMoved = false
let measureRaf = 0
let pendingLabels = false
let suppressClickUntil = 0
let lastClickAt = 0
let lastClickPoint: { x: number; y: number } | null = null
let measureLayerHandlersBound = false
let measureMarkers: maplibregl.Marker[] = []
let cursorTip: maplibregl.Marker | null = null
let cursorTipEl: HTMLDivElement | null = null

type MeasureFeature = {
  type: 'Feature'
  properties: Record<string, unknown>
  geometry: { type: 'Point' | 'LineString' | 'Polygon'; coordinates: unknown }
}

/** 当前量测的实时信息（点集、分段、总长/面积、质心、预览环）。 */
const measureInfo = computed<MeasureInfo | null>(() => {
  if (!toolStore.isMeasure) return null
  const kind = toolStore.mode === 'measure-polygon' ? 'area' : 'line'
  // 拖拽顶点时隐藏橡皮筋与光标提示，避免预览跟着鼠标乱跳
  const cursor = dragIndex.value != null ? null : (toolStore.cursor as LngLat | null)
  return computeMeasure(kind, toolStore.draft, cursor, toolStore.measureFinished)
})

const measureTitle = computed(() => {
  const m = measureInfo.value
  if (!m) return ''
  if (m.kind === 'line') return m.finished ? '测距结果' : '测距中'
  return m.finished ? '测面积结果' : '测面积中'
})

const measureHint = computed(() => {
  const m = measureInfo.value
  if (!m) return ''
  if (!m.finished) {
    if (m.points.length === 0) {
      return m.kind === 'line'
        ? '单击地图开始测距 · 按住空白处可平移地图 · Esc 退出'
        : '单击地图开始测面积 · 按住空白处可平移地图 · Esc 退出'
    }
    return m.kind === 'line'
      ? '单击加点 · 拖动节点微调 · 双击/回车完成 · Backspace/右键撤销 · Esc 取消'
      : '依次单击围出区域，点起点或双击/回车闭合 · 拖动节点微调 · Backspace/右键撤销 · Esc 取消'
  }
  return '拖动节点可微调 · 单击空白开始下一次测量 · Esc 清除并退出'
})

/**
 * 协议 URL 带上图源 id，使同一协议可服务底图与多个叠加层。
 */
function tileUrl(sourceId: string): string {
  return `tile://${sourceId}/{z}/{x}/{y}`
}

/** 构建 MapLibre style：底图走 tile:// 协议，由 Rust 管线供字节。 */
function buildStyle(): StyleSpecification {
  const src = sourceStore.active
  return {
    version: 8,
    glyphs: 'https://demotiles.maplibre.org/font/{fontstack}/{range}.pbf',
    sources: {
      basemap: {
        type: 'raster',
        tiles: [tileUrl(src?.id ?? 'default')],
        tileSize: src?.tile_size ?? 256,
        minzoom: src?.min_zoom ?? 0,
        maxzoom: src?.max_zoom ?? 19,
        attribution: src?.attribution ?? '',
      },
    },
    layers: [
      { id: 'bg', type: 'background', paint: { 'background-color': '#e8e8e8' } },
      { id: 'basemap', type: 'raster', source: 'basemap' },
    ],
  }
}

/** tile:// 协议拦截：解析 sourceId/z/x/y → invoke get_tile → ArrayBuffer。 */
function ensureProtocol() {
  if (protocolRegistered) return
  maplibregl.addProtocol('tile', async (params, _abort) => {
    // 去掉扩展名，只保留 sourceId/z/x/y
    const clean = params.url.replace('tile://', '').replace(/\.(jpg|png|tile)$/, '')
    const parts = clean.split('/').filter(Boolean)
    if (parts.length < 4) throw new Error(`bad tile url: ${params.url}`)
    const [z, x, y] = parts.slice(-3).map(Number)
    const sourceId = parts.slice(0, -3).join('/')
    if ([z, x, y].some((n) => !Number.isFinite(n))) {
      throw new Error(`bad tile coords: ${params.url}`)
    }
    const arr = await tilesBridge.getTile(sourceId, z, x, y)
    if (!arr || arr.length === 0) throw new Error(`empty tile ${sourceId}/${z}/${x}/${y}`)
    return { data: new Uint8Array(arr).buffer }
  })
  protocolRegistered = true
}

function layerSourceId(l: MapLayer): string {
  return `src-${l.id}`
}

function paintFor(kind: GeometryKind, style: LayerStyle, type: 'fill' | 'line' | 'circle'): Record<string, unknown> {
  const s = style ?? DEFAULT_STYLE
  if (type === 'fill') {
    return { 'fill-color': s.color, 'fill-opacity': s.opacity, 'fill-outline-color': s.color }
  }
  if (type === 'circle') {
    return { 'circle-radius': Math.max(3, s.width + 2), 'circle-color': s.color, 'circle-opacity': s.opacity }
  }
  return { 'line-color': s.color, 'line-width': s.width, 'line-opacity': s.opacity }
}

/**
 * 名称标注层：按 geometry kind 生成 symbol 层。
 * 中文由 MapLibre 本地字形绘制（localIdeographFontFamily），不依赖在线 glyph 服务；
 * 点层标注围绕圆点四向自动避让，多边形置于质心，线沿走向排布。
 */
function labelLayerSpec(base: string, source: string, kind: GeometryKind, prop: string): Record<string, unknown> {
  const isLine = kind === 'LineString' || kind === 'MultiLineString'
  const isArea = kind === 'Polygon' || kind === 'MultiPolygon'
  const text = ['to-string', ['coalesce', ['get', prop], '']] as unknown
  const layout: Record<string, unknown> = {
    'text-field': text,
    'text-font': ['Noto Sans Regular'],
    'text-size': ['interpolate', ['linear'], ['zoom'], 4, 10.5, 7, 11.5, 10, 12.5, 14, 13.5],
    'text-max-width': 9,
    'text-line-height': 1.15,
    'text-padding': 3,
    'text-allow-overlap': false,
    'text-ignore-placement': false,
    'text-optional': true,
  }
  if (isLine) {
    layout['symbol-placement'] = 'line'
    layout['symbol-spacing'] = 260
    layout['text-anchor'] = 'center'
    layout['text-max-angle'] = 30
  } else if (isArea) {
    layout['symbol-placement'] = 'point'
    layout['text-anchor'] = 'center'
  } else {
    // 点：围绕圆点上下左右四向尝试，优先放在点旁不压住圆点
    layout['symbol-placement'] = 'point'
    layout['text-variable-anchor'] = ['top', 'bottom', 'left', 'right']
    layout['text-radial-offset'] = 0.75
    layout['text-justify'] = 'auto'
  }
  return {
    id: `${base}-label`,
    type: 'symbol',
    source,
    filter: ['all', ['==', ['geometry-type'], kind], ['!=', text, '']],
    layout,
    paint: {
      'text-color': '#292524',
      'text-halo-color': 'rgba(255,255,255,0.95)',
      'text-halo-width': 1.6,
      'text-halo-blur': 0.3,
    },
  }
}

/**
 * 统一图层栈同步：透明瓦片叠加层与 GeoJSON 图层混在一个栈里，
 * 按 projectStore.stack（头部在上）自下而上重建 MapLibre 的 source/layer。
 */
function syncLayers() {
  if (!map || !mapLoaded) return
  const style = map.getStyle()
  // 移除上一轮的自定义图层（草稿层保留）
  for (const l of style.layers ?? []) {
    if (l.id.startsWith('usr-') || l.id.startsWith(OVL_LAYER_PREFIX)) map.removeLayer(l.id)
  }
  for (const id of Object.keys(style.sources ?? {})) {
    if (id.startsWith('src-') || id.startsWith(OVL_SOURCE_PREFIX)) map.removeSource(id)
  }

  // 兜底自愈：清理失效键、补齐新实体
  projectStore.reconcileStack(
    layerStore.layers.map((l) => l.id),
    overlayStore.overlays.map((o) => o.id),
  )

  for (const key of bottomUp(projectStore.stack)) {
    const entry = parseKey(key)
    if (!entry) continue
    if (entry.kind === 'raster') {
      const o = overlayStore.byId(entry.id)
      if (!o || !o.visible) continue
      const catalog = sourceStore.byId(o.source_id)
      if (!catalog) continue
      const sid = `${OVL_SOURCE_PREFIX}${o.id}`
      map.addSource(sid, {
        type: 'raster',
        tiles: [tileUrl(catalog.id)],
        tileSize: catalog.tile_size ?? 256,
        minzoom: catalog.min_zoom ?? 0,
        maxzoom: catalog.max_zoom ?? 19,
        attribution: catalog.attribution ?? '',
      })
      map.addLayer({
        id: `${OVL_LAYER_PREFIX}${o.id}`,
        type: 'raster',
        source: sid,
        paint: { 'raster-opacity': o.opacity ?? 1 },
      })
      continue
    }

    const l = layerStore.layers.find((x) => x.id === entry.id)
    if (!l || !l.visible) continue
    const sid = layerSourceId(l)
    if (!map.getSource(sid)) {
      map.addSource(sid, { type: 'geojson', data: l.collection as never })
    } else {
      ;(map.getSource(sid) as maplibregl.GeoJSONSource).setData(l.collection as never)
    }
    const labelProp = pickLabelProperty(l.collection)
    for (const kind of l.kinds) {
      const s = l.styles[kind] ?? DEFAULT_STYLE
      const base = `usr-${l.id}-${kind}`
      if (kind === 'Polygon' || kind === 'MultiPolygon') {
        map.addLayer({ id: `${base}-fill`, type: 'fill', source: sid, paint: paintFor(kind, s, 'fill') as never })
        map.addLayer({ id: `${base}-line`, type: 'line', source: sid, paint: paintFor(kind, s, 'line') as never })
      } else if (kind === 'LineString' || kind === 'MultiLineString') {
        map.addLayer({ id: `${base}-line`, type: 'line', source: sid, paint: paintFor(kind, s, 'line') as never })
      } else {
        map.addLayer({ id: `${base}-circle`, type: 'circle', source: sid, paint: paintFor(kind, s, 'circle') as never })
      }
      // 内置专题层的名称标注固定显示；普通导入图层仅在样式开启 showLabels 时显示
      if ((s.showLabels || l.builtinId) && labelProp) {
        map.addLayer(labelLayerSpec(base, sid, kind, labelProp) as never)
      }
    }
  }
  syncDraft()
  bringDraftToFront()
}

function bringDraftToFront() {
  if (!map) return
  for (const id of [DRAFT_LAYER_LINE, DRAFT_LAYER_POINT, ...MEASURE_LAYER_ORDER]) {
    if (map.getLayer(id)) map.moveLayer(id)
  }
}

/** 普通绘制工具（画线/画面）的草稿层：橙色虚线 + 圆点。 */
function syncDrawDraft() {
  if (!map || !map.isStyleLoaded()) return
  const data = {
    type: 'FeatureCollection' as const,
    features: [
      ...(toolStore.draft.length > 1
        ? [{
            type: 'Feature' as const,
            geometry: { type: 'LineString' as const, coordinates: toolStore.draft },
            properties: {},
          }]
        : []),
      ...toolStore.draft.map((c, i) => ({
        type: 'Feature' as const,
        geometry: { type: 'Point' as const, coordinates: c },
        properties: { idx: i },
      })),
    ],
  }
  const src = map.getSource(DRAFT_SOURCE) as maplibregl.GeoJSONSource | undefined
  if (src) {
    src.setData(data as never)
  } else {
    map.addSource(DRAFT_SOURCE, { type: 'geojson', data: data as never })
    map.addLayer({
      id: DRAFT_LAYER_LINE, type: 'line', source: DRAFT_SOURCE,
      filter: ['==', ['geometry-type'], 'LineString'],
      paint: { 'line-color': '#f59e0b', 'line-width': 2, 'line-dasharray': [2, 2] },
    })
    map.addLayer({
      id: DRAFT_LAYER_POINT, type: 'circle', source: DRAFT_SOURCE,
      filter: ['==', ['geometry-type'], 'Point'],
      paint: { 'circle-radius': 4, 'circle-color': '#f59e0b', 'circle-stroke-color': '#fff', 'circle-stroke-width': 1 },
    })
  }
}

function emptyFc() {
  return { type: 'FeatureCollection', features: [] as MeasureFeature[] }
}

function lineFeature(coords: LngLat[], kind: 'line' | 'rubber'): MeasureFeature {
  return { type: 'Feature', properties: { kind }, geometry: { type: 'LineString', coordinates: coords } }
}

/** 量测专用 source/layer：双描边主线、虚线橡皮筋、区域填充、按角色着色的节点。 */
function ensureMeasureLayers() {
  if (!map || !mapLoaded) return
  if (map.getSource(MEASURE_SOURCE)) return
  map.addSource(MEASURE_SOURCE, { type: 'geojson', data: emptyFc() as never })
  map.addLayer({
    id: MEASURE_LAYER_FILL, type: 'fill', source: MEASURE_SOURCE,
    filter: ['==', ['get', 'kind'], 'fill'],
    paint: { 'fill-color': '#f97316', 'fill-opacity': 0.16 },
  })
  map.addLayer({
    id: MEASURE_LAYER_CASING, type: 'line', source: MEASURE_SOURCE,
    filter: ['in', ['get', 'kind'], ['literal', ['line', 'rubber']]],
    layout: { 'line-join': 'round', 'line-cap': 'round' },
    paint: { 'line-color': '#ffffff', 'line-width': 6, 'line-opacity': 0.95 },
  })
  map.addLayer({
    id: MEASURE_LAYER_LINE, type: 'line', source: MEASURE_SOURCE,
    filter: ['==', ['get', 'kind'], 'line'],
    layout: { 'line-join': 'round', 'line-cap': 'round' },
    paint: { 'line-color': '#f97316', 'line-width': 2.6 },
  })
  map.addLayer({
    id: MEASURE_LAYER_RUBBER, type: 'line', source: MEASURE_SOURCE,
    filter: ['==', ['get', 'kind'], 'rubber'],
    layout: { 'line-join': 'round', 'line-cap': 'round' },
    paint: { 'line-color': '#f97316', 'line-width': 2.4, 'line-dasharray': [1.4, 1.4] },
  })
  map.addLayer({
    id: MEASURE_LAYER_POINT, type: 'circle', source: MEASURE_SOURCE,
    filter: ['==', ['geometry-type'], 'Point'],
    paint: {
      'circle-radius': ['match', ['get', 'role'], 'start', 6.5, 'end', 6.5, 4.5],
      'circle-color': ['match', ['get', 'role'], 'start', '#16a34a', 'end', '#ef4444', '#ffffff'],
      'circle-stroke-color': ['match', ['get', 'role'], 'start', '#ffffff', 'end', '#ffffff', '#f97316'],
      'circle-stroke-width': 2,
    },
  })
  bindMeasureHandlers()
}

function bindMeasureHandlers() {
  if (!map || measureLayerHandlersBound) return
  measureLayerHandlersBound = true
  map.on('mousedown', MEASURE_LAYER_POINT, (e) => {
    if (!map || !toolStore.isMeasure) return
    const f = e.features?.[0]
    if (!f) return
    const idx = Number((f.properties as { idx?: number } | null)?.idx)
    if (!Number.isInteger(idx) || idx < 0 || idx >= toolStore.draft.length) return
    e.preventDefault()
    dragIdx = idx
    dragIndex.value = idx
    dragStartPoint = { x: e.point.x, y: e.point.y }
    dragMoved = false
    suppressClickUntil = performance.now() + 400
    map.dragPan.disable()
    map.getCanvas().style.cursor = 'grabbing'
    // 拖拽期间隐藏橡皮筋与光标提示
    syncDraft()
  })
  map.on('mouseenter', MEASURE_LAYER_POINT, () => {
    if (map && toolStore.isMeasure && dragIdx == null) map.getCanvas().style.cursor = 'grab'
  })
  map.on('mouseleave', MEASURE_LAYER_POINT, () => {
    if (map && dragIdx == null) map.getCanvas().style.cursor = ''
  })
}

function closeRing(ring: LngLat[]): LngLat[] {
  if (!ring.length) return []
  const first = ring[0]
  const last = ring[ring.length - 1]
  return first[0] === last[0] && first[1] === last[1] ? ring.slice() : [...ring, first]
}

/** 由 measureInfo 生成量测 GeoJSON：区域填充、已确认主线、实时橡皮筋、节点。 */
function buildMeasureFeatures(m: MeasureInfo): MeasureFeature[] {
  const features: MeasureFeature[] = []
  const pts = m.points
  if (m.kind === 'area' && m.ring && m.ring.length >= 3) {
    features.push({
      type: 'Feature',
      properties: { kind: 'fill' },
      geometry: { type: 'Polygon', coordinates: [closeRing(m.ring)] },
    })
  }
  if (m.kind === 'line') {
    if (pts.length >= 2) features.push(lineFeature(pts, 'line'))
  } else {
    for (let i = 0; i + 1 < pts.length; i++) features.push(lineFeature([pts[i], pts[i + 1]], 'line'))
    if (m.finished && pts.length >= 3) features.push(lineFeature([pts[pts.length - 1], pts[0]], 'line'))
  }
  // 实时橡皮筋：末点→光标；面积模式再加光标→起点（闭合预览）
  const cur = !m.finished && dragIndex.value == null ? (toolStore.cursor as LngLat | null) : null
  if (cur && pts.length >= 1) {
    if (m.liveSegment != null) features.push(lineFeature([pts[pts.length - 1], cur], 'rubber'))
    if (m.kind === 'area' && pts.length >= 2) features.push(lineFeature([cur, pts[0]], 'rubber'))
  }
  pts.forEach((c, i) => {
    const role = i === 0 ? 'start' : i === pts.length - 1 ? 'end' : 'mid'
    features.push({
      type: 'Feature',
      properties: { kind: 'vertex', idx: i, role },
      geometry: { type: 'Point', coordinates: c },
    })
  })
  return features
}

function makePill(cls: string, text: string): HTMLDivElement {
  const el = document.createElement('div')
  el.className = `measure-pill ${cls}`
  el.textContent = text
  return el
}

function addLabelMarker(el: HTMLDivElement, at: LngLat, offset: [number, number] = [0, 0], anchor: 'center' | 'left' | 'bottom' = 'center') {
  if (!map) return
  const mk = new maplibregl.Marker({ element: el, anchor, offset })
  mk.setLngLat(at).addTo(map)
  measureMarkers.push(mk)
}

/** 分段标签、总长徽标（线）、面积徽标（面）。跟随地图平移缩放，纯展示不可点击。 */
function syncMeasureLabels() {
  for (const mk of measureMarkers) mk.remove()
  measureMarkers = []
  const m = measureInfo.value
  if (!map || !m) return
  const pts = m.points
  for (let i = 0; i + 1 < pts.length; i++) {
    const d = m.segments[i]
    if (d == null) continue
    const mid: LngLat = [(pts[i][0] + pts[i + 1][0]) / 2, (pts[i][1] + pts[i + 1][1]) / 2]
    addLabelMarker(makePill('measure-pill-seg', formatDistance(d)), mid)
  }
  if (m.kind === 'area' && m.finished && pts.length >= 3) {
    const closeD = m.segments[pts.length - 1]
    if (closeD != null) {
      const mid: LngLat = [(pts[pts.length - 1][0] + pts[0][0]) / 2, (pts[pts.length - 1][1] + pts[0][1]) / 2]
      addLabelMarker(makePill('measure-pill-seg', formatDistance(closeD)), mid)
    }
    if (m.area != null && m.centroid) {
      addLabelMarker(makePill('measure-pill-area', `面积 ${formatArea(m.area)}`), m.centroid)
    }
  }
  if (m.kind === 'line' && m.finished && m.segments.length >= 2 && m.total != null) {
    const last = pts[pts.length - 1]
    addLabelMarker(makePill('measure-pill-total', `总长 ${formatDistance(m.total)}`), last, [0, -12], 'bottom')
  }
}

/** 光标旁实时提示：本段 / 总长（线）或 本段 / 面积（面）。 */
function updateCursorTip() {
  const m = measureInfo.value
  const live = m?.liveSegment ?? null
  const show = !!map && !!m && !m.finished && dragIndex.value == null
    && m.points.length >= 1 && live != null && toolStore.cursor != null
  if (!show || !m || !map || !toolStore.cursor || live == null) {
    if (cursorTip) cursorTip.getElement().style.display = 'none'
    return
  }
  const cur = toolStore.cursor as LngLat
  if (!cursorTip) {
    cursorTipEl = document.createElement('div')
    cursorTipEl.className = 'measure-pill measure-pill-cursor'
    cursorTipEl.style.display = 'none'
    cursorTip = new maplibregl.Marker({ element: cursorTipEl, anchor: 'left', offset: [14, 16] })
    cursorTip.setLngLat(cur).addTo(map)
  }
  if (cursorTipEl) {
    cursorTipEl.textContent = m.kind === 'line'
      ? `本段 ${formatDistance(live)} · 总长 ${formatDistance(m.total ?? live)}`
      : m.area != null
        ? `本段 ${formatDistance(live)} · 面积 ${formatArea(m.area)}`
        : `本段 ${formatDistance(live)}`
    cursorTipEl.style.display = ''
  }
  cursorTip.setLngLat(cur)
}

function clearMeasureMarkers() {
  for (const mk of measureMarkers) mk.remove()
  measureMarkers = []
  if (cursorTip) {
    cursorTip.remove()
    cursorTip = null
    cursorTipEl = null
  }
}

/** 统一刷新草稿 / 量测的地图要素与标签。 */
function syncDraft() {
  if (!map || !mapLoaded) return
  ensureMeasureLayers()
  const measureSrc = map.getSource(MEASURE_SOURCE) as maplibregl.GeoJSONSource | undefined
  const draftSrc = map.getSource(DRAFT_SOURCE) as maplibregl.GeoJSONSource | undefined
  if (toolStore.isMeasure) {
    draftSrc?.setData(emptyFc() as never)
    const m = measureInfo.value
    measureSrc?.setData({ type: 'FeatureCollection', features: m ? buildMeasureFeatures(m) : [] } as never)
    syncMeasureLabels()
    updateCursorTip()
  } else {
    measureSrc?.setData(emptyFc() as never)
    clearMeasureMarkers()
    syncDrawDraft()
  }
}

/** 光标移动 / 拖拽顶点时的合并刷新（rAF 节流）。 */
function scheduleMeasureSync(withLabels: boolean) {
  if (withLabels) pendingLabels = true
  if (measureRaf) return
  measureRaf = window.requestAnimationFrame(() => {
    measureRaf = 0
    const labels = pendingLabels
    pendingLabels = false
    if (!map || !mapLoaded || !toolStore.isMeasure) return
    const src = map.getSource(MEASURE_SOURCE) as maplibregl.GeoJSONSource | undefined
    if (!src) return
    const m = measureInfo.value
    src.setData({ type: 'FeatureCollection', features: m ? buildMeasureFeatures(m) : [] } as never)
    if (labels) syncMeasureLabels()
    updateCursorTip()
  })
}

function rebuildMap() {
  if (!container.value) return
  mapLoaded = false
  hoverPoint.value = null
  mapDragging.value = false
  clearMeasureMarkers()
  measureLayerHandlersBound = false
  if (map) {
    map.remove()
    map = null
  }
  map = new maplibregl.Map({
    container: container.value,
    style: buildStyle(),
    center: projectStore.viewport.center,
    zoom: projectStore.viewport.zoom,
    bearing: projectStore.viewport.bearing ?? 0,
    pitch: projectStore.viewport.pitch ?? 0,
    attributionControl: { compact: true },
    doubleClickZoom: !toolStore.isDrawing,
    // PNG 导出需要保留绘图缓冲区，否则 toDataURL 会得到空白
    canvasContextAttributes: { preserveDrawingBuffer: true },
  })
  // 导航控件放右上角，把右下角让给底图切换控件
  map.addControl(new maplibregl.NavigationControl({ showCompass: true }), 'top-right')
  map.addControl(new maplibregl.ScaleControl({ maxWidth: 120, unit: 'metric' }), 'bottom-left')

  map.on('load', () => {
    mapLoaded = true
    syncLayers()
    toolStore.setStatus('地图就绪')
  })
  map.on('mousemove', (e) => {
    toolStore.setCursor([e.lngLat.lng, e.lngLat.lat])
    const w = container.value?.clientWidth ?? 0
    const h = container.value?.clientHeight ?? 0
    hoverPoint.value = {
      x: e.point.x,
      y: e.point.y,
      flipX: w > 0 && e.point.x > w - COORD_TIP_FLIP_X,
      flipY: h > 0 && e.point.y > h - COORD_TIP_FLIP_Y,
    }
    if (dragIdx != null && toolStore.isMeasure) {
      // 超过 4px 才算拖拽，避免点按节点时手抖把点挪位
      if (!dragMoved && dragStartPoint
        && Math.hypot(e.point.x - dragStartPoint.x, e.point.y - dragStartPoint.y) < 4) return
      dragMoved = true
      toolStore.moveDraftPoint(dragIdx, [e.lngLat.lng, e.lngLat.lat])
      scheduleMeasureSync(true)
    }
  })
  map.on('mouseout', () => {
    toolStore.setCursor(null)
    hoverPoint.value = null
  })
  map.on('dragstart', () => {
    mapDragging.value = true
    hoverPoint.value = null
  })
  map.on('dragend', () => {
    mapDragging.value = false
  })
  map.on('moveend', () => {
    if (!map) return
    const c = map.getCenter()
    projectStore.setViewport({
      center: [c.lng, c.lat], zoom: map.getZoom(),
      bearing: map.getBearing(), pitch: map.getPitch(),
    })
  })
  map.on('click', onMapClick)
  map.on('dblclick', (e) => {
    if (toolStore.isDrawing) {
      e.preventDefault()
      finishDraft()
    }
  })
  // 量测中右键撤销上一点（同时屏蔽浏览器右键菜单）
  map.on('contextmenu', (e) => {
    if (!toolStore.isMeasure || toolStore.measureFinished || !toolStore.draft.length) return
    e.preventDefault()
    undoPoint()
  })
  map.on('error', (e) => {
    // 空瓦片会被 MapLibre 记为 error，降级为 debug 避免刷屏
    log('debug', `FE::map | ${e.error?.message ?? 'map error'}`)
  })
}

function onMapClick(e: maplibregl.MapMouseEvent) {
  if (!toolStore.isDrawing) return
  // 拖拽节点后松手产生的 click 不参与加点/开新测量
  if (performance.now() < suppressClickUntil) return
  const c: LngLat = [e.lngLat.lng, e.lngLat.lat]
  if (toolStore.mode === 'point') {
    layerStore.appendFeature({
      type: 'Feature',
      geometry: { type: 'Point', coordinates: c },
      properties: { name: `点 ${layerStore.totalFeatures + 1}` },
    })
    return
  }
  // 双击会先后触发 click、click、dblclick；第二次几乎同点的 click 直接忽略，避免完成时多一个重复点
  const now = performance.now()
  if (now - lastClickAt < 320 && lastClickPoint
    && Math.hypot(e.point.x - lastClickPoint.x, e.point.y - lastClickPoint.y) < 6) {
    lastClickAt = 0
    lastClickPoint = null
    return
  }
  lastClickAt = now
  lastClickPoint = { x: e.point.x, y: e.point.y }

  if (toolStore.isMeasure) {
    if (toolStore.measureFinished) {
      // 单击空白：清除上一次结果并立刻开始下一次测量
      toolStore.clearDraft()
    } else if (toolStore.mode === 'measure-polygon' && toolStore.draft.length >= 3 && map) {
      const first = map.project(toolStore.draft[0])
      if (Math.hypot(first.x - e.point.x, first.y - e.point.y) <= 9) {
        finishDraft()
        return
      }
    }
    toolStore.pushDraft(c)
    syncDraft()
    return
  }
  toolStore.pushDraft(c)
  syncDraft()
  updateMeasurePreview()
}

/** 普通画线/画面草稿的量测预览（只在顶部提示里显示长度/面积，不参与新量测 UI）。 */
async function updateMeasurePreview() {
  const d = toolStore.draft
  if (d.length < 2) {
    if (!toolStore.isMeasure) toolStore.setMeasure('')
    return
  }
  try {
    if (toolStore.mode === 'measure-line' || toolStore.mode === 'line') {
      const v = await geomBridge.line(d)
      toolStore.setMeasure(formatDistance(v))
    } else if (d.length >= 3) {
      const v = await geomBridge.polygon(d)
      toolStore.setMeasure(formatArea(v))
    }
  } catch { /* 忽略预览错误 */ }
}

function finishDraft() {
  const d = toolStore.draft
  if (d.length === 0) return
  const isArea = toolStore.mode === 'polygon' || toolStore.mode === 'measure-polygon'
  const min = isArea ? 3 : 2
  if (toolStore.isMeasure) {
    if (toolStore.measureFinished) return
    if (d.length < min) {
      toolStore.setStatus(`至少需要 ${min} 个点`)
      return
    }
    toolStore.finishMeasure()
    toolStore.setStatus(isArea ? '测面积完成' : '测距完成')
    syncDraft()
    return
  }
  if (d.length < min) {
    toolStore.setStatus(`至少需要 ${min} 个点`)
    return
  }
  layerStore.appendFeature({
    type: 'Feature',
    geometry: isArea
      ? { type: 'Polygon', coordinates: [[...d, d[0]]] }
      : { type: 'LineString', coordinates: d },
    properties: { name: `${isArea ? '面' : '线'} ${layerStore.totalFeatures + 1}` },
  })
  toolStore.clearDraft()
  syncDraft()
  toolStore.setStatus(isArea ? '面已绘制' : '线已绘制')
}

function undoPoint() {
  if (toolStore.isMeasure && toolStore.measureFinished) return
  if (!toolStore.draft.length) return
  toolStore.draft.pop()
  syncDraft()
  if (!toolStore.isMeasure) updateMeasurePreview()
}

function cancelVertexDrag() {
  if (dragIdx == null) return
  dragIdx = null
  dragIndex.value = null
  dragStartPoint = null
  dragMoved = false
  if (map) {
    map.dragPan.enable()
    map.getCanvas().style.cursor = ''
  }
}

function onWindowMouseUp() {
  if (dragIdx == null) return
  const idx = dragIdx
  const wasClick = !dragMoved
  dragStartPoint = null
  dragMoved = false
  cancelVertexDrag()
  // 松手后紧跟的 click 不当作加点
  suppressClickUntil = performance.now() + 250
  // 测面积进行中点击起点：闭合多边形
  if (wasClick && toolStore.isMeasure && toolStore.mode === 'measure-polygon'
    && !toolStore.measureFinished && idx === 0 && toolStore.draft.length >= 3) {
    finishDraft()
    return
  }
  syncDraft()
}

async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text)
    return true
  } catch {
    try {
      const ta = document.createElement('textarea')
      ta.value = text
      ta.style.position = 'fixed'
      ta.style.opacity = '0'
      document.body.appendChild(ta)
      ta.select()
      const ok = document.execCommand('copy')
      document.body.removeChild(ta)
      return ok
    } catch {
      return false
    }
  }
}

async function copyMeasureResult() {
  const m = measureInfo.value
  if (!m) return
  const text = m.kind === 'line'
    ? `总长 ${formatDistance(m.total ?? 0)}${m.segments.length > 1 ? `（${m.segments.length} 段）` : ''}`
    : `面积 ${formatArea(m.area ?? 0)}${m.perimeter != null ? `（周长 ${formatDistance(m.perimeter)}）` : ''}`
  const ok = await copyText(text)
  if (ok) toast.success('已复制测量结果', { description: text })
  else toast.error('复制失败，请手动记录结果')
}

function clearMeasureFromCard() {
  cancelVertexDrag()
  toolStore.clearDraft()
  syncDraft()
}

function cancelMeasure() {
  cancelVertexDrag()
  toolStore.clearDraft()
  syncDraft()
  toolStore.setMode('pan')
}

function fitBbox(bbox: [number, number, number, number]) {
  if (!map) return
  map.fitBounds([[bbox[0], bbox[1]], [bbox[2], bbox[3]]], { padding: 60, maxZoom: 14 })
}

function fitToLayer(l: MapLayer) {
  if (l.bbox) fitBbox(l.bbox)
}

/** 打开工程后把视口应用到当前地图。 */
function applyViewport(v: Viewport) {
  if (!map) return
  map.jumpTo({
    center: v.center,
    zoom: v.zoom,
    bearing: v.bearing ?? 0,
    pitch: v.pitch ?? 0,
  })
}

function exportPng(): string | null {
  if (!map) return null
  try {
    return map.getCanvas().toDataURL('image/png')
  } catch (e) {
    log('error', `FE::map | exportPng failed: ${e}`)
    return null
  }
}

defineExpose({ rebuildMap, fitToLayer, fitBbox, applyViewport, exportPng, syncLayers, finishDraft })

onMounted(async () => {
  ensureProtocol()
  await Promise.all([sourceStore.load(), projectStore.init()])
  await taskStore.init()
  rebuildMap()
  window.addEventListener('keydown', onKey)
  window.addEventListener('mouseup', onWindowMouseUp)
  window.addEventListener('blur', cancelVertexDrag)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKey)
  window.removeEventListener('mouseup', onWindowMouseUp)
  window.removeEventListener('blur', cancelVertexDrag)
  if (rebuildTimer) clearTimeout(rebuildTimer)
  if (syncTimer) clearTimeout(syncTimer)
  if (measureRaf) cancelAnimationFrame(measureRaf)
  clearMeasureMarkers()
  if (map) map.remove()
})

function isEditableTarget(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null
  if (!el || !el.tagName) return false
  return el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable
}

function onKey(e: KeyboardEvent) {
  // 焦点在输入框（任务重命名等）时不抢键
  if (isEditableTarget(e.target)) return
  if (e.key === 'Escape') {
    cancelVertexDrag()
    toolStore.clearDraft()
    syncDraft()
    toolStore.setMode('pan')
    if (map) map.getCanvas().style.cursor = ''
  } else if (e.key === 'Enter' && toolStore.isDrawing) {
    e.preventDefault()
    finishDraft()
  } else if ((e.key === 'Backspace' || e.key === 'Delete') && toolStore.isDrawing) {
    if (toolStore.draft.length && !(toolStore.isMeasure && toolStore.measureFinished)) {
      e.preventDefault()
      undoPoint()
    }
  } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z' && toolStore.draft.length) {
    if (toolStore.isMeasure && toolStore.measureFinished) return
    e.preventDefault()
    undoPoint()
  }
}

/** 图层同步与底图重建各用独立定时器，避免互相取消导致底图留在旧源。 */
function scheduleSync() {
  if (syncTimer) clearTimeout(syncTimer)
  syncTimer = window.setTimeout(() => syncLayers(), 40)
}

// 量测状态同步到状态栏文字（与底部卡片数值一致）
watch(measureInfo, (m) => {
  if (!toolStore.isMeasure || !m) return
  if (m.kind === 'line') toolStore.setMeasure(m.total != null ? formatDistance(m.total) : '')
  else toolStore.setMeasure(m.area != null ? formatArea(m.area) : '')
}, { immediate: true })

// 量测光标移动 → 实时橡皮筋与光标提示（rAF 合并）
watch(() => toolStore.cursor, () => {
  if (!toolStore.isMeasure || toolStore.measureFinished || dragIndex.value != null) return
  scheduleMeasureSync(false)
})

watch(() => toolStore.mode, () => {
  cancelVertexDrag()
  if (map) map.getCanvas().style.cursor = ''
  syncDraft()
})
watch(() => toolStore.measureFinished, () => syncDraft())
watch(() => toolStore.draft.length, () => syncDraft())
// 底图切换 → 重建地图（视口与图层栈由 store 恢复）
watch(() => sourceStore.activeId, () => {
  if (!map) return // 首次建图由 onMounted 负责，避免启动建两次
  if (rebuildTimer) clearTimeout(rebuildTimer)
  rebuildTimer = window.setTimeout(() => rebuildMap(), 120)
})
// 图层、叠加层、栈顺序变化 → 增量同步
watch(() => layerStore.revision, scheduleSync)
watch(() => overlayStore.revision, scheduleSync)
watch(() => projectStore.stack.join('|'), scheduleSync)
// 进入/退出绘制时切换双击缩放，避免双击完成时地图被放大
watch(() => toolStore.isDrawing, (drawing) => {
  if (!map) return
  if (drawing) map.doubleClickZoom.disable()
  else map.doubleClickZoom.enable()
  if (!drawing) cancelVertexDrag()
})
// 切换/新建/导入任务 → 应用新视口并同步图层（底图变化由 activeId 监听触发重建）
watch(() => taskStore.applyRevision, () => {
  if (!map) return
  applyViewport(projectStore.viewport)
  scheduleSync()
})

const ready = computed(() => !!sourceStore.active)
</script>

<template>
  <div class="relative h-full w-full bg-muted">
    <div ref="container" :class="['h-full w-full', toolStore.isMeasure && 'measure-cursor']" />
    <div v-if="!ready" class="absolute inset-0 flex items-center justify-center text-sm text-muted-foreground">
      正在初始化图源…
    </div>
    <div v-if="coordTip" class="cursor-coord" :style="coordTip.style">{{ coordTip.text }}</div>
    <div v-if="toolStore.mode === 'point' || (toolStore.isDrawing && !toolStore.isMeasure)"
      class="pointer-events-none absolute left-1/2 top-3 z-10 -translate-x-1/2 rounded-md border bg-card px-3 py-1.5 text-xs shadow-sm">
      <template v-if="toolStore.mode === 'point'">单击地图放点 · Esc 退出</template>
      <template v-else>
        单击加点 · 双击/回车完成 · Esc 取消<span v-if="toolStore.measureText"> · {{ toolStore.measureText }}</span>
      </template>
    </div>

    <!-- 量测卡片：进行中可撤销/完成/取消；完成后保留结果，可复制/清除并可拖动节点微调 -->
    <div v-if="measureInfo" class="measure-card" @mousedown.stop @dblclick.stop @contextmenu.stop @wheel.stop>
      <div class="flex items-center gap-3">
        <div class="flex min-w-0 flex-col">
          <span class="text-[11px] font-medium text-muted-foreground">{{ measureTitle }}</span>
          <div class="flex items-baseline gap-2">
            <span class="text-lg font-semibold leading-tight tabular-nums">
              {{ measureInfo.kind === 'line'
                ? (measureInfo.total != null ? formatDistance(measureInfo.total) : '—')
                : (measureInfo.area != null ? formatArea(measureInfo.area) : '—') }}
            </span>
            <span v-if="measureInfo.perimeter != null" class="text-[11px] tabular-nums text-muted-foreground">
              周长 {{ formatDistance(measureInfo.perimeter) }}
            </span>
            <span v-if="measureInfo.segments.length > 0" class="text-[11px] tabular-nums text-muted-foreground">
              {{ measureInfo.segments.length }} {{ measureInfo.kind === 'line' ? '段' : '边' }}
            </span>
          </div>
        </div>
        <div class="ml-auto flex shrink-0 items-center gap-1">
          <template v-if="!measureInfo.finished">
            <Button variant="ghost" class="h-7 px-2 text-xs"
              :disabled="measureInfo.points.length === 0" @click="undoPoint">撤销</Button>
            <Button variant="secondary" class="h-7 px-2 text-xs"
              :disabled="!measureInfo.canFinish" @click="finishDraft">完成</Button>
            <Button variant="ghost" size="icon" class="size-7" aria-label="取消测量" title="取消（Esc）"
              @click="cancelMeasure">
              <X class="size-3.5" />
            </Button>
          </template>
          <template v-else>
            <Button variant="secondary" class="h-7 px-2 text-xs" @click="copyMeasureResult">
              <Copy class="size-3" /> 复制
            </Button>
            <Button variant="ghost" class="h-7 px-2 text-xs" @click="clearMeasureFromCard">
              <Trash2 class="size-3" /> 清除
            </Button>
          </template>
        </div>
      </div>
      <div class="text-[11px] leading-4 text-muted-foreground">{{ measureHint }}</div>
    </div>
  </div>
</template>
