<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Mountain, Satellite, Route, Waves, Map as MapIcon, Check } from 'lucide-vue-next'
import { Button } from '@/components/ui/button'
import { Badge } from '@/components/ui/badge'
import { Dialog, DialogContent, DialogTitle, DialogDescription } from '@/components/ui/dialog'
import { ScrollArea } from '@/components/ui/scroll-area'
import { useSourceStore } from '@/stores/sourceStore'
import { getThumbnail } from '@/lib/thumbnail'
import { toast } from 'vue-sonner'
import { cn } from '@/lib/utils'
import type { TileSource } from '@/types'

const props = defineProps<{ open: boolean }>()
const emit = defineEmits<{ (e: 'update:open', v: boolean): void }>()

const sources = useSourceStore()
const isOpen = computed({
  get: () => props.open,
  set: (v: boolean) => emit('update:open', v),
})

const thumbs = ref<Record<string, string>>({})
const failed = ref<Record<string, boolean>>({})
let alive = true

/**
 * 打开时拼缩略图：当前底图优先，其余以 3 个源并发推进。
 * 每个源内部 8 张瓦片并行；限流避免一次打爆 IPC，又不让后面的分类等太久。
 */
watch(() => props.open, async (v) => {
  if (!v) return
  alive = true
  const pending = sources.basemaps
    .filter((s) => !thumbs.value[s.id] && !failed.value[s.id])
    .sort((a, b) => (a.id === sources.activeId ? -1 : b.id === sources.activeId ? 1 : 0))
  let cursor = 0
  async function worker() {
    while (cursor < pending.length && alive && props.open) {
      const s = pending[cursor++]
      const url = await getThumbnail(s.id)
      if (!alive) return
      if (url) thumbs.value = { ...thumbs.value, [s.id]: url }
      else failed.value = { ...failed.value, [s.id]: true }
    }
  }
  await Promise.all([worker(), worker(), worker()])
}, { immediate: true })

function categoryIcon(category: string) {
  switch (category) {
    case '地形': return Mountain
    case '影像': return Satellite
    case '街道': return Route
    case '专题': return Waves
    default: return MapIcon
  }
}

async function pick(s: TileSource) {
  if (s.id === sources.activeId) {
    isOpen.value = false
    return
  }
  try {
    await sources.setActive(s.id)
    toast.success(`底图已切换为「${s.name}」`)
    isOpen.value = false
  } catch (e) {
    toast.error(`切换失败: ${e}`)
  }
}
</script>

<template>
  <Dialog v-model:open="isOpen">
    <DialogContent class="flex max-h-[90vh] flex-col gap-3 p-4 sm:max-w-[620px]">
      <div class="flex items-center gap-2 pr-8">
        <DialogTitle class="text-sm font-medium">底图 · 选一张</DialogTitle>
        <Badge variant="secondary">恰好选一</Badge>
        <span class="ml-auto text-xs text-muted-foreground">{{ sources.basemaps.length }} 个预设</span>
      </div>
      <DialogDescription class="sr-only">按分类浏览底图预设，选择一张作为不透明栈底，选完自动收起。</DialogDescription>

      <ScrollArea class="max-h-[72vh] pr-1">
        <div class="flex flex-col gap-3">
          <div v-for="g in sources.basemapGroups" :key="g.category">
            <div class="mb-1.5 text-[11px] font-medium tracking-wide text-muted-foreground">
              {{ g.category }} · {{ g.items.length }}
            </div>
            <div class="grid grid-cols-4 gap-2">
              <Button v-for="s in g.items" :key="s.id" variant="ghost"
                :class="cn('basemap-card', s.id === sources.activeId && 'basemap-card-active')"
                :title="`${s.name} · 瓦片上限 z${s.max_zoom}`" @click="pick(s)">
                <span class="basemap-thumb">
                  <img v-if="thumbs[s.id]" :src="thumbs[s.id]" :alt="s.name" class="h-full w-full object-cover" />
                  <component v-else :is="categoryIcon(g.category)" class="size-5 text-muted-foreground/60" />
                  <span v-if="s.id === sources.activeId" class="basemap-check">
                    <Check class="size-3" />
                  </span>
                </span>
                <span class="w-full truncate text-left text-[11px] leading-tight">{{ s.name }}</span>
                <span class="w-full text-left text-[10px] tabular-nums text-muted-foreground">z{{ s.max_zoom }}</span>
              </Button>
            </div>
          </div>
        </div>
      </ScrollArea>

      <div class="flex items-center gap-2 border-t pt-2 text-[11px] text-muted-foreground">
        <span>缩略图取 z2 真实瓦片拼成，走现有缓存</span>
        <span class="ml-auto">选中即切换并收起</span>
      </div>
    </DialogContent>
  </Dialog>
</template>
