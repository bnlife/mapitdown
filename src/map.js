// 地图工作台前端逻辑（阶段1：核心预览链路）
// MapLibre GL 直连 ArcGIS 源站，不经过本地 HTTP server

function showStatus(msg) {
  var box = document.getElementById('status-box');
  if (box) {
    box.className = 'status-info';
    box.textContent = msg;
  }
  console.log('[map]', msg);
}

function showError(err) {
  var box = document.getElementById('status-box');
  if (box) {
    box.className = 'status-error';
    box.textContent = '错误: ' + err;
  }
  console.error('[map]', err);
}

function hideOverlay() {
  var overlay = document.getElementById('status-overlay');
  if (overlay) {
    overlay.style.display = 'none';
  }
}

function initMap() {
  showStatus('正在初始化地图...');
  try {
    var map = new maplibregl.Map({
      container: 'map',
      style: {
        version: 8,
        sources: {
          'arcgis-tiles': {
            type: 'raster',
            // ArcGIS 用 z/y/x 顺序，模板里 y 在 x 前面
            tiles: ['https://server.arcgisonline.com/ArcGIS/rest/services/World_Shaded_Relief/MapServer/tile/{z}/{y}/{x}'],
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

    map.on('load', function() {
      showStatus('地图加载完成');
      setTimeout(hideOverlay, 1000);
    });

    map.on('error', function(e) {
      var msg = e.error ? e.error.message : JSON.stringify(e);
      showError('地图错误: ' + msg);
    });
  } catch (e) {
    showError('地图初始化失败: ' + (e.message || e));
  }
}

// 主入口
(function main() {
  showStatus('正在初始化...');

  if (typeof maplibregl === 'undefined') {
    showError('MapLibre GL 库未加载，请检查 maplibre-gl.js 是否存在');
    return;
  }
  showStatus('MapLibre 已加载，正在加载地图...');

  initMap();
})();
