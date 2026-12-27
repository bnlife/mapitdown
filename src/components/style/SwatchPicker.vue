<script setup lang="ts">
import { computed } from 'vue'
import { COLOR_PALETTE } from '@/types'
import { cn } from '@/lib/utils'

/** 10 色色板行：标题 + 圆形/方形色块按钮，选中态带描边；样式面板填充色 / 边线色共用。 */
const props = defineProps<{
  label: string
  modelValue: string
  palette?: string[]
}>()
const emit = defineEmits<{ (e: 'update:modelValue', color: string): void }>()

const colors = computed(() => props.palette ?? COLOR_PALETTE)
</script>

<template>
  <div>
    <span class="panel-label">{{ props.label }}</span>
    <div class="mt-1.5 flex flex-wrap gap-1.5">
      <button v-for="c in colors" :key="c" type="button"
        :class="cn('style-swatch', props.modelValue === c && 'style-swatch-active')"
        :style="{ backgroundColor: c }" :title="c" @click="emit('update:modelValue', c)" />
    </div>
  </div>
</template>
