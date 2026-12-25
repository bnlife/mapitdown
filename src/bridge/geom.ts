import { invoke } from '@tauri-apps/api/core'

export const geomBridge = {
  distance: (a: [number, number], b: [number, number]) =>
    invoke<number>('haversine_distance', { a, b }),
  line: (coords: [number, number][]) => invoke<number>('measure_line', { coords }),
  polygon: (coords: [number, number][]) => invoke<number>('measure_polygon', { coords }),
  bbox: (bbox: [number, number, number, number]) =>
    invoke<number>('measure_bbox', { bbox }),
  span: (bbox: [number, number, number, number]) =>
    invoke<number[]>('bbox_span', { bbox }),
}
