<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import maplibregl, { type Map as MlMap, type MercatorCoordinate, type StyleSpecification } from 'maplibre-gl'
import { Copy, Tablet, Trash2, X } from 'lucide-vue-next'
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
import type { GeoFeature, MapLayer, GeometryKind, LayerStyle, Viewport } from '@/types'
import { DEFAULT_STYLE } from '@/types'
import {
  CASING_EXTRA, dashArray, geoTypeOf, resolveAreaStyle, resolveLineStyle, resolvePointStyle,
} from '@/lib/style'
import { makeRefPath, SnapIndex, type RefPath, type XY } from '@/lib/snap'
import {
  resolveClosure, stitchStroke, SNAP_CLOSE_DIST, type SnapAttach, type StrokeSample,
} from '@/lib/handdraw'

const sourceStore = useSourceStore()
const overlayStore = useOverlayStore()
const layerStore = useLayerStore()
const projectStore = useProjectStore()
const taskStore = useTaskStore()
const toolStore = useToolStore()

const emit = defineEmits<{ (e: 'interact'): void }>()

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

/** 手绘模式的笔尖圆环：Wacom 悬停时跟随笔尖，吸附时变蓝、靠近起点可闭合时变绿放大 */
const penRingEl = ref<HTMLDivElement | null>(null)
const ringVisible = ref(false)
const ringMode = ref<'' | 'snap' | 'close'>('')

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
const PEN_SOURCE = '__pen'
const PEN_LAYER_TRAIL = '__pen-trail'
const PEN_LAYER_CASE = '__pen-case'
const PEN_LAYER_SNAP = '__pen-snap'
const PEN_LAYER_DOT = '__pen-dot'
const PEN_LAYER_START = '__pen-start'
const PEN_LAYER_ORDER = [
  PEN_LAYER_TRAIL, PEN_LAYER_CASE, PEN_LAYER_SNAP, PEN_LAYER_DOT, PEN_LAYER_START,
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

const LINE_LAYOUT = { 'line-join': 'round', 'line-cap': 'round' } as const

/** 线 / 面边线的 paint：按线型给 line-dasharray，外描边层固定实线。 */
function strokePaint(color: string, opacity: number, width: number, dash: LayerStyle['dash']): Record<string, unknown> {
  const paint: Record<string, unknown> = {
    'line-color': color,
    'line-opacity': opacity,
    'line-width': width,
  }
  const arr = dashArray(dash)
  if (arr) paint['line-dasharray'] = arr
  return paint
}

/**
 * 名称标注层：按 geometry kind 生成 symbol 层。
 * 中文由 MapLibre 本地字形绘制（localIdeographFontFamily），不依赖在线 glyph 服务；
 * 点层标注围绕圆点四向自动避让，多边形置于质心，线沿走向排布。
 */
function labelLayerSpec(base: string, source: string, geo: 'Point' | 'LineString' | 'Polygon', prop: string): Record<string, unknown> {
  const isLine = geo === 'LineString'
  const isArea = geo === 'Polygon'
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
    filter: ['all', ['==', ['geometry-type'], geo], ['!=', text, '']],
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
  // 图层数据 / 样式变了，参照磁吸索引下次用时重建（样式改动不会真正影响几何，但重建成本低）
  invalidateRefIndex()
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
    const geoFilter = (geo: string) => ['==', ['geometry-type'], geo] as never
    for (const kind of l.kinds) {
      const s = l.styles[kind] ?? DEFAULT_STYLE
      const base = `usr-${l.id}-${kind}`
      if (kind === 'Polygon' || kind === 'MultiPolygon') {
        const a = resolveAreaStyle(s)
        map.addLayer({
          id: `${base}-fill`, type: 'fill', source: sid, filter: geoFilter('Polygon'),
          paint: { 'fill-color': a.fillColor, 'fill-opacity': a.fillOpacity } as never,
        })
        if (a.strokeWidth > 0) {
          // 外描边在彩色边线下面垫一条更宽的纯色线；两者都只用多边形要素
          if (a.strokeCasing) {
            map.addLayer({
              id: `${base}-case`, type: 'line', source: sid, filter: geoFilter('Polygon'), layout: LINE_LAYOUT,
              paint: strokePaint(a.casingColor, a.strokeOpacity, a.strokeWidth + CASING_EXTRA * 2, 'solid') as never,
            })
          }
          map.addLayer({
            id: `${base}-line`, type: 'line', source: sid, filter: geoFilter('Polygon'), layout: LINE_LAYOUT,
            paint: strokePaint(a.strokeColor, a.strokeOpacity, a.strokeWidth, a.strokeDash) as never,
          })
        }
      } else if (kind === 'LineString' || kind === 'MultiLineString') {
        const p = resolveLineStyle(s)
        if (p.casing) {
          map.addLayer({
            id: `${base}-case`, type: 'line', source: sid, filter: geoFilter('LineString'), layout: LINE_LAYOUT,
            paint: strokePaint(p.casingColor, p.opacity, p.width + CASING_EXTRA * 2, 'solid') as never,
          })
        }
        map.addLayer({
          id: `${base}-line`, type: 'line', source: sid, filter: geoFilter('LineString'), layout: LINE_LAYOUT,
          paint: strokePaint(p.color, p.opacity, p.width, p.dash) as never,
        })
      } else {
        const c = resolvePointStyle(s)
        map.addLayer({
          id: `${base}-circle`, type: 'circle', source: sid, filter: geoFilter('Point'),
          paint: { 'circle-radius': c.radius, 'circle-color': c.color, 'circle-opacity': c.opacity } as never,
        })
      }
    }
    // 内置专题层的名称标注固定显示；普通导入图层仅在样式开启 showLabels 时显示。
    // 同一几何大类（点 / 线 / 面）只生成一层标注，Multi* 已由 geometry-type 归一。
    if (labelProp) {
      const labeled = new Set<string>()
      for (const kind of l.kinds) {
        const s = l.styles[kind] ?? DEFAULT_STYLE
        if (!(s.showLabels || l.builtinId)) continue
        const geo = geoTypeOf(kind)
        if (labeled.has(geo)) continue
        labeled.add(geo)
        map.addLayer(labelLayerSpec(`usr-${l.id}-${geo}`, sid, geo, labelProp) as never)
      }
    }
  }
  syncDraft()
  bringDraftToFront()
}

function bringDraftToFront() {
  if (!map) return
  for (const id of [DRAFT_LAYER_LINE, DRAFT_LAYER_POINT, ...PEN_LAYER_ORDER, ...MEASURE_LAYER_ORDER]) {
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
    ensurePenLayers()
    if (!stroke) clearPenPreview()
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

// ===================== 手绘 / 参照磁吸 / 双指手势 / 视野锁定 =====================

interface ActiveStroke {
  pointerId: number
  pointerType: string
  samples: StrokeSample[]
  lastRawX: number
  lastRawY: number
  snapped: boolean
  snapOn: boolean
  snapIndex: SnapIndex | null
  /** 已绘制屏幕长度（px），用于闭合提示 */
  len: number
}

const SNAP_ENTER = 12
const SNAP_LEAVE = 20
const SAMPLE_STEP = 1.2

let stroke: ActiveStroke | null = null
let strokeRaf = 0
let pan: { pointerId: number; lastX: number; lastY: number } | null = null
let spaceDown = false
let penActive = false
let penGuardUntil = 0
/** 纯笔导航：双击按住拖动缩放的状态（锚点为双击处的地理坐标） */
interface PenZoomState {
  pointerId: number
  x0: number
  y0: number
  zoom0: number
  anchor: MercatorCoordinate
  /** 第二击后是否真的拖动过（没拖动则按「笔双击」放大一档处理） */
  moved: boolean
}
let penZoom: PenZoomState | null = null
/** 笔事件刚结束后的一小段时间内，屏蔽浏览器补发的兼容 click/dblclick（否则 MapLibre 会重复缩放/加点） */
let penCompatBlockUntil = 0
let penDown: { pointerId: number; x: number; y: number; t: number } | null = null
let penPanPending: { pointerId: number; x: number; y: number } | null = null
let lastPenTap: { t: number; x: number; y: number } | null = null
/** 逐点绘制时上一次笔尖轻点的位置，用来识别「笔双击 = 完成」 */
let penLastClick: { t: number; x: number; y: number } | null = null
const PEN_TAP_WINDOW = 420
const PEN_TAP_DIST = 24
const PEN_PAN_THRESHOLD = 4
const PEN_ZOOM_PER_PX = 0.01
const rawTouches = new Map<number, { x: number; y: number }>()
const activePointers = new Map<number, string>()
const debugSeen = { pen: false, touch: false, mouse: false }
const debugHistory: string[] = []
let lastDebugAt = 0
let lastDebugButtons = -1
let lastDebugType = ''
let lastPenEventAt = -1e9
let debugLast: { phase: string; type: string; button: number; buttons: number; pressure: number } | null = null
/** 诊断面板记录滚轮（鼠标滚轮 / Wacom 侧键 Pan-Scroll 都会走 wheel 事件） */
const debugWheel = { count: 0, dx: 0, dy: 0, mode: 0, ctrl: false, shift: false, penRecent: false, at: 0 }
let debugContextCount = 0

/** 解码 PointerEvent.buttons 位掩码，方便识别笔侧键/中键等 */
function describeButtons(buttons: number): string {
  if (!buttons) return '无'
  const names: string[] = []
  if (buttons & 1) names.push('主键1')
  if (buttons & 2) names.push('次键2')
  if (buttons & 4) names.push('中键4')
  if (buttons & 8) names.push('X1-8')
  if (buttons & 16) names.push('X2-16')
  if (buttons & 32) names.push('橡皮32')
  return names.length ? names.join('+') : `其他${buttons}`
}

interface TouchGesture {
  ids: [number, number]
  d0: number
  anchor: MercatorCoordinate
  zoom0: number
}
let gesture: TouchGesture | null = null
let gestureRaf = 0
let awaitAllUp = false

let refIndex: SnapIndex | null = null
let refIndexDirty = true
const freehandUndo: { layerId: string; feature: GeoFeature }[] = []

function invalidateRefIndex() {
  refIndexDirty = true
}

/** 粗略判断要素的经纬度范围是否与当前视野（外扩 25%）相交，用于跳过离屏要素。 */
function featureIntersectsView(coords: unknown, west: number, south: number, east: number, north: number): boolean {
  let minX = Infinity
  let minY = Infinity
  let maxX = -Infinity
  let maxY = -Infinity
  const walk = (c: unknown) => {
    if (!Array.isArray(c)) return
    if (typeof c[0] === 'number' && typeof c[1] === 'number') {
      const x = c[0]
      const y = c[1]
      if (x < minX) minX = x
      if (x > maxX) maxX = x
      if (y < minY) minY = y
      if (y > maxY) maxY = y
      return
    }
    for (const item of c) walk(item)
  }
  walk(coords)
  if (!Number.isFinite(minX)) return false
  return !(maxX < west || minX > east || maxY < south || minY > north)
}

/**
 * 参照磁吸索引：把可见矢量图层（线要素 + 多边形边线，排除当前正在绘画的图层）投影到屏幕，
 * 懒构建并缓存；图层 / 视野 / 当前图层变化时失效。
 */
function getRefIndex(): SnapIndex | null {
  if (!map || !mapLoaded) return null
  if (!refIndexDirty) return refIndex
  refIndexDirty = false
  refIndex = null
  const active = layerStore.active
  const excludeId = active && !active.builtinId ? active.id : ''
  const b = map.getBounds()
  const lngSpan = Math.max(0.01, b.getEast() - b.getWest())
  const latSpan = Math.max(0.01, b.getNorth() - b.getSouth())
  const west = b.getWest() - lngSpan * 0.25
  const east = b.getEast() + lngSpan * 0.25
  const south = b.getSouth() - latSpan * 0.25
  const north = b.getNorth() + latSpan * 0.25
  const paths: RefPath[] = []
  const addPath = (coords: unknown, closed: boolean) => {
    if (!Array.isArray(coords) || coords.length < 2) return
    const pts: XY[] = []
    for (const c of coords as unknown[]) {
      if (!Array.isArray(c) || typeof c[0] !== 'number' || typeof c[1] !== 'number') return
      if (!Number.isFinite(c[0]) || !Number.isFinite(c[1])) return
      const p = map!.project([c[0], c[1]] as [number, number])
      pts.push({ x: p.x, y: p.y })
    }
    const rp = makeRefPath(paths.length, pts, closed)
    if (rp) paths.push(rp)
  }
  for (const l of layerStore.layers) {
    if (!l.visible || l.id === excludeId) continue
    for (const f of l.collection.features) {
      const g = f.geometry as { type?: string; coordinates?: unknown } | undefined
      if (!g || !g.coordinates) continue
      const type = g.type
      if (type !== 'LineString' && type !== 'MultiLineString' && type !== 'Polygon' && type !== 'MultiPolygon') continue
      if (!featureIntersectsView(g.coordinates, west, south, east, north)) continue
      if (type === 'LineString') addPath(g.coordinates, false)
      else if (type === 'MultiLineString') for (const part of g.coordinates as unknown[]) addPath(part, false)
      else if (type === 'Polygon') for (const ring of g.coordinates as unknown[]) addPath(ring, true)
      else for (const poly of g.coordinates as unknown[]) for (const ring of poly as unknown[]) addPath(ring, true)
    }
  }
  if (!paths.length) return null
  const el = container.value
  const w = el?.clientWidth ?? 0
  const h = el?.clientHeight ?? 0
  refIndex = new SnapIndex(paths, 24, { minX: -60, minY: -60, maxX: w + 60, maxY: h + 60 })
  return refIndex
}

/** 手绘实时预览图层：普通笔迹（橙）、吸附段（蓝 + 白衬底 + 圆点）、起点（绿）。 */
function ensurePenLayers() {
  if (!map || !mapLoaded) return
  if (map.getSource(PEN_SOURCE)) return
  map.addSource(PEN_SOURCE, { type: 'geojson', data: { type: 'FeatureCollection', features: [] } as never })
  map.addLayer({
    id: PEN_LAYER_TRAIL, type: 'line', source: PEN_SOURCE,
    filter: ['==', ['get', 'kind'], 'trail'],
    layout: { 'line-join': 'round', 'line-cap': 'round' },
    paint: { 'line-color': '#f59e0b', 'line-width': 2.2, 'line-opacity': 0.95 },
  })
  map.addLayer({
    id: PEN_LAYER_CASE, type: 'line', source: PEN_SOURCE,
    filter: ['==', ['get', 'kind'], 'snap'],
    layout: { 'line-join': 'round', 'line-cap': 'round' },
    paint: { 'line-color': '#ffffff', 'line-width': 6, 'line-opacity': 0.92 },
  })
  map.addLayer({
    id: PEN_LAYER_SNAP, type: 'line', source: PEN_SOURCE,
    filter: ['==', ['get', 'kind'], 'snap'],
    layout: { 'line-join': 'round', 'line-cap': 'round' },
    paint: { 'line-color': '#2563eb', 'line-width': 2.8 },
  })
  map.addLayer({
    id: PEN_LAYER_DOT, type: 'circle', source: PEN_SOURCE,
    filter: ['==', ['get', 'kind'], 'snapdot'],
    paint: {
      'circle-radius': 2.4, 'circle-color': '#2563eb',
      'circle-stroke-color': '#ffffff', 'circle-stroke-width': 1,
    },
  })
  map.addLayer({
    id: PEN_LAYER_START, type: 'circle', source: PEN_SOURCE,
    filter: ['==', ['get', 'kind'], 'start'],
    paint: {
      'circle-radius': 4.5, 'circle-color': '#16a34a',
      'circle-stroke-color': '#ffffff', 'circle-stroke-width': 1.5,
    },
  })
}

function buildPenFeatures(): Record<string, unknown>[] {
  const s = stroke
  if (!s || !map || s.samples.length === 0) return []
  const toLL = (p: XY) => {
    const ll = map!.unproject([p.x, p.y])
    return [ll.lng, ll.lat]
  }
  const feats: Record<string, unknown>[] = []
  const trail = s.samples.map((p) => toLL(p))
  if (trail.length >= 2) {
    feats.push({ type: 'Feature', properties: { kind: 'trail' }, geometry: { type: 'LineString', coordinates: trail } })
  }
  feats.push({ type: 'Feature', properties: { kind: 'start' }, geometry: { type: 'Point', coordinates: trail[0] } })
  let i = 0
  while (i < s.samples.length) {
    const att = s.samples[i].snap
    if (!att) {
      i++
      continue
    }
    const pid = att.pathId
    let j = i
    while (j + 1 < s.samples.length) {
      const nx = s.samples[j + 1].snap
      if (!nx || nx.pathId !== pid) break
      j++
    }
    if (j > i) {
      const seg = s.samples.slice(i, j + 1).map((p) => toLL(p))
      feats.push({ type: 'Feature', properties: { kind: 'snap' }, geometry: { type: 'LineString', coordinates: seg } })
      const step = Math.max(1, Math.ceil((j - i) / 10))
      for (let k = i; k <= j; k += step) {
        feats.push({ type: 'Feature', properties: { kind: 'snapdot' }, geometry: { type: 'Point', coordinates: trail[k] } })
      }
      feats.push({ type: 'Feature', properties: { kind: 'snapdot' }, geometry: { type: 'Point', coordinates: trail[j] } })
    } else {
      feats.push({ type: 'Feature', properties: { kind: 'snapdot' }, geometry: { type: 'Point', coordinates: trail[i] } })
    }
    i = j + 1
  }
  return feats
}

function schedulePenPreview() {
  if (strokeRaf) return
  strokeRaf = window.requestAnimationFrame(() => {
    strokeRaf = 0
    if (!map || !mapLoaded) return
    const src = map.getSource(PEN_SOURCE) as maplibregl.GeoJSONSource | undefined
    if (!src) return
    src.setData({ type: 'FeatureCollection', features: buildPenFeatures() } as never)
  })
}

function clearPenPreview() {
  if (strokeRaf) {
    cancelAnimationFrame(strokeRaf)
    strokeRaf = 0
  }
  if (!map) return
  const src = map.getSource(PEN_SOURCE) as maplibregl.GeoJSONSource | undefined
  if (src) src.setData({ type: 'FeatureCollection', features: [] } as never)
}

function renderDebugInfo() {
  const lines: string[] = []
  const l = debugLast
  if (l) {
    const head = [`最近事件：pointer${l.phase} · ${l.type} button=${l.button} buttons=${l.buttons}（${describeButtons(l.buttons)}）`]
    if (l.type === 'pen') head.push(`pressure=${(l.pressure ?? 0).toFixed(2)}`)
    lines.push(head.join(' '))
  } else {
    lines.push('最近事件：—')
  }
  let pen = 0
  let touch = 0
  let mouse = 0
  for (const t of activePointers.values()) {
    if (t === 'pen') pen++
    else if (t === 'touch') touch++
    else mouse++
  }
  lines.push(`当前按下：笔 ${pen} · 手指 ${touch} · 鼠标 ${mouse}`)
  lines.push(`本次已识别：笔 ${debugSeen.pen ? '✓' : '—'} · 手指 ${debugSeen.touch ? '✓' : '—'} · 鼠标 ${debugSeen.mouse ? '✓' : '—'}`)
  if (debugWheel.count > 0) {
    lines.push(`滚轮：共 ${debugWheel.count} 次 · 最近 Δx=${debugWheel.dx} Δy=${debugWheel.dy} deltaMode=${debugWheel.mode} ctrl=${debugWheel.ctrl ? '是' : '否'} shift=${debugWheel.shift ? '是' : '否'} · 250ms 内有笔事件：${debugWheel.penRecent ? '是' : '否'}`)
  } else {
    lines.push('滚轮：尚未收到（鼠标滚轮 / 笔侧键 Pan/Scroll 都会显示在这里）')
  }
  if (debugContextCount > 0) lines.push(`右键菜单事件：${debugContextCount} 次`)
  if (debugSeen.pen && debugSeen.touch) lines.push('结论：能区分笔与手指，双指手势可用')
  else if (debugSeen.pen) lines.push('结论：已识别到笔；请双指碰一下触控区，确认能看到「手指」')
  else if (debugSeen.touch) lines.push('结论：能收到手指触控，但还没收到笔（悬停或落笔一下）')
  else lines.push('结论：尚未收到笔或手指事件；若板子已连接，请检查 Wacom 驱动是否启用 Windows Ink')
  if (debugHistory.length) {
    lines.push('笔事件序列：')
    for (const h of debugHistory.slice(-4)) lines.push(`  ${h}`)
  }
  toolStore.setPointerInfo(lines.join('\n'))
}

function notePointer(e: PointerEvent, phase: string) {
  const type = e.pointerType || 'mouse'
  if (type === 'pen') {
    debugSeen.pen = true
    lastPenEventAt = performance.now()
  } else if (type === 'touch') debugSeen.touch = true
  else debugSeen.mouse = true
  if (!toolStore.pointerDebug) return
  const now = performance.now()
  const stateChanged = e.buttons !== lastDebugButtons || type !== lastDebugType
  if (phase === 'move' && !stateChanged && now - lastDebugAt < 120) return
  lastDebugAt = now
  lastDebugButtons = e.buttons
  lastDebugType = type
  debugLast = { phase, type, button: e.button, buttons: e.buttons, pressure: e.pressure ?? 0 }
  if (type === 'pen' && (phase === 'down' || phase === 'up' || phase === 'cancel' || stateChanged)) {
    debugHistory.push(`pointer${phase} · ${type} · button=${e.button} buttons=${e.buttons}（${describeButtons(e.buttons)}）`)
    if (debugHistory.length > 5) debugHistory.shift()
  }
  renderDebugInfo()
}

/** 记录滚轮事件：用来判断 Wacom 侧键「Pan/Scroll」在页面里到底是滚轮还是指针按键。 */
function noteWheel(e: WheelEvent) {
  debugWheel.count++
  debugWheel.dx = Math.round(e.deltaX * 10) / 10
  debugWheel.dy = Math.round(e.deltaY * 10) / 10
  debugWheel.mode = e.deltaMode
  debugWheel.ctrl = e.ctrlKey
  debugWheel.shift = e.shiftKey
  const now = performance.now()
  debugWheel.penRecent = now - lastPenEventAt < 250
  if (!toolStore.pointerDebug) return
  if (now - debugWheel.at < 90) return
  debugWheel.at = now
  renderDebugInfo()
}

/** 更新笔尖圆环（位置 + 状态：普通 / 吸附蓝 / 靠近起点可闭合绿）。 */
function refreshRing(e: PointerEvent, onCanvas: boolean) {
  const el = penRingEl.value
  if (!el || !container.value) {
    ringVisible.value = false
    return
  }
  if (!toolStore.isFreehand || e.pointerType === 'touch' || !onCanvas) {
    ringVisible.value = false
    ringMode.value = ''
    return
  }
  const rect = container.value.getBoundingClientRect()
  const x = e.clientX - rect.left
  const y = e.clientY - rect.top
  el.style.left = `${x}px`
  el.style.top = `${y}px`
  ringVisible.value = true
  let mode: '' | 'snap' | 'close' = ''
  if (stroke) {
    if (stroke.snapped) mode = 'snap'
    else {
      const first = stroke.samples[0]
      if (first && stroke.len >= 30 && Math.hypot(x - first.x, y - first.y) <= SNAP_CLOSE_DIST) mode = 'close'
    }
  } else if (toolStore.refSnap && !e.altKey) {
    const idx = getRefIndex()
    if (idx && idx.nearest(x, y, SNAP_ENTER)) mode = 'snap'
  }
  if (ringMode.value !== mode) ringMode.value = mode
}

function pushStrokePoint(cx: number, cy: number, altKey: boolean, force = false): boolean {
  const s = stroke
  if (!s) return false
  if (!force && Math.hypot(cx - s.lastRawX, cy - s.lastRawY) < SAMPLE_STEP) return false
  s.lastRawX = cx
  s.lastRawY = cy
  let px = cx
  let py = cy
  let attach: SnapAttach | null = null
  if (s.snapOn && s.snapIndex && !altKey) {
    const hit = s.snapIndex.nearest(cx, cy, s.snapped ? SNAP_LEAVE : SNAP_ENTER)
    if (hit) {
      px = hit.x
      py = hit.y
      attach = { pathId: hit.pathId, s: hit.s }
      s.snapped = true
    } else {
      s.snapped = false
    }
  } else {
    s.snapped = false
  }
  const last = s.samples[s.samples.length - 1]
  if (last) {
    if (!attach && !last.snap && Math.hypot(px - last.x, py - last.y) < 0.8 && !force) return false
    s.len += Math.hypot(px - last.x, py - last.y)
  }
  s.samples.push({ x: px, y: py, snap: attach })
  return true
}

function startStroke(e: PointerEvent) {
  if (!map || !mapLoaded || !container.value) return
  const rect = container.value.getBoundingClientRect()
  const snapOn = toolStore.refSnap
  stroke = {
    pointerId: e.pointerId,
    pointerType: e.pointerType,
    samples: [],
    lastRawX: -1e9,
    lastRawY: -1e9,
    snapped: false,
    snapOn,
    snapIndex: snapOn ? getRefIndex() : null,
    len: 0,
  }
  pushStrokePoint(e.clientX - rect.left, e.clientY - rect.top, e.altKey, true)
  ringMode.value = stroke.snapped ? 'snap' : ''
  schedulePenPreview()
}

function cancelStroke() {
  if (!stroke) return
  stroke = null
  ringMode.value = ''
  clearPenPreview()
}

/** 松手判定：抽稀/磁吸替换 → 首尾相交裁尾闭合 / 端点吸附闭合 → 落成面或线。 */
function finishStroke() {
  const s = stroke
  stroke = null
  ringMode.value = ''
  if (!map || !s) {
    clearPenPreview()
    return
  }
  const stitched = stitchStroke(s.samples, s.snapIndex)
  const res = resolveClosure(stitched)
  if (res.kind === 'discard') {
    clearPenPreview()
    return
  }
  const pts = res.kind === 'open' ? res.pts : res.loop
  const coords: [number, number][] = []
  for (const p of pts) {
    const ll = map.unproject([p.x, p.y])
    if (!Number.isFinite(ll.lng) || !Number.isFinite(ll.lat)) continue
    coords.push([ll.lng, ll.lat])
  }
  if (coords.length < (res.kind === 'open' ? 2 : 3)) {
    clearPenPreview()
    return
  }
  const serial = layerStore.totalFeatures + 1
  let feature: GeoFeature
  if (res.kind === 'open') {
    feature = {
      type: 'Feature',
      geometry: { type: 'LineString', coordinates: coords },
      properties: { name: `线 ${serial}`, drawn: 'freehand' },
    }
  } else {
    const ring = [...coords, [coords[0][0], coords[0][1]] as [number, number]]
    feature = {
      type: 'Feature',
      geometry: { type: 'Polygon', coordinates: [ring] },
      properties: { name: `面 ${serial}`, drawn: 'freehand', closed: res.kind },
    }
  }
  layerStore.appendFeature(feature)
  freehandUndo.push({ layerId: layerStore.activeId, feature })
  if (freehandUndo.length > 100) freehandUndo.shift()
  if (res.kind === 'loop' && Math.max(res.trimmedHead, res.trimmedTail) >= 6) {
    toast.success('已自动闭合成面', { description: '首尾相交处闭合，多余笔头笔尾已裁掉 · Ctrl+Z 撤销' })
  }
  clearPenPreview()
}

function undoFreehand(): boolean {
  while (freehandUndo.length) {
    const u = freehandUndo.pop()!
    if (layerStore.removeFeature(u.layerId, u.feature)) {
      toast('已撤销上一笔', { duration: 1500 })
      return true
    }
  }
  return false
}

// ---- 自定义平移（手绘模式下空格/笔侧键/中键拖动，替代被禁用的 MapLibre 拖拽） ----

function startPan(e: PointerEvent) {
  if (!map || toolStore.viewLocked) return
  pan = { pointerId: e.pointerId, lastX: e.clientX, lastY: e.clientY }
  map.getCanvas().style.cursor = 'grabbing'
  emit('interact')
}

function stopPan() {
  if (!pan) return
  pan = null
  if (map) map.getCanvas().style.cursor = ''
}

function movePan(e: PointerEvent) {
  if (!pan || !map || e.pointerId !== pan.pointerId) return
  const dx = e.clientX - pan.lastX
  const dy = e.clientY - pan.lastY
  pan.lastX = e.clientX
  pan.lastY = e.clientY
  if (dx || dy) map.panBy([-dx, -dy], { duration: 0 })
}

function endPan(e: PointerEvent) {
  if (pan && e.pointerId === pan.pointerId) stopPan()
}

// ---- 纯笔导航：非手绘状态笔拖平移；浏览/手绘状态双击按住上下拖缩放 ----

function clearPenNav() {
  if (penZoom && map) map.getCanvas().style.cursor = ''
  penZoom = null
  penPanPending = null
  penDown = null
  lastPenTap = null
  penLastClick = null
}

/** 第二下笔尖落下且距上一击很近、很快：进入「双击按住拖动缩放」。 */
function tryStartPenZoom(e: PointerEvent): boolean {
  if (!map || !container.value || toolStore.viewLocked) return false
  // 点/线/面/量测模式里双击用来完成绘制，不抢
  if (!(toolStore.isFreehand || toolStore.mode === 'pan')) return false
  if (!lastPenTap) return false
  const now = performance.now()
  if (now - lastPenTap.t > PEN_TAP_WINDOW) return false
  if (Math.hypot(e.clientX - lastPenTap.x, e.clientY - lastPenTap.y) > PEN_TAP_DIST) return false
  const pt = canvasPoint(e)
  const ll = map.unproject([pt.x, pt.y])
  penZoom = {
    pointerId: e.pointerId,
    x0: pt.x,
    y0: pt.y,
    zoom0: map.getZoom(),
    anchor: maplibregl.MercatorCoordinate.fromLngLat([ll.lng, ll.lat]),
    moved: false,
  }
  penPanPending = null
  lastPenTap = null
  penLastClick = null
  ringVisible.value = false
  map.getCanvas().style.cursor = 'ns-resize'
  emit('interact')
  return true
}

function movePenZoom(e: PointerEvent) {
  if (!penZoom || !map || !container.value) return
  const pt = canvasPoint(e)
  // 向上拖 = 放大；向下拖 = 缩小（每像素 0.01 级）
  const dy = penZoom.y0 - pt.y
  if (Math.abs(dy) >= 4) penZoom.moved = true
  const z = Math.min(map.getMaxZoom(), Math.max(map.getMinZoom(), penZoom.zoom0 + dy * PEN_ZOOM_PER_PX))
  const w = container.value.clientWidth
  const h = container.value.clientHeight
  // 与双指手势同一锚点公式：双击点下的地理坐标在缩放时保持不动
  const world = 512 * Math.pow(2, z)
  const wx = penZoom.anchor.x - (penZoom.x0 - w / 2) / world
  const wy = penZoom.anchor.y - (penZoom.y0 - h / 2) / world
  const center = new maplibregl.MercatorCoordinate(wx, wy).toLngLat()
  map.jumpTo({ center: [center.lng, center.lat], zoom: z, bearing: 0, pitch: 0 })
}

/** 非手绘状态：笔尖移动超过阈值后转为平移；松手后的这次点按不当作加点。 */
function tryStartPenPan(e: PointerEvent): boolean {
  if (!penPanPending || e.pointerId !== penPanPending.pointerId) return false
  if (Math.hypot(e.clientX - penPanPending.x, e.clientY - penPanPending.y) < PEN_PAN_THRESHOLD) return false
  penPanPending = null
  lastPenTap = null
  if (!map || toolStore.viewLocked) return false
  startPan(e)
  penLastClick = null
  suppressClickUntil = performance.now() + 350
  return true
}

/** 笔尖轻点（点/线/面/量测加点）：把单击送到地图点击逻辑，不依赖兼容鼠标事件。 */
function firePenClick(e: PointerEvent) {
  if (!map || !container.value) return
  const pt = canvasPoint(e)
  const ll = map.unproject([pt.x, pt.y])
  const keep = suppressClickUntil
  suppressClickUntil = 0
  map.fire('click', {
    point: new maplibregl.Point(pt.x, pt.y),
    lngLat: ll,
    originalEvent: e,
  } as never)
  suppressClickUntil = Math.max(keep, performance.now() + 160)
}

/** 笔尖快速点两下：充当双击（线/面完成、量测完成），不依赖浏览器兼容鼠标事件。 */
function firePenDblClick(e: PointerEvent) {
  if (!map || !container.value) return
  const pt = canvasPoint(e)
  const ll = map.unproject([pt.x, pt.y])
  map.fire('dblclick', {
    point: new maplibregl.Point(pt.x, pt.y),
    lngLat: ll,
    originalEvent: e,
    preventDefault: () => {},
  } as never)
}

function handlePenUp(e: PointerEvent) {
  const now = performance.now()
  penCompatBlockUntil = now + 450
  if (penZoom && e.pointerId === penZoom.pointerId) {
    const plainDoubleTap = !penZoom.moved
    clearPenNav()
    suppressClickUntil = now + 200
    // 单纯双击（第二下没拖）= 放大一档，和鼠标双击缩放一致
    if (plainDoubleTap) zoomByKey(1)
    return
  }
  const d = penDown && penDown.pointerId === e.pointerId ? penDown : null
  penDown = null
  if (penPanPending && e.pointerId === penPanPending.pointerId) penPanPending = null
  const panned = !!pan && pan.pointerId === e.pointerId
  if (!d || panned) {
    lastPenTap = null
    return
  }
  const moved = Math.hypot(e.clientX - d.x, e.clientY - d.y)
  if (moved >= 6 || now - d.t >= 380) {
    lastPenTap = null
    return
  }
  if (toolStore.isFreehand) {
    // 手绘轻点不落线（过短会被 finishStroke 丢弃），记为双击缩放的第一击
    lastPenTap = { t: now, x: e.clientX, y: e.clientY }
  } else if (toolStore.isDrawing) {
    lastPenTap = null
    firePenClick(e)
    // 快速两下 ⇒ 补发 dblclick 完成当前线/面/量测
    if (penLastClick && now - penLastClick.t < 330
      && Math.hypot(e.clientX - penLastClick.x, e.clientY - penLastClick.y) < 8) {
      penLastClick = null
      firePenDblClick(e)
    } else {
      penLastClick = { t: now, x: e.clientX, y: e.clientY }
    }
  } else {
    lastPenTap = { t: now, x: e.clientX, y: e.clientY }
  }
}


// ---- 双指手势（仅触摸）：双指捏合缩放 + 双指平移，统一用锚点公式保证不漂移；不旋转、不倾斜 ----

function canvasPoint(e: { clientX: number; clientY: number }): XY {
  const rect = container.value!.getBoundingClientRect()
  return { x: e.clientX - rect.left, y: e.clientY - rect.top }
}

function startGesture() {
  if (!map || rawTouches.size !== 2) return
  const entries = [...rawTouches.entries()]
  const [ida, pa] = entries[0]
  const [idb, pb] = entries[1]
  const mid = { x: (pa.x + pb.x) / 2, y: (pa.y + pb.y) / 2 }
  const d0 = Math.max(1, Math.hypot(pa.x - pb.x, pa.y - pb.y))
  const ll = map.unproject([mid.x, mid.y])
  gesture = {
    ids: [ida, idb],
    d0,
    anchor: maplibregl.MercatorCoordinate.fromLngLat([ll.lng, ll.lat]),
    zoom0: map.getZoom(),
  }
  emit('interact')
}

function cancelGesture() {
  if (gestureRaf) {
    cancelAnimationFrame(gestureRaf)
    gestureRaf = 0
  }
  gesture = null
}

function scheduleGestureApply() {
  if (gestureRaf) return
  gestureRaf = window.requestAnimationFrame(() => {
    gestureRaf = 0
    applyGesture()
  })
}

function applyGesture() {
  if (!map || !gesture || !container.value) return
  if (toolStore.viewLocked) {
    cancelGesture()
    return
  }
  const pa = rawTouches.get(gesture.ids[0])
  const pb = rawTouches.get(gesture.ids[1])
  if (!pa || !pb) return
  const d = Math.hypot(pa.x - pb.x, pa.y - pb.y)
  const mid = { x: (pa.x + pb.x) / 2, y: (pa.y + pb.y) / 2 }
  const z = Math.min(map.getMaxZoom(), Math.max(map.getMinZoom(), gesture.zoom0 + Math.log2(Math.max(d, 2) / gesture.d0)))
  const w = container.value.clientWidth
  const h = container.value.clientHeight
  // 让手势开始时两指中点下的地理点，始终留在当前两指中点正下方（缩放与平移共用同一公式）
  const world = 512 * Math.pow(2, z)
  const wx = gesture.anchor.x - (mid.x - w / 2) / world
  const wy = gesture.anchor.y - (mid.y - h / 2) / world
  const center = new maplibregl.MercatorCoordinate(wx, wy).toLngLat()
  map.jumpTo({ center: [center.lng, center.lat], zoom: z, bearing: 0, pitch: 0 })
}

function onTouchDown(e: PointerEvent) {
  if (!container.value) return
  rawTouches.set(e.pointerId, canvasPoint(e))
  if (penActive || performance.now() < penGuardUntil) {
    awaitAllUp = true
    cancelGesture()
    return
  }
  if (rawTouches.size === 1) return
  if (rawTouches.size === 2) {
    if (awaitAllUp || toolStore.viewLocked) return
    startGesture()
  } else {
    cancelGesture()
    awaitAllUp = true
  }
}

function onTouchEnd(e: PointerEvent) {
  rawTouches.delete(e.pointerId)
  if (gesture && (e.pointerId === gesture.ids[0] || e.pointerId === gesture.ids[1])) cancelGesture()
  if (rawTouches.size === 0) awaitAllUp = false
}

// ---- DOM 事件（统一用 Pointer Events；触屏只走双指手势，绝不画线 / 落点） ----

function blockTouch(e: TouchEvent) {
  // 在容器捕获阶段截住触摸事件，不让 MapLibre 自带的单指平移 / 双指捏合 / 双击缩放介入
  e.stopPropagation()
  if (e.cancelable) e.preventDefault()
}

function onContextMenu(e: MouseEvent) {
  debugContextCount++
  if (toolStore.pointerDebug) renderDebugInfo()
  // 手绘模式下笔侧键 / 右键拖动用于平移，屏蔽弹出菜单
  if (toolStore.isFreehand) e.preventDefault()
}

function onPointerDown(e: PointerEvent) {
  activePointers.set(e.pointerId, e.pointerType || 'mouse')
  notePointer(e, 'down')
  if (e.pointerType === 'pen') {
    penActive = true
    penGuardUntil = performance.now() + 350
    penCompatBlockUntil = performance.now() + 500
    toolStore.markPenSeen()
    cancelGesture()
  }
  if (e.pointerType === 'touch') {
    onTouchDown(e)
    return
  }
  if (!map || !mapLoaded) return

  if (e.pointerType === 'pen') {
    // 笔输入完全由本应用接管：阻止兼容鼠标事件，避免 MapLibre 自带拖拽/点击重复处理
    if (e.button !== 0) {
      if (e.button === 1 && toolStore.isFreehand && !toolStore.viewLocked) {
        e.preventDefault()
        startPan(e)
      }
      return
    }
    if (tryStartPenZoom(e)) {
      e.preventDefault()
      return
    }
    penDown = { pointerId: e.pointerId, x: e.clientX, y: e.clientY, t: performance.now() }
    if (toolStore.isFreehand) {
      if (spaceDown) {
        if (!toolStore.viewLocked) {
          e.preventDefault()
          startPan(e)
        }
        return
      }
      e.preventDefault()
      startStroke(e)
      return
    }
    // 非手绘（浏览 / 点 / 线 / 面 / 量测）：笔拖 = 平移地图（类似浏览器里笔拖滚动页面）
    e.preventDefault()
    if (toolStore.viewLocked) return
    if (spaceDown) {
      startPan(e)
      return
    }
    penPanPending = { pointerId: e.pointerId, x: e.clientX, y: e.clientY }
    return
  }

  // 鼠标：仅在绘制 / 手绘模式接管
  if (!toolStore.isFreehand) return
  const panIntent = spaceDown || e.button === 1
  if (panIntent) {
    if (toolStore.viewLocked) return
    e.preventDefault()
    startPan(e)
    return
  }
  if (e.button !== 0) return
  e.preventDefault()
  startStroke(e)
}

function onWindowPointerMove(e: PointerEvent) {
  if (e.pointerType === 'pen') toolStore.markPenSeen()
  notePointer(e, 'move')
  if (e.pointerType === 'touch') {
    if (rawTouches.has(e.pointerId)) rawTouches.set(e.pointerId, canvasPoint(e))
    if (gesture && (e.pointerId === gesture.ids[0] || e.pointerId === gesture.ids[1])) scheduleGestureApply()
    return
  }
  if (e.pointerType === 'pen') {
    if (penZoom && e.pointerId === penZoom.pointerId) {
      movePenZoom(e)
      return
    }
    if (penPanPending && e.pointerId === penPanPending.pointerId && !pan && !stroke) {
      tryStartPenPan(e)
    }
  }
  if (pan && e.pointerId === pan.pointerId) {
    movePan(e)
    refreshRing(e, false)
    return
  }
  if (stroke && e.pointerId === stroke.pointerId && container.value && map) {
    const rect = container.value.getBoundingClientRect()
    const list = typeof e.getCoalescedEvents === 'function' ? e.getCoalescedEvents() : []
    const evs = list && list.length ? list : [e]
    let changed = false
    for (const ev of evs) {
      if (pushStrokePoint(ev.clientX - rect.left, ev.clientY - rect.top, ev.altKey)) changed = true
    }
    if (changed) schedulePenPreview()
  }
  refreshRing(e, e.target === map?.getCanvas())
}

function onWindowPointerUp(e: PointerEvent) {
  activePointers.delete(e.pointerId)
  notePointer(e, 'up')
  if (e.pointerType === 'pen') {
    penActive = false
    penGuardUntil = performance.now() + 350
  }
  if (e.pointerType === 'touch') {
    onTouchEnd(e)
    return
  }
  if (e.pointerType === 'pen') handlePenUp(e)
  if (stroke && e.pointerId === stroke.pointerId) finishStroke()
  if (pan && e.pointerId === pan.pointerId) stopPan()
}

function onWindowPointerCancel(e: PointerEvent) {
  activePointers.delete(e.pointerId)
  notePointer(e, 'cancel')
  if (e.pointerType === 'pen') {
    penActive = false
    penGuardUntil = performance.now() + 350
    penCompatBlockUntil = performance.now() + 450
  }
  if (e.pointerType === 'touch') {
    onTouchEnd(e)
    return
  }
  clearPenNav()
  if (stroke && e.pointerId === stroke.pointerId) cancelStroke()
  if (pan && e.pointerId === pan.pointerId) stopPan()
}

function onHostPointerLeave(e: PointerEvent) {
  if (e.pointerType === 'touch') return
  if (!stroke) {
    ringVisible.value = false
    ringMode.value = ''
  }
}

/** 笔操作后浏览器仍会补发兼容 click / dblclick；在捕获阶段拦掉，避免 MapLibre 自带双击缩放或点击重复处理。 */
function blockPenCompatClick(e: MouseEvent) {
  if (performance.now() < penCompatBlockUntil) {
    e.stopPropagation()
    e.preventDefault()
  }
}

function bindPointerEvents() {
  const el = container.value
  if (!el) return
  el.addEventListener('touchstart', blockTouch, { capture: true, passive: false })
  el.addEventListener('touchmove', blockTouch, { capture: true, passive: false })
  el.addEventListener('touchend', blockTouch, { capture: true, passive: false })
  el.addEventListener('touchcancel', blockTouch, { capture: true, passive: false })
  el.addEventListener('click', blockPenCompatClick, { capture: true })
  el.addEventListener('dblclick', blockPenCompatClick, { capture: true })
  el.addEventListener('pointerdown', onPointerDown, { passive: false })
  el.addEventListener('pointerleave', onHostPointerLeave)
  el.addEventListener('contextmenu', onContextMenu)
  el.addEventListener('wheel', noteWheel, { capture: true, passive: true })
  window.addEventListener('pointermove', onWindowPointerMove, { passive: false })
  window.addEventListener('pointerup', onWindowPointerUp)
  window.addEventListener('pointercancel', onWindowPointerCancel)
}

function unbindPointerEvents() {
  const el = container.value
  if (!el) return
  el.removeEventListener('touchstart', blockTouch, { capture: true })
  el.removeEventListener('touchmove', blockTouch, { capture: true })
  el.removeEventListener('touchend', blockTouch, { capture: true })
  el.removeEventListener('touchcancel', blockTouch, { capture: true })
  el.removeEventListener('click', blockPenCompatClick, { capture: true })
  el.removeEventListener('dblclick', blockPenCompatClick, { capture: true })
  el.removeEventListener('pointerdown', onPointerDown)
  el.removeEventListener('pointerleave', onHostPointerLeave)
  el.removeEventListener('contextmenu', onContextMenu)
  el.removeEventListener('wheel', noteWheel, { capture: true })
  window.removeEventListener('pointermove', onWindowPointerMove)
  window.removeEventListener('pointerup', onWindowPointerUp)
  window.removeEventListener('pointercancel', onWindowPointerCancel)
}

function onWindowBlur() {
  cancelVertexDrag()
  cancelStroke()
  stopPan()
  cancelGesture()
  clearPenNav()
  rawTouches.clear()
  activePointers.clear()
  awaitAllUp = false
  spaceDown = false
  penActive = false
  ringVisible.value = false
  ringMode.value = ''
}

/** 按当前模式 / 视野锁定状态同步地图交互开关与光标。 */
function applyInteractionState() {
  if (!map) return
  const locked = toolStore.viewLocked
  const freehand = toolStore.isFreehand
  if (locked || freehand) map.dragPan.disable()
  else map.dragPan.enable()
  if (locked) {
    map.scrollZoom.disable()
    map.boxZoom.disable()
    map.doubleClickZoom.disable()
    cancelGesture()
    stopPan()
  } else {
    map.scrollZoom.enable()
    // 手绘时禁用 Shift 框选缩放，避免与落笔操作抢鼠标
    if (freehand) map.boxZoom.disable()
    else map.boxZoom.enable()
    if (toolStore.isDrawMode) map.doubleClickZoom.disable()
    else map.doubleClickZoom.enable()
  }
  if (!freehand) {
    ringVisible.value = false
    ringMode.value = ''
  }
}

function rebuildMap() {
  if (!container.value) return
  cancelStroke()
  stopPan()
  cancelGesture()
  clearPenNav()
  invalidateRefIndex()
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
    // 本项目按正北、俯视平面图使用：彻底禁用旋转与倾斜，视口永远保持 bearing/pitch = 0
    bearing: 0,
    pitch: 0,
    maxPitch: 0,
    dragRotate: false,
    pitchWithRotate: false,
    touchZoomRotate: false,
    touchPitch: false,
    keyboard: false,
    // 右下角不再显示地图库自带的版权署名控件（用户要求删除该信息点，保持画布干净）
    attributionControl: false,
    doubleClickZoom: !toolStore.isDrawMode,
    // PNG 导出需要保留绘图缓冲区，否则 toDataURL 会得到空白
    canvasContextAttributes: { preserveDrawingBuffer: true },
  })
  // 导航控件放右上角（只留 + / −，罗盘已去掉）；图钉与参照磁吸在 MapControls 里接在下面
  map.addControl(new maplibregl.NavigationControl({ showCompass: false }), 'top-right')
  map.addControl(new maplibregl.ScaleControl({ maxWidth: 120, unit: 'metric' }), 'bottom-left')
  applyInteractionState()

  map.on('load', () => {
    mapLoaded = true
    invalidateRefIndex()
    syncLayers()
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
    emit('interact')
  })
  // 滚轮缩放（含触控板/双指）也通知外层把底图缩略卡收成小控件；锁定时不再响应
  map.on('wheel', () => {
    if (!toolStore.viewLocked) emit('interact')
  })
  map.on('dragend', () => {
    mapDragging.value = false
    invalidateRefIndex()
  })
  map.on('moveend', () => {
    if (!map) return
    const c = map.getCenter()
    projectStore.setViewport({
      center: [c.lng, c.lat], zoom: map.getZoom(), bearing: 0, pitch: 0,
    })
    invalidateRefIndex()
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
    if (d.length < min) return
    toolStore.finishMeasure()
    syncDraft()
    return
  }
  if (d.length < min) return
  layerStore.appendFeature({
    type: 'Feature',
    geometry: isArea
      ? { type: 'Polygon', coordinates: [[...d, d[0]]] }
      : { type: 'LineString', coordinates: d },
    properties: { name: `${isArea ? '面' : '线'} ${layerStore.totalFeatures + 1}` },
  })
  toolStore.clearDraft()
  syncDraft()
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
    bearing: 0,
    pitch: 0,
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
  bindPointerEvents()
  await Promise.all([sourceStore.load(), projectStore.init()])
  await taskStore.init()
  rebuildMap()
  window.addEventListener('keydown', onKey)
  window.addEventListener('keyup', onKeyUp)
  window.addEventListener('mouseup', onWindowMouseUp)
  window.addEventListener('blur', onWindowBlur)
})

onBeforeUnmount(() => {
  unbindPointerEvents()
  window.removeEventListener('keydown', onKey)
  window.removeEventListener('keyup', onKeyUp)
  window.removeEventListener('mouseup', onWindowMouseUp)
  window.removeEventListener('blur', onWindowBlur)
  if (rebuildTimer) clearTimeout(rebuildTimer)
  if (syncTimer) clearTimeout(syncTimer)
  if (measureRaf) cancelAnimationFrame(measureRaf)
  cancelStroke()
  cancelGesture()
  stopPan()
  clearMeasureMarkers()
  if (map) map.remove()
})

function isEditableTarget(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null
  if (!el || !el.tagName) return false
  return el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable
}

/** 键盘缩放（+/−，可映射到 Wacom ExpressKeys）；图钉锁定时不响应。 */
function zoomByKey(delta: number) {
  if (!map || toolStore.viewLocked) return
  const z = Math.min(map.getMaxZoom(), Math.max(map.getMinZoom(), map.getZoom() + delta))
  map.easeTo({ zoom: z, bearing: 0, pitch: 0, duration: 180 })
  emit('interact')
}

/** 方向键平移地图（可映射到 Wacom ExpressKeys）；图钉锁定时不响应。 */
function panByKey(dx: number, dy: number) {
  if (!map || toolStore.viewLocked) return
  // 与 movePan 同一方向约定：panBy 负值表示视野向北/向西移动
  map.panBy([dx, dy], { duration: 160 })
  emit('interact')
}

function onKey(e: KeyboardEvent) {
  // 焦点在输入框（任务重命名等）时不抢键
  if (isEditableTarget(e.target)) return
  if (e.code === 'Space' && toolStore.isFreehand) {
    // 手绘模式：按住空格 + 拖动 = 临时平移地图（笔侧键/中键同样可平移）
    if (!e.repeat) {
      spaceDown = true
      e.preventDefault()
    }
    return
  }
  // 焦点在侧栏 / 弹窗 / 诊断面板时不抢方向键与快捷键
  const focusEl = e.target as HTMLElement | null
  const inPanel = !!focusEl?.closest?.('aside,[role="dialog"],.pointer-debug')
  if (!inPanel && !e.ctrlKey && !e.metaKey && !e.altKey) {
    if (e.key === '+' || e.key === '=' || e.code === 'NumpadAdd') {
      e.preventDefault()
      zoomByKey(1)
      return
    }
    if (e.key === '-' || e.key === '_' || e.code === 'NumpadSubtract') {
      e.preventDefault()
      zoomByKey(-1)
      return
    }
    if (e.key === 'h' || e.key === 'H') {
      e.preventDefault()
      toolStore.setMode(toolStore.isFreehand ? 'pan' : 'freehand')
      return
    }
    if (e.key === 'ArrowUp') {
      e.preventDefault()
      panByKey(0, -90)
      return
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault()
      panByKey(0, 90)
      return
    }
    if (e.key === 'ArrowLeft') {
      e.preventDefault()
      panByKey(-90, 0)
      return
    }
    if (e.key === 'ArrowRight') {
      e.preventDefault()
      panByKey(90, 0)
      return
    }
  }
  if (e.key === 'Escape') {
    cancelVertexDrag()
    cancelStroke()
    stopPan()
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
  } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') {
    if (toolStore.draft.length) {
      if (toolStore.isMeasure && toolStore.measureFinished) return
      e.preventDefault()
      undoPoint()
    } else if (freehandUndo.length && !toolStore.isDrawing && !stroke) {
      e.preventDefault()
      undoFreehand()
    }
  }
}

function onKeyUp(e: KeyboardEvent) {
  if (e.code === 'Space') spaceDown = false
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
  cancelStroke()
  stopPan()
  cancelGesture()
  clearPenNav()
  if (map) map.getCanvas().style.cursor = ''
  applyInteractionState()
  syncDraft()
})
watch(() => toolStore.viewLocked, () => applyInteractionState())
watch(() => toolStore.pointerDebug, (on) => {
  if (!on) return
  debugHistory.length = 0
  lastDebugButtons = -1
  lastDebugType = ''
  lastDebugAt = 0
  debugLast = null
  debugWheel.count = 0
  debugWheel.at = 0
  debugContextCount = 0
  toolStore.setPointerInfo('')
  for (const k of Object.keys(debugSeen) as (keyof typeof debugSeen)[]) debugSeen[k] = false
})
watch(() => layerStore.activeId, () => invalidateRefIndex())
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
// 离开逐点绘制/量测时收掉可能残留的顶点拖拽（双击缩放等交互开关由 applyInteractionState 统一处理）
watch(() => toolStore.isDrawing, (drawing) => {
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
    <div ref="container"
      :class="['h-full w-full', toolStore.isMeasure && 'measure-cursor', toolStore.isFreehand && 'freehand-cursor']" />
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

    <!-- 手绘模式提示：操作说明 + 未检测到数位板时的提醒（鼠标也能画，不阻断操作） -->
    <div v-if="toolStore.isFreehand"
      class="pointer-events-none absolute left-1/2 top-3 z-10 flex w-max max-w-[calc(100%-24px)] -translate-x-1/2 flex-col items-center gap-1.5">
      <div class="rounded-md border bg-card px-3 py-1.5 text-center text-xs shadow-sm">
        笔或鼠标按住拖动画线，首尾相交自动闭合成面 · 双击并按住上下拖缩放 · 空格拖动平移 · Ctrl+Z 撤销上一笔 · Esc 退出<span
          v-if="toolStore.refSnap"> · 参照磁吸已开（Alt 临时不吸）</span>
      </div>
      <div v-if="!toolStore.penSeen" class="pen-hint">
        <Tablet class="size-3.5 shrink-0" />
        <span>未检测到数位板：现在可用鼠标手绘；若数位板已连接仍见此提示，请检查 Wacom 驱动是否启用 Windows Ink（可在「文件 → 笔/手指检测」查看）</span>
      </div>
    </div>

    <!-- 手绘笔尖圆环：笔悬停时跟随笔尖；吸附参照线变蓝，靠近起点可闭合成面时变大变绿 -->
    <div v-show="ringVisible" ref="penRingEl"
      :class="['pen-ring', ringMode === 'snap' && 'pen-ring-snap', ringMode === 'close' && 'pen-ring-close']" />

    <!-- 临时诊断：笔 / 手指 / 鼠标原始指针读数（文件菜单开启，确认数位板驱动是否按原生方式上报） -->
    <div v-if="toolStore.pointerDebug" class="pointer-debug">
      <div class="flex items-center justify-between gap-2">
        <span class="text-xs font-medium">笔 / 手指检测（临时）</span>
        <button type="button" class="pointer-debug-close" title="关闭" @click="toolStore.togglePointerDebug()">
          <X class="size-3.5" />
        </button>
      </div>
      <pre class="pointer-debug-body">{{ toolStore.pointerInfo || '把笔悬停或触碰画布、单指碰一下、双指捏合/平移一下…这里会实时显示收到的指针类型与同时触点数。' }}</pre>
      <div class="pointer-debug-tip">测侧键：笔悬停在画布上，①按一下上/下侧键看「button / buttons」；②按住下侧键在画布上拖动（Wacom 默认 Pan/Scroll）看「滚轮」行的 Δx / Δy 与「250ms 内有笔事件」；③普通鼠标滚轮作对照（应显示 Δy≈±100、有笔事件=否）。用完可在「文件」菜单关闭。</div>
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
