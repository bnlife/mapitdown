<script setup lang="ts">
import { ref } from 'vue'
import type { Component } from 'vue'
import {
  ChevronLeft, ChevronRight, Droplets, Languages, Layers, Map, Route, TrainFront, Waves,
} from 'lucide-vue-next'
import { Button } from '@/components/ui/button'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import OverlayMenu from '@/components/map/OverlayMenu.vue'
import { useSourceStore } from '@/stores/sourceStore'
import { useOverlayStore } from '@/stores/overlayStore'
import { cn } from '@/lib/utils'
import type { TileSource } from '@/types'

const sources = useSourceStore()
const overlays = useOverlayStore()
/** 顶栏参考层开关默认展开；收起后只保留「叠加层 (n/m) ▾」下拉。 */
const collapsed = ref(false)

/** 叠加层预设的图形化图标（按源 id 映射；用户自定义叠加层回退到 Layers）。 */
const overlayIcons: Record<string, Component> = {
  'esri-boundaries': Map,
  'esri-transportation': Route,
  'esri-ocean-ref': Waves,
  'esri-hydro-ref': Droplets,
  'google-label-zh': Languages,
  'openrailway-global': TrainFront,
}

function iconFor(s: TileSource): Component {
  return overlayIcons[s.id] ?? Layers
}
</script>

<template>
  <div class="topbar-sep" />
  <div class="overlay-switches-wrap">
    <div v-if="!collapsed" class="overlay-switches">
      <Tooltip v-for="s in sources.overlayCatalog" :key="s.id">
        <TooltipTrigger as-child>
          <Button variant="ghost" size="icon"
            :class="cn('overlay-chip', overlays.hasSource(s.id) && 'overlay-chip-active')"
            :aria-label="s.name" :aria-pressed="overlays.hasSource(s.id)"
            @click="overlays.toggleSource(s)">
            <component :is="iconFor(s)" class="size-4" />
          </Button>
        </TooltipTrigger>
        <TooltipContent side="bottom" class="max-w-56">
          <span class="font-medium">{{ s.name }}</span>
          <span class="block text-[11px] opacity-70">
            {{ overlays.hasSource(s.id) ? '已叠加 · 点击取消' : '点击叠加' }} · 瓦片上限 z{{ s.max_zoom }}
          </span>
        </TooltipContent>
      </Tooltip>
    </div>
    <OverlayMenu v-else label="叠加层" :count="true" />
    <Tooltip>
      <TooltipTrigger as-child>
        <Button variant="ghost" size="icon" class="overlay-fold-btn"
          :aria-label="collapsed ? '展开叠加层开关' : '收起叠加层开关'" @click="collapsed = !collapsed">
          <ChevronRight v-if="collapsed" class="size-3.5" />
          <ChevronLeft v-else class="size-3.5" />
        </Button>
      </TooltipTrigger>
      <TooltipContent side="bottom">{{ collapsed ? '展开叠加层开关' : '收起叠加层开关' }}</TooltipContent>
    </Tooltip>
  </div>
</template>
