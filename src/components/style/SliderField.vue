<script setup lang="ts">
import { Slider } from '@/components/ui/slider'

/** 精确滑块一行：标签 + 当前值 + 原 Slider；用于样式面板「更多」里的低频微调。 */
const props = defineProps<{
  label: string
  value: number
  display: string
  min: number
  max: number
  step: number
}>()
const emit = defineEmits<{ (e: 'update:modelValue', value: number): void }>()

function onSlider(v: number[] | undefined) {
  const n = Array.isArray(v) && v.length ? v[0] : props.value
  emit('update:modelValue', n)
}
</script>

<template>
  <div>
    <div class="flex items-center justify-between">
      <span class="panel-label">{{ props.label }}</span>
      <span class="style-value">{{ props.display }}</span>
    </div>
    <Slider :model-value="[props.value]" :min="props.min" :max="props.max" :step="props.step"
      @update:model-value="onSlider" />
  </div>
</template>
