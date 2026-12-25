<script setup lang="ts">
import { Pin, Magnet } from 'lucide-vue-next'
import { toast } from 'vue-sonner'
import { Button } from '@/components/ui/button'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { useToolStore } from '@/stores/toolStore'

const tool = useToolStore()

function toggleLock() {
  tool.toggleViewLock()
  if (tool.viewLocked) {
    toast('视野已锁定', { description: '地图不可拖动或缩放；绘制、样式、量测照常' })
  } else {
    toast('视野已解锁', { description: '地图恢复拖动与缩放' })
  }
}

function toggleSnap() {
  tool.toggleRefSnap()
  if (tool.refSnap) {
    toast('参照磁吸已开启', { description: '手绘贴近可见矢量线（线要素与多边形边线）时自动吸附；按住 Alt 临时不吸' })
  } else {
    toast('参照磁吸已关闭', { description: '手绘不再吸附参照线' })
  }
}
</script>

<template>
  <div class="map-controls">
    <Tooltip>
      <TooltipTrigger as-child>
        <Button variant="ghost" size="icon"
          :class="['map-ctrl-btn', tool.viewLocked && 'map-ctrl-btn-active']"
          :aria-pressed="tool.viewLocked" :aria-label="tool.viewLocked ? '解锁视野' : '锁定视野'"
          @click="toggleLock">
          <Pin class="size-4" :fill="tool.viewLocked ? 'currentColor' : 'none'" />
        </Button>
      </TooltipTrigger>
      <TooltipContent side="left">
        {{ tool.viewLocked ? '解锁视野' : '锁定视野（地图不可拖动缩放）' }}
      </TooltipContent>
    </Tooltip>

    <Tooltip>
      <TooltipTrigger as-child>
        <Button variant="ghost" size="icon"
          :class="['map-ctrl-btn', tool.refSnap && 'map-ctrl-btn-active']"
          :aria-pressed="tool.refSnap" :aria-label="tool.refSnap ? '关闭参照磁吸' : '开参照磁吸'"
          @click="toggleSnap">
          <Magnet class="size-4" />
        </Button>
      </TooltipTrigger>
      <TooltipContent side="left">
        {{ tool.refSnap ? '关闭参照磁吸（手绘吸附矢量线）' : '参照磁吸（手绘吸附矢量线）' }}
      </TooltipContent>
    </Tooltip>
  </div>
</template>
