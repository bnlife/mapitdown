import { invoke } from '@tauri-apps/api/core'
import type { FeatureCollection, ImportResult } from '@/types'

export const importsBridge = {
  importFiles: (paths: string[]) => invoke<ImportResult[]>('import_files', { paths }),
  parseGeojsonText: (text: string) =>
    invoke<FeatureCollection>('parse_geojson_text', { text }),
  filterFeatures: (bbox: [number, number, number, number], collection: FeatureCollection) =>
    invoke<FeatureCollection>('filter_features', { bbox, collection }),
}
