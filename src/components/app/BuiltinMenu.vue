<script setup lang="ts">
import { computed, ref } from 'vue'
import { Check, Landmark } from 'lucide-vue-next'
import { toast } from 'vue-sonner'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu, DropdownMenuTrigger, DropdownMenuContent,
  DropdownMenuLabel, DropdownMenuItem,
} from '@/components/ui/dropdown-menu'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { useLayerStore } from '@/stores/layerStore'
import { useProjectStore } from '@/stores/projectStore'
import { BUILTIN_DATASETS, type BuiltinDataset } from '@/lib/builtin'

/**
 * 顶栏「内置专题」数据集入口：紧挨叠加层快捷开关，点开按 group 分组列出数据集，
 * 点击添加为矢量图层（再点移除）。叠加层开关只放顶栏 OverlayChips，不再在菜单里重复。
 */
const layers = useLayerStore()
const project = useProjectStore()
const menuOpen = ref(false)

/** 按 dataset.group 分组，后续新增数据集（文物古迹等）自动归组，不用改菜单结构。 */
const groups = computed(() => {
  const map = new Map<string, BuiltinDataset[]>()
  for (const d of BUILTIN_DATASETS) {
    const list = map.get(d.group)
    if (list) list.push(d)
    else map.set(d.group, [d])
  }
  return Array.from(map, ([group, items]) => ({ group, items }))
})

const active = computed(() => layers.layers.some((l) => l.builtinId))

async function toggleBuiltin(d: BuiltinDataset, e: Event): Promise<void> {
  e.preventDefault()
  if (layers.hasBuiltin(d.id)) {
    const existing = layers.layers.find((l) => l.builtinId === d.id)
    if (existing) {
      layers.remove(existing.id)
      project.markDirty()
    }
    return
  }
  const added = await layers.addBuiltin(d)
  if (!added) {
    toast.error(`无法加载专题数据「${d.name}」`)
    return
  }
  project.markDirty()
}
</script>

<template>
  <div class="flex shrink-0 items-center gap-1.5">
    <div class="topbar-sep" />
    <Tooltip :disabled="menuOpen">
      <DropdownMenu v-model:open="menuOpen">
        <TooltipTrigger as-child>
          <DropdownMenuTrigger as-child>
            <Button variant="ghost" size="icon"
              :class="['overlay-chip', active && 'overlay-chip-active']"
              aria-label="内置专题" :aria-pressed="active">
              <Landmark class="size-4" />
            </Button>
          </DropdownMenuTrigger>
        </TooltipTrigger>
        <TooltipContent side="bottom">内置专题</TooltipContent>
        <DropdownMenuContent align="start" class="w-80">
          <template v-for="g in groups" :key="g.group">
            <DropdownMenuLabel class="flex items-center gap-1.5 font-medium text-muted-foreground">
              <Landmark class="size-3" /> {{ g.group }}
            </DropdownMenuLabel>
            <DropdownMenuItem v-for="d in g.items" :key="d.id"
              class="gap-2" @select="(e: Event) => toggleBuiltin(d, e)">
              <span class="min-w-0 flex-1">
                <span class="block truncate">{{ d.name }}</span>
                <span class="block truncate text-muted-foreground">{{ d.description }}</span>
              </span>
              <span class="shrink-0 tabular-nums text-muted-foreground">{{ d.featureCount }}</span>
              <Check v-if="layers.hasBuiltin(d.id)" class="size-3.5 shrink-0 text-primary" />
              <span v-else class="size-3.5 shrink-0" />
            </DropdownMenuItem>
          </template>
        </DropdownMenuContent>
      </DropdownMenu>
    </Tooltip>
  </div>
</template>
