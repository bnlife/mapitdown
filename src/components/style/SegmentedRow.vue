<script setup lang="ts">
import type { DashStyle } from '@/types'

/** 分段槽一行：标签 + 等分按钮（文字档位或线型图标）；选中态由 active 下标决定。 */
export interface SegmentedOption {
  label: string
  title?: string
  dash?: DashStyle
}

const props = defineProps<{
  label: string
  options: SegmentedOption[]
  active: number
  /** true 时渲染 22×12 线型小图标（实线 / 虚线 / 点线） */
  icon?: boolean
}>()
const emit = defineEmits<{ (e: 'select', index: number): void }>()

function iconDash(dash: DashStyle | undefined): string | undefined {
  if (!dash || dash === 'solid') return undefined
  return dash === 'dashed' ? '5 3' : '0.1 3.4'
}
</script>

<template>
  <div class="style-row">
    <span class="style-row-label">{{ props.label }}</span>
    <div class="style-opts">
      <button v-for="(o, i) in props.options" :key="o.label" type="button"
        :class="[props.icon ? 'style-icon-opt' : 'style-opt',
          props.active === i && (props.icon ? 'style-icon-opt-active' : 'style-opt-active')]"
        :title="o.title ?? (props.icon ? o.label : undefined)" @click="emit('select', i)">
        <svg v-if="props.icon" width="22" height="12" viewBox="0 0 22 12" aria-hidden="true">
          <line x1="2" y1="6" x2="20" y2="6" stroke="currentColor" stroke-width="2"
            :stroke-dasharray="iconDash(o.dash)" stroke-linecap="round" />
        </svg>
        <template v-else>{{ o.label }}</template>
      </button>
    </div>
  </div>
</template>
