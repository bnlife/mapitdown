// 地图工作台前端逻辑（阶段1：核心预览链路）
// 监听 Tauri 事件获取瓦片 server 端口，初始化 MapLibre GL

(async () => {
  // 等待 Tauri 事件就绪
  if (window.__TAURI__) {
    await window.__TAURI__.event.listen('tile-server-ready', (event) => {
      const port = event.payload;
      initMap(port);
    });
  } else {
    // 开发回退：Tauri API 未暴露时允许手动指定端口
    console.warn('__TAURI__ not available, using fallback port 1420');
    initMap(1420);
  }
})();

function initMap(port) {
  const map = new maplibregl.Map({
    container: 'map',
    style: {
      version: 8,
      sources: {
        'arcgis-tiles': {
          type: 'raster',
          tiles: [`http://127.0.0.1:${port}/{z}/{x}/{y}.png`],
          tileSize: 256,
          attribution: 'ArcGIS World Shaded Relief'
        }
      },
      layers: [{
        id: 'arcgis-layer',
        type: 'raster',
        source: 'arcgis-tiles',
        minzoom: 0,
        maxzoom: 16
      }]
    },
    center: [0, 20],
    zoom: 2
  });

  console.log(`MapLibre initialized with tile server on port ${port}`);
}
