<script setup lang="ts">
import { computed, nextTick, onMounted, reactive, ref, watch, type Component } from 'vue'
import { ChevronDown, ChevronRight, Circle, Minus, Pentagon } from 'lucide-vue-next'
import { Slider } from '@/components/ui/slider'
import { ScrollArea } from '@/components/ui/scroll-area'
import { useLayerStore } from '@/stores/layerStore'
import { useProjectStore } from '@/stores/projectStore'
import { useToolStore } from '@/stores/toolStore'
import { COLOR_PALETTE } from '@/types'
import type { DashStyle, GeometryKind, LayerStyle } from '@/types'
import {
  AREA_STROKE_PRESETS, CASING_DARK, CASING_WHITE, DASH_OPTIONS, FILL_PRESETS, LINE_WIDTH_PRESETS,
  OPACITY_PRESETS, POINT_SIZE_PRESETS, casingChoice, defaultStyleForKind, isAreaKind, isLineKind,
  presetIndex, resolveAreaStyle, resolveLineStyle, resolvePointStyle,
  type CasingChoice, type StylePreset,
} from '@/lib/style'
import { cn } from '@/lib/utils'

type GroupKey = 'point' | 'line' | 'area'

interface StyleGroup {
  key: GroupKey
  label: string
  icon: Component
  kinds: GeometryKind[]
}

const layers = useLayerStore()
const project = useProjectStore()
const tool = useToolStore()

const layer = computed(() => layers.active)

function kindGroup(kind: GeometryKind): GroupKey {
  if (isAreaKind(kind)) return 'area'
  if (isLineKind(kind)) return 'line'
  return 'point'
}

/** 按当前图层实际存在的几何类型分组：点 / 线 / 面各一套控件，互不牵连。 */
const groups = computed<StyleGroup[]>(() => {
  const l = layer.value
  if (!l) return []
  const defs: { key: GroupKey; label: string; icon: Component }[] = [
    { key: 'point', label: '点样式', icon: Circle },
    { key: 'line', label: '线样式', icon: Minus },
    { key: 'area', label: '面样式', icon: Pentagon },
  ]
  const out: StyleGroup[] = []
  for (const d of defs) {
    const kinds = l.kinds.filter((k) => kindGroup(k) === d.key)
    if (kinds.length) out.push({ ...d, kinds })
  }
  return out
})

function styleOf(g: StyleGroup): LayerStyle {
  const l = layer.value
  if (!l) return defaultStyleForKind(g.kinds[0], COLOR_PALETTE[0])
  for (const k of g.kinds) {
    if (l.styles[k]) return l.styles[k]
  }
  return defaultStyleForKind(g.kinds[0], COLOR_PALETTE[0])
}

/** 样式按分组内所有几何类型一起写入（LineString / MultiLineString 共用一套控件）。 */
function patch(g: StyleGroup, partial: Partial<LayerStyle>) {
  const l = layer.value
  if (!l) return
  for (const k of g.kinds) layers.updateStyle(l.id, k, partial)
  project.markDirty()
}

function pt(g: StyleGroup) {
  return resolvePointStyle(styleOf(g))
}
function ln(g: StyleGroup) {
  return resolveLineStyle(styleOf(g))
}
function ar(g: StyleGroup) {
  return resolveAreaStyle(styleOf(g))
}

function first(v: number[] | undefined, fallback: number): number {
  return Array.isArray(v) && v.length ? v[0] : fallback
}

// ---- 档位命中容差（旧工程的非标准值落在档位附近即视为该档；差太远不高亮，也不改数据） ----
const TOL_WIDTH = 0.6
const TOL_OPACITY = 0.08
const TOL_FILL = 0.09

const CASING_OPTIONS: { value: CasingChoice; label: string }[] = [
  { value: 'none', label: '无' },
  { value: 'light', label: '白边' },
  { value: 'dark', label: '深边' },
]

// ---- 点 ----
function pointColor(g: StyleGroup, color: string) {
  patch(g, { color })
}
function pointSizeSet(g: StyleGroup, p: StylePreset) {
  patch(g, { width: p.value })
}
function pointOpacitySet(g: StyleGroup, p: StylePreset) {
  patch(g, { opacity: p.value })
}
function pointOpacity(g: StyleGroup, v: number[] | undefined) {
  patch(g, { opacity: first(v, pt(g).opacity) })
}
function pointWidth(g: StyleGroup, v: number[] | undefined) {
  patch(g, { width: first(v, styleOf(g).width) })
}

// ---- 线 ----
function lineColor(g: StyleGroup, color: string) {
  patch(g, { color })
}
function lineWidthSet(g: StyleGroup, p: StylePreset) {
  patch(g, { width: p.value })
}
function lineOpacitySet(g: StyleGroup, p: StylePreset) {
  patch(g, { opacity: p.value })
}
function lineOpacity(g: StyleGroup, v: number[] | undefined) {
  patch(g, { opacity: first(v, ln(g).opacity) })
}
function lineWidth(g: StyleGroup, v: number[] | undefined) {
  patch(g, { width: first(v, ln(g).width) })
}
function lineDash(g: StyleGroup, dash: DashStyle) {
  patch(g, { dash })
}
function lineCasingOf(g: StyleGroup): CasingChoice {
  return casingChoice(ln(g).casing, ln(g).casingColor)
}
function lineCasing(g: StyleGroup, choice: CasingChoice) {
  if (choice === 'none') {
    patch(g, { casing: false })
    return
  }
  patch(g, { casing: true, casingColor: choice === 'dark' ? CASING_DARK : CASING_WHITE })
}

// ---- 面：填充与边线分开，改动时把旧样式的旧字段一起补全，避免半途回退到旧值 ----
function areaBase(g: StyleGroup): Partial<LayerStyle> {
  const cur = ar(g)
  return {
    fillColor: cur.fillColor,
    fillOpacity: cur.fillOpacity,
    strokeColor: cur.strokeColor,
    strokeOpacity: cur.strokeOpacity,
    strokeWidth: cur.strokeWidth,
    strokeDash: cur.strokeDash,
    strokeCasing: cur.strokeCasing,
    casingColor: cur.casingColor,
  }
}
function areaFillColor(g: StyleGroup, color: string) {
  patch(g, { ...areaBase(g), fillColor: color })
}
function areaFillOpacitySet(g: StyleGroup, p: StylePreset) {
  patch(g, { ...areaBase(g), fillOpacity: p.value })
}
function areaStrokeColor(g: StyleGroup, color: string) {
  patch(g, { ...areaBase(g), strokeColor: color })
}
function areaStrokeWidthSet(g: StyleGroup, p: StylePreset) {
  patch(g, { ...areaBase(g), strokeWidth: p.value })
}
function areaStrokeDash(g: StyleGroup, dash: DashStyle) {
  patch(g, { ...areaBase(g), strokeDash: dash })
}
function areaStrokeCasingOf(g: StyleGroup): CasingChoice {
  return casingChoice(ar(g).strokeCasing, ar(g).casingColor)
}
function areaStrokeCasing(g: StyleGroup, choice: CasingChoice) {
  if (choice === 'none') {
    patch(g, { ...areaBase(g), strokeCasing: false })
    return
  }
  patch(g, { ...areaBase(g), strokeCasing: true, casingColor: choice === 'dark' ? CASING_DARK : CASING_WHITE })
}
function areaFillOpacity(g: StyleGroup, v: number[] | undefined) {
  patch(g, { ...areaBase(g), fillOpacity: first(v, ar(g).fillOpacity) })
}
function areaStrokeWidth(g: StyleGroup, v: number[] | undefined) {
  patch(g, { ...areaBase(g), strokeWidth: first(v, ar(g).strokeWidth) })
}

// ---- 每组底部「更多」：折叠保留原来的精确滑块（px / 百分比） ----
const moreOpen = reactive<Record<GroupKey, boolean>>({ point: false, line: false, area: false })
function toggleMore(k: GroupKey) {
  moreOpen[k] = !moreOpen[k]
}

// ---- 实时预览（标题右侧小样：颜色 / 粗细 / 虚实 / 描边） ----
function clamp(v: number, lo: number, hi: number): number {
  return Math.max(lo, Math.min(hi, v))
}
function previewPointR(radius: number): number {
  return clamp(radius * 0.9, 3.2, 8)
}
function previewWidth(w: number): number {
  return clamp(w * 0.8 + 0.8, 1.2, 6)
}
function previewAreaWidth(w: number): number {
  return clamp(w * 0.7 + 0.5, 0, 4.5)
}
/** 组头小样只有 60×22：填充浓度直接按原值画时「淡 12%」几乎看不出有填充，小样里适度抬高并封顶 */
function previewFill(f: number): number {
  return clamp(f * 1.4 + 0.18, 0.32, 0.8)
}
function previewDash(dash: DashStyle, w: number): string | undefined {
  if (dash === 'solid') return undefined
  if (dash === 'dotted') return `0.1 ${Math.max(2, w * 1.8)}`
  return `${Math.max(2.4, w * 2.2)} ${Math.max(1.8, w * 1.6)}`
}
function iconDash(dash: DashStyle): string | undefined {
  if (dash === 'solid') return undefined
  return dash === 'dashed' ? '5 3' : '0.1 3.4'
}

// ---- 自动定位到当前工具 / 刚画完的要素对应分组 ----
const groupEls: Partial<Record<GroupKey, HTMLElement>> = {}
function setGroupEl(key: GroupKey, el: unknown) {
  if (el) groupEls[key] = el as HTMLElement
}
/** 互斥折叠：组头常驻（带实时预览），一次只展开一组，点另一组自动切换。 */
const expandedGroup = ref<GroupKey | null>(null)
function toolGroup(): GroupKey | null {
  if (tool.mode === 'point') return 'point'
  if (tool.mode === 'line') return 'line'
  if (tool.mode === 'polygon') return 'area'
  return null
}
function defaultGroup(): GroupKey | null {
  const gs = groups.value
  if (!gs.length) return null
  const prefer = layers.lastAppendedKind ? kindGroup(layers.lastAppendedKind) : toolGroup()
  if (prefer && gs.some((g) => g.key === prefer)) return prefer
  return gs[0].key
}
function toggleGroup(k: GroupKey) {
  expandedGroup.value = expandedGroup.value === k ? null : k
}
function focusGroup(key: GroupKey | null) {
  if (!key) return
  if (groups.value.some((g) => g.key === key)) expandedGroup.value = key
  nextTick(() => {
    const el = groupEls[key]
    if (el) el.scrollIntoView({ block: 'nearest', behavior: 'smooth' })
  })
}

// 活动图层或几何类型变化（切图层、新增/清空要素）时，展开组失效就回退到默认组
watch(groups, (gs) => {
  if (!gs.length) {
    expandedGroup.value = null
    return
  }
  if (!expandedGroup.value || !gs.some((g) => g.key === expandedGroup.value)) {
    expandedGroup.value = defaultGroup()
  }
})
watch(() => layer.value?.id, () => {
  expandedGroup.value = defaultGroup()
})
// 样式面板展开着直接画：画完自动切到刚落下要素对应的分组（面 → 面样式、线 → 线样式）
watch(() => layers.lastAppendedKind, (k) => {
  if (k) focusGroup(kindGroup(k))
})

onMounted(() => {
  const prefer = layers.lastAppendedKind ? kindGroup(layers.lastAppendedKind) : toolGroup()
  if (prefer && groups.value.some((g) => g.key === prefer)) focusGroup(prefer)
  else expandedGroup.value = defaultGroup()
})

defineExpose({ focusGroup })
</script>

<template>
  <div class="flex h-full flex-col bg-card">
    <div v-if="!layer" class="flex flex-1 items-center justify-center text-muted-foreground">
      先选择一个图层
    </div>

    <template v-else>
      <div class="panel-section shrink-0">
        <span class="panel-label">当前图层</span>
        <span class="truncate font-medium">{{ layer.name }}</span>
      </div>

      <ScrollArea v-if="groups.length" class="min-h-0 flex-1">
        <div class="flex flex-col">
          <div v-for="g in groups" :key="g.key" :ref="(el) => setGroupEl(g.key, el)"
            class="panel-section gap-2.5">
            <button type="button" class="style-group-head" :aria-expanded="expandedGroup === g.key"
              :title="expandedGroup === g.key ? '收起' : '展开'" @click="toggleGroup(g.key)">
              <component :is="g.icon" class="size-3.5 shrink-0 text-muted-foreground" />
              <span class="font-medium text-foreground">{{ g.label }}</span>
              <!-- 当前样式实时小样（颜色 / 粗细 / 虚实 / 描边） -->
              <div class="style-preview ml-auto">
                <svg v-if="g.key === 'point'" width="56" height="20" viewBox="0 0 56 20" aria-hidden="true">
                  <circle cx="28" cy="10" :r="previewPointR(pt(g).radius)" :fill="pt(g).color"
                    :fill-opacity="pt(g).opacity" />
                </svg>
                <svg v-else-if="g.key === 'line'" width="60" height="20" viewBox="0 0 60 20" aria-hidden="true">
                  <line v-if="ln(g).casing" x1="6" y1="10" x2="54" y2="10" :stroke="ln(g).casingColor"
                    :stroke-width="previewWidth(ln(g).width) + 2.6" stroke-linecap="round" />
                  <line x1="6" y1="10" x2="54" y2="10" :stroke="ln(g).color" :stroke-opacity="ln(g).opacity"
                    :stroke-width="previewWidth(ln(g).width)"
                    :stroke-dasharray="previewDash(ln(g).dash, previewWidth(ln(g).width))" stroke-linecap="round" />
                </svg>
                <svg v-else width="60" height="22" viewBox="0 0 60 22" aria-hidden="true">
                  <rect v-if="ar(g).strokeCasing && ar(g).strokeWidth > 0" x="12" y="5" width="36" height="12" rx="2.5"
                    fill="none" :stroke="ar(g).casingColor" :stroke-width="previewAreaWidth(ar(g).strokeWidth) + 2.4" />
                  <rect x="12" y="5" width="36" height="12" rx="2.5" :fill="ar(g).fillColor"
                    :fill-opacity="previewFill(ar(g).fillOpacity)"
                    :stroke="ar(g).strokeWidth > 0 ? ar(g).strokeColor : 'none'"
                    :stroke-opacity="ar(g).strokeOpacity" :stroke-width="previewAreaWidth(ar(g).strokeWidth)"
                    :stroke-dasharray="ar(g).strokeWidth > 0 ? previewDash(ar(g).strokeDash, previewAreaWidth(ar(g).strokeWidth)) : undefined" />
                </svg>
              </div>
              <ChevronDown :class="['size-4 shrink-0 text-muted-foreground transition-transform',
                expandedGroup === g.key && 'rotate-180']" />
            </button>

            <template v-if="expandedGroup === g.key">
            <!-- ===== 点 ===== -->
            <template v-if="g.key === 'point'">
              <div>
                <span class="panel-label">颜色</span>
                <div class="mt-1.5 flex flex-wrap gap-1.5">
                  <button v-for="c in COLOR_PALETTE" :key="c" type="button"
                    :class="cn('style-swatch', pt(g).color === c && 'style-swatch-active')"
                    :style="{ backgroundColor: c }" :title="c" @click="pointColor(g, c)" />
                </div>
              </div>
              <div class="style-row">
                <span class="style-row-label">大小</span>
                <div class="style-opts">
                  <button v-for="(p, i) in POINT_SIZE_PRESETS" :key="p.label" type="button"
                    :class="['style-opt', presetIndex(POINT_SIZE_PRESETS, styleOf(g).width, TOL_WIDTH) === i && 'style-opt-active']"
                    :title="`${(p.value + 2) * 2} px`" @click="pointSizeSet(g, p)">{{ p.label }}</button>
                </div>
              </div>
              <div class="style-row">
                <span class="style-row-label">透明度</span>
                <div class="style-opts">
                  <button v-for="(p, i) in OPACITY_PRESETS" :key="p.label" type="button"
                    :class="['style-opt', presetIndex(OPACITY_PRESETS, pt(g).opacity, TOL_OPACITY) === i && 'style-opt-active']"
                    :title="`${Math.round(p.value * 100)}%`" @click="pointOpacitySet(g, p)">{{ p.label }}</button>
                </div>
              </div>
            </template>

            <!-- ===== 线 ===== -->
            <template v-else-if="g.key === 'line'">
              <div>
                <span class="panel-label">颜色</span>
                <div class="mt-1.5 flex flex-wrap gap-1.5">
                  <button v-for="c in COLOR_PALETTE" :key="c" type="button"
                    :class="cn('style-swatch', ln(g).color === c && 'style-swatch-active')"
                    :style="{ backgroundColor: c }" :title="c" @click="lineColor(g, c)" />
                </div>
              </div>
              <div class="style-row">
                <span class="style-row-label">粗细</span>
                <div class="style-opts">
                  <button v-for="(p, i) in LINE_WIDTH_PRESETS" :key="p.label" type="button"
                    :class="['style-opt', presetIndex(LINE_WIDTH_PRESETS, ln(g).width, TOL_WIDTH) === i && 'style-opt-active']"
                    :title="`${p.value} px`" @click="lineWidthSet(g, p)">{{ p.label }}</button>
                </div>
              </div>
              <div class="style-row">
                <span class="style-row-label">线型</span>
                <div class="style-opts">
                  <button v-for="d in DASH_OPTIONS" :key="d.value" type="button"
                    :class="['style-icon-opt', ln(g).dash === d.value && 'style-icon-opt-active']"
                    :title="d.label" @click="lineDash(g, d.value)">
                    <svg width="22" height="12" viewBox="0 0 22 12" aria-hidden="true">
                      <line x1="2" y1="6" x2="20" y2="6" stroke="currentColor" stroke-width="2"
                        :stroke-dasharray="iconDash(d.value)" stroke-linecap="round" />
                    </svg>
                  </button>
                </div>
              </div>
              <div class="style-row">
                <span class="style-row-label">透明度</span>
                <div class="style-opts">
                  <button v-for="(p, i) in OPACITY_PRESETS" :key="p.label" type="button"
                    :class="['style-opt', presetIndex(OPACITY_PRESETS, ln(g).opacity, TOL_OPACITY) === i && 'style-opt-active']"
                    :title="`${Math.round(p.value * 100)}%`" @click="lineOpacitySet(g, p)">{{ p.label }}</button>
                </div>
              </div>
              <div class="style-row">
                <span class="style-row-label">描边</span>
                <div class="style-opts">
                  <button v-for="o in CASING_OPTIONS" :key="o.value" type="button"
                    :class="['style-opt', lineCasingOf(g) === o.value && 'style-opt-active']"
                    @click="lineCasing(g, o.value)">{{ o.label }}</button>
                </div>
              </div>
            </template>

            <!-- ===== 面 ===== -->
            <template v-else>
              <div>
                <span class="panel-label">填充色</span>
                <div class="mt-1.5 flex flex-wrap gap-1.5">
                  <button v-for="c in COLOR_PALETTE" :key="`f-${c}`" type="button"
                    :class="cn('style-swatch', ar(g).fillColor === c && 'style-swatch-active')"
                    :style="{ backgroundColor: c }" :title="c" @click="areaFillColor(g, c)" />
                </div>
              </div>
              <div class="style-row">
                <span class="style-row-label">浓度</span>
                <div class="style-opts">
                  <button v-for="(p, i) in FILL_PRESETS" :key="p.label" type="button"
                    :class="['style-opt', presetIndex(FILL_PRESETS, ar(g).fillOpacity, TOL_FILL) === i && 'style-opt-active']"
                    :title="`${Math.round(p.value * 100)}%`" @click="areaFillOpacitySet(g, p)">{{ p.label }}</button>
                </div>
              </div>

              <div class="style-divider" />

              <div>
                <span class="panel-label">边线色</span>
                <div class="mt-1.5 flex flex-wrap gap-1.5">
                  <button v-for="c in COLOR_PALETTE" :key="`s-${c}`" type="button"
                    :class="cn('style-swatch', ar(g).strokeColor === c && 'style-swatch-active')"
                    :style="{ backgroundColor: c }" :title="c" @click="areaStrokeColor(g, c)" />
                </div>
              </div>
              <div class="style-row">
                <span class="style-row-label">边线</span>
                <div class="style-opts">
                  <button v-for="(p, i) in AREA_STROKE_PRESETS" :key="p.label" type="button"
                    :class="['style-opt', presetIndex(AREA_STROKE_PRESETS, ar(g).strokeWidth, TOL_WIDTH) === i && 'style-opt-active']"
                    :title="p.value > 0 ? `${p.value} px` : '无'" @click="areaStrokeWidthSet(g, p)">{{ p.label }}</button>
                </div>
              </div>
              <template v-if="ar(g).strokeWidth > 0">
                <div class="style-row">
                  <span class="style-row-label">线型</span>
                  <div class="style-opts">
                    <button v-for="d in DASH_OPTIONS" :key="d.value" type="button"
                      :class="['style-icon-opt', ar(g).strokeDash === d.value && 'style-icon-opt-active']"
                      :title="d.label" @click="areaStrokeDash(g, d.value)">
                      <svg width="22" height="12" viewBox="0 0 22 12" aria-hidden="true">
                        <line x1="2" y1="6" x2="20" y2="6" stroke="currentColor" stroke-width="2"
                          :stroke-dasharray="iconDash(d.value)" stroke-linecap="round" />
                      </svg>
                    </button>
                  </div>
                </div>
                <div class="style-row">
                  <span class="style-row-label">描边</span>
                  <div class="style-opts">
                    <button v-for="o in CASING_OPTIONS" :key="o.value" type="button"
                      :class="['style-opt', areaStrokeCasingOf(g) === o.value && 'style-opt-active']"
                      @click="areaStrokeCasing(g, o.value)">{{ o.label }}</button>
                  </div>
                </div>
              </template>
            </template>

            <!-- 精确调整：低频需求折叠在「更多」里，保留原滑块与真实数值 -->
            <button type="button" class="style-more" :title="moreOpen[g.key] ? '收起' : '精确调整'"
              @click="toggleMore(g.key)">
              <ChevronRight :class="['size-3 transition-transform', moreOpen[g.key] && 'rotate-90']" />更多
            </button>
            <div v-if="moreOpen[g.key]" class="flex flex-col gap-2 pt-0.5">
              <template v-if="g.key === 'point'">
                <div>
                  <div class="flex items-center justify-between">
                    <span class="panel-label">透明度</span>
                    <span class="style-value">{{ Math.round(pt(g).opacity * 100) }}%</span>
                  </div>
                  <Slider :model-value="[pt(g).opacity]" :min="0" :max="1" :step="0.05"
                    @update:model-value="(v: number[] | undefined) => pointOpacity(g, v)" />
                </div>
                <div>
                  <div class="flex items-center justify-between">
                    <span class="panel-label">点径</span>
                    <span class="style-value">{{ pt(g).radius * 2 }} px</span>
                  </div>
                  <Slider :model-value="[styleOf(g).width]" :min="1" :max="10" :step="0.5"
                    @update:model-value="(v: number[] | undefined) => pointWidth(g, v)" />
                </div>
              </template>
              <template v-else-if="g.key === 'line'">
                <div>
                  <div class="flex items-center justify-between">
                    <span class="panel-label">透明度</span>
                    <span class="style-value">{{ Math.round(ln(g).opacity * 100) }}%</span>
                  </div>
                  <Slider :model-value="[ln(g).opacity]" :min="0" :max="1" :step="0.05"
                    @update:model-value="(v: number[] | undefined) => lineOpacity(g, v)" />
                </div>
                <div>
                  <div class="flex items-center justify-between">
                    <span class="panel-label">线宽</span>
                    <span class="style-value">{{ ln(g).width }} px</span>
                  </div>
                  <Slider :model-value="[ln(g).width]" :min="1" :max="12" :step="0.5"
                    @update:model-value="(v: number[] | undefined) => lineWidth(g, v)" />
                </div>
              </template>
              <template v-else>
                <div>
                  <div class="flex items-center justify-between">
                    <span class="panel-label">填充浓度</span>
                    <span class="style-value">{{ Math.round(ar(g).fillOpacity * 100) }}%</span>
                  </div>
                  <Slider :model-value="[ar(g).fillOpacity]" :min="0" :max="1" :step="0.05"
                    @update:model-value="(v: number[] | undefined) => areaFillOpacity(g, v)" />
                </div>
                <div>
                  <div class="flex items-center justify-between">
                    <span class="panel-label">边线宽</span>
                    <span class="style-value">{{ ar(g).strokeWidth }} px</span>
                  </div>
                  <Slider :model-value="[ar(g).strokeWidth]" :min="0" :max="12" :step="0.5"
                    @update:model-value="(v: number[] | undefined) => areaStrokeWidth(g, v)" />
                </div>
              </template>
            </div>
            </template>
          </div>
        </div>
      </ScrollArea>

      <div v-else class="flex flex-1 items-center justify-center px-4 text-center text-muted-foreground">
        图层内还没有要素
      </div>
    </template>
  </div>
</template>
