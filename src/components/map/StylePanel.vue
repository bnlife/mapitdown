<script setup lang="ts">
import { computed } from 'vue'
import { Slider } from '@/components/ui/slider'
import { Button } from '@/components/ui/button'
import { useLayerStore } from '@/stores/layerStore'
import { useProjectStore } from '@/stores/projectStore'
import { COLOR_PALETTE } from '@/types'
import { cn } from '@/lib/utils'

const layers = useLayerStore()
const project = useProjectStore()

const layer = computed(() => layers.active)
const kinds = computed(() => layer.value?.kinds ?? [])

function activeKind(): string {
  return kinds.value[0] ?? ''
}

function style() {
  const l = layer.value
  const k = activeKind()
  if (!l || !k) return null
  return l.styles[k] ?? null
}

function setColor(color: string) {
  const l = layer.value
  const k = activeKind()
  if (!l || !k) return
  layers.updateStyle(l.id, k, { color })
  project.markDirty()
}

function setOpacity(v: number[] | undefined) {
  const l = layer.value
  const k = activeKind()
  if (!l || !k || !v?.length) return
  layers.updateStyle(l.id, k, { opacity: v[0] })
  project.markDirty()
}

function setWidth(v: number[] | undefined) {
  const l = layer.value
  const k = activeKind()
  if (!l || !k || !v?.length) return
  layers.updateStyle(l.id, k, { width: v[0] })
  project.markDirty()
}
</script>

<template>
  <div class="panel h-full">
    <div class="panel-header"><span>样式</span></div>

    <div v-if="!layer" class="flex flex-1 items-center justify-center text-sm text-muted-foreground">
      先选择一个图层
    </div>

    <template v-else>
      <div class="panel-section">
        <span class="panel-label">当前图层</span>
        <span class="truncate text-sm">{{ layer.name }}</span>
        <span class="panel-label">几何类型：{{ kinds.join('、') || '无' }}</span>
      </div>

      <div v-if="style()" class="panel-section gap-3">
        <div>
          <span class="panel-label">颜色</span>
          <div class="mt-2 flex flex-wrap gap-1.5">
            <Button v-for="c in COLOR_PALETTE" :key="c" variant="ghost" size="icon"
              :class="cn('h-6 w-6 rounded-md border-2 transition-transform hover:scale-110',
                style()!.color === c ? 'border-foreground scale-110' : 'border-transparent')"
              :style="{ backgroundColor: c }" :title="c" @click="setColor(c)" />
          </div>
        </div>

        <div>
          <div class="flex items-center justify-between">
            <span class="panel-label">不透明度</span>
            <span class="text-xs text-muted-foreground">{{ Math.round(style()!.opacity * 100) }}%</span>
          </div>
          <Slider :model-value="[style()!.opacity]" :min="0" :max="1" :step="0.05"
            @update:model-value="setOpacity" />
        </div>

        <div>
          <div class="flex items-center justify-between">
            <span class="panel-label">线宽 / 点径</span>
            <span class="text-xs text-muted-foreground">{{ style()!.width }}</span>
          </div>
          <Slider :model-value="[style()!.width]" :min="1" :max="10" :step="0.5"
            @update:model-value="setWidth" />
        </div>
      </div>

      <div class="panel-section mt-auto">
        <p class="text-xs text-muted-foreground">
          样式按几何类型分别保存，随工程文件一起持久化；修改即时在画布上预览。
        </p>
      </div>
    </template>
  </div>
</template>
