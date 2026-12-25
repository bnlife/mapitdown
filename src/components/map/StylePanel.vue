<script setup lang="ts">
import { computed, nextTick, onMounted, type Component } from 'vue'
import { Circle, Minus, Pentagon } from 'lucide-vue-next'
import { Slider } from '@/components/ui/slider'
import { Switch } from '@/components/ui/switch'
import { ScrollArea } from '@/components/ui/scroll-area'
import { useLayerStore } from '@/stores/layerStore'
import { useProjectStore } from '@/stores/projectStore'
import { useToolStore } from '@/stores/toolStore'
import { COLOR_PALETTE } from '@/types'
import type { DashStyle, GeometryKind, LayerStyle } from '@/types'
import {
  CASING_COLORS, DASH_OPTIONS, DEFAULT_CASING_COLOR, defaultStyleForKind,
  isAreaKind, isLineKind, resolveAreaStyle, resolveLineStyle, resolvePointStyle,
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
  return l.styles[g.kinds[0]] ?? defaultStyleForKind(g.kinds[0], COLOR_PALETTE[0])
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

// ---- 点 ----
function pointColor(g: StyleGroup, color: string) {
  patch(g, { color })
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
function lineOpacity(g: StyleGroup, v: number[] | undefined) {
  patch(g, { opacity: first(v, ln(g).opacity) })
}
function lineWidth(g: StyleGroup, v: number[] | undefined) {
  patch(g, { width: first(v, ln(g).width) })
}
function lineDash(g: StyleGroup, dash: DashStyle) {
  patch(g, { dash })
}
function lineCasing(g: StyleGroup, on: boolean) {
  const cur = ln(g)
  patch(g, { casing: on, casingColor: cur.casingColor || DEFAULT_CASING_COLOR })
}
function lineCasingColor(g: StyleGroup, casingColor: string) {
  patch(g, { casingColor })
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
function areaFillOpacity(g: StyleGroup, v: number[] | undefined) {
  patch(g, { ...areaBase(g), fillOpacity: first(v, ar(g).fillOpacity) })
}
function areaStrokeColor(g: StyleGroup, color: string) {
  patch(g, { ...areaBase(g), strokeColor: color })
}
function areaStrokeWidth(g: StyleGroup, v: number[] | undefined) {
  patch(g, { ...areaBase(g), strokeWidth: first(v, ar(g).strokeWidth) })
}
function areaStrokeDash(g: StyleGroup, dash: DashStyle) {
  patch(g, { ...areaBase(g), strokeDash: dash })
}
function areaStrokeCasing(g: StyleGroup, on: boolean) {
  patch(g, { ...areaBase(g), strokeCasing: on })
}
function areaCasingColor(g: StyleGroup, casingColor: string) {
  patch(g, { ...areaBase(g), casingColor })
}

// ---- 自动定位到当前工具 / 刚画完的要素对应分组 ----
const groupEls: Partial<Record<GroupKey, HTMLElement>> = {}
function setGroupEl(key: GroupKey, el: unknown) {
  if (el) groupEls[key] = el as HTMLElement
}
function focusGroup(key: GroupKey | null) {
  if (!key) return
  nextTick(() => {
    const el = groupEls[key]
    if (el) el.scrollIntoView({ block: 'nearest', behavior: 'smooth' })
  })
}
function toolGroup(): GroupKey | null {
  if (tool.mode === 'point') return 'point'
  if (tool.mode === 'line') return 'line'
  if (tool.mode === 'polygon') return 'area'
  return null
}

onMounted(() => {
  if (layers.lastAppendedKind) focusGroup(kindGroup(layers.lastAppendedKind))
  else focusGroup(toolGroup())
})

defineExpose({ focusGroup })
</script>

<template>
  <div class="flex h-full flex-col bg-card">
    <div v-if="!layer" class="flex flex-1 items-center justify-center text-sm text-muted-foreground">
      先选择一个图层
    </div>

    <template v-else>
      <div class="panel-section shrink-0">
        <span class="panel-label">当前图层</span>
        <span class="truncate text-sm font-medium">{{ layer.name }}</span>
      </div>

      <ScrollArea v-if="groups.length" class="min-h-0 flex-1">
        <div class="flex flex-col">
          <div v-for="g in groups" :key="g.key" :ref="(el) => setGroupEl(g.key, el)" class="panel-section gap-3">
            <div class="flex items-center gap-1.5">
              <component :is="g.icon" class="size-3.5 text-muted-foreground" />
              <span class="text-xs font-medium text-foreground">{{ g.label }}</span>
            </div>

            <!-- ===== 点 ===== -->
            <template v-if="g.key === 'point'">
              <div>
                <span class="panel-label">颜色</span>
                <div class="mt-2 flex flex-wrap gap-1.5">
                  <button v-for="c in COLOR_PALETTE" :key="c" type="button"
                    :class="cn('style-swatch', pt(g).color === c && 'style-swatch-active')"
                    :style="{ backgroundColor: c }" :title="c" @click="pointColor(g, c)" />
                </div>
              </div>
              <div>
                <div class="flex items-center justify-between">
                  <span class="panel-label">不透明度</span>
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

            <!-- ===== 线 ===== -->
            <template v-else-if="g.key === 'line'">
              <div>
                <span class="panel-label">颜色</span>
                <div class="mt-2 flex flex-wrap gap-1.5">
                  <button v-for="c in COLOR_PALETTE" :key="c" type="button"
                    :class="cn('style-swatch', ln(g).color === c && 'style-swatch-active')"
                    :style="{ backgroundColor: c }" :title="c" @click="lineColor(g, c)" />
                </div>
              </div>
              <div>
                <div class="flex items-center justify-between">
                  <span class="panel-label">不透明度</span>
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
              <div>
                <span class="panel-label">线型</span>
                <div class="style-seg mt-1.5">
                  <button v-for="d in DASH_OPTIONS" :key="d.value" type="button"
                    :class="['style-seg-item', ln(g).dash === d.value && 'style-seg-item-active']"
                    @click="lineDash(g, d.value)">{{ d.label }}</button>
                </div>
              </div>
              <div>
                <div class="flex items-center justify-between">
                  <span class="panel-label">外描边（白色/深色衬底）</span>
                  <Switch :model-value="ln(g).casing"
                    @update:model-value="(v: boolean | undefined) => lineCasing(g, !!v)" />
                </div>
                <div v-if="ln(g).casing" class="mt-2 flex items-center gap-1.5">
                  <span class="panel-label mr-auto">描边色</span>
                  <button v-for="c in CASING_COLORS" :key="c.value" type="button"
                    :class="['style-chip', ln(g).casingColor === c.value && 'style-chip-active']"
                    @click="lineCasingColor(g, c.value)">
                    <span class="style-chip-dot" :style="{ backgroundColor: c.value }" />{{ c.label }}
                  </button>
                </div>
              </div>
            </template>

            <!-- ===== 面 ===== -->
            <template v-else>
              <div>
                <span class="panel-label">填充色</span>
                <div class="mt-2 flex flex-wrap gap-1.5">
                  <button v-for="c in COLOR_PALETTE" :key="`f-${c}`" type="button"
                    :class="cn('style-swatch', ar(g).fillColor === c && 'style-swatch-active')"
                    :style="{ backgroundColor: c }" :title="c" @click="areaFillColor(g, c)" />
                </div>
              </div>
              <div>
                <div class="flex items-center justify-between">
                  <span class="panel-label">填充不透明度</span>
                  <span class="style-value">{{ Math.round(ar(g).fillOpacity * 100) }}%</span>
                </div>
                <Slider :model-value="[ar(g).fillOpacity]" :min="0" :max="1" :step="0.05"
                  @update:model-value="(v: number[] | undefined) => areaFillOpacity(g, v)" />
              </div>

              <div class="style-divider" />

              <div>
                <span class="panel-label">边线色</span>
                <div class="mt-2 flex flex-wrap gap-1.5">
                  <button v-for="c in COLOR_PALETTE" :key="`s-${c}`" type="button"
                    :class="cn('style-swatch', ar(g).strokeColor === c && 'style-swatch-active')"
                    :style="{ backgroundColor: c }" :title="c" @click="areaStrokeColor(g, c)" />
                </div>
              </div>
              <div>
                <div class="flex items-center justify-between">
                  <span class="panel-label">边线宽</span>
                  <span class="style-value">{{ ar(g).strokeWidth }} px</span>
                </div>
                <Slider :model-value="[ar(g).strokeWidth]" :min="0" :max="12" :step="0.5"
                  @update:model-value="(v: number[] | undefined) => areaStrokeWidth(g, v)" />
              </div>
              <div>
                <span class="panel-label">线型</span>
                <div class="style-seg mt-1.5">
                  <button v-for="d in DASH_OPTIONS" :key="d.value" type="button"
                    :class="['style-seg-item', ar(g).strokeDash === d.value && 'style-seg-item-active']"
                    @click="areaStrokeDash(g, d.value)">{{ d.label }}</button>
                </div>
              </div>
              <div>
                <div class="flex items-center justify-between">
                  <span class="panel-label">边线外描边</span>
                  <Switch :model-value="ar(g).strokeCasing"
                    @update:model-value="(v: boolean | undefined) => areaStrokeCasing(g, !!v)" />
                </div>
                <div v-if="ar(g).strokeCasing" class="mt-2 flex items-center gap-1.5">
                  <span class="panel-label mr-auto">描边色</span>
                  <button v-for="c in CASING_COLORS" :key="c.value" type="button"
                    :class="['style-chip', ar(g).casingColor === c.value && 'style-chip-active']"
                    @click="areaCasingColor(g, c.value)">
                    <span class="style-chip-dot" :style="{ backgroundColor: c.value }" />{{ c.label }}
                  </button>
                </div>
              </div>
            </template>
          </div>
        </div>
      </ScrollArea>

      <div v-else class="flex flex-1 items-center justify-center px-4 text-center text-xs text-muted-foreground">
        这个图层还没有要素，绘制后样式选项会出现在这里
      </div>
    </template>
  </div>
</template>
