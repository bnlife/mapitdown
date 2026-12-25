import { defineStore } from 'pinia'
import type { ToolMode } from '@/types'

interface State {
  mode: ToolMode
  darkMode: boolean
  /** 专注模式：收起工具条与侧栏，只留画布和状态栏，便于导出干净画幅。 */
  focusMode: boolean
  cursor: [number, number] | null
  measureText: string
  statusText: string
  /** 当前绘制中的坐标串 */
  draft: [number, number][]
  /** 量测是否已完成（完成后结果留在画布上，可拖拽节点微调） */
  measureFinished: boolean
}

export const useToolStore = defineStore('tool', {
  state: (): State => ({
    mode: 'pan',
    darkMode: false,
    focusMode: false,
    cursor: null,
    measureText: '',
    statusText: '就绪',
    draft: [],
    measureFinished: false,
  }),

  getters: {
    isDrawing(state): boolean {
      return ['point', 'line', 'polygon', 'measure-line', 'measure-polygon'].includes(state.mode)
    },
    isMeasure(state): boolean {
      return state.mode === 'measure-line' || state.mode === 'measure-polygon'
    },
  },

  actions: {
    setMode(mode: ToolMode) {
      this.mode = mode
      this.draft = []
      this.measureText = ''
      this.measureFinished = false
      this.statusText = mode === 'pan' ? '就绪' : `工具：${mode}`
    },
    setCursor(c: [number, number] | null) {
      this.cursor = c
    },
    pushDraft(c: [number, number]) {
      this.draft.push(c)
    },
    /** 拖拽节点微调：更新某个顶点坐标。 */
    moveDraftPoint(idx: number, c: [number, number]) {
      if (idx >= 0 && idx < this.draft.length) this.draft[idx] = c
    },
    clearDraft() {
      this.draft = []
      this.measureText = ''
      this.measureFinished = false
    },
    finishMeasure() {
      this.measureFinished = true
    },
    setMeasure(text: string) {
      this.measureText = text
    },
    setStatus(text: string) {
      this.statusText = text
    },
    toggleDark() {
      this.darkMode = !this.darkMode
      const el = document.documentElement
      if (this.darkMode) el.classList.add('dark')
      else el.classList.remove('dark')
    },
    toggleFocus() {
      this.focusMode = !this.focusMode
    },
  },
})
