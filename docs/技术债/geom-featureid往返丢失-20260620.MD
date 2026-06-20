# TD-2：Feature.id/bbox 往返丢失（按需扩展模型）

| 字段 | 值 |
|------|----|
| **编号** | TD-2（永不复用） |
| **类别** | geom |
| **状态** | 未处理 |
| **创建日期** | 2026-06-20 |
| **预计处理阶段** | 阶段4（接入数据源时按需；若无源需要，永不处理） |
| **来源** | 第三方体检报告 docs/2026-06-20_Kimiv2.7对geom.rs的体检.md 第 4 条 |

---

## 位置

`src-tauri/src/geom.rs` `feature_to_geojson_feature`（约 368-394 行），其中：
```rust
let mut gf = geojson::Feature {
    bbox: None,
    ...
    id: None,
    ...
};
```

## 问题

`geojson::Feature` 的顶层 `id` 和 `bbox` 在反向翻译（Feature → GeoJSON）时永远为 `None`。若数据源依赖顶层 `id`（如 CHGIS 的永久标识符），往返后会丢失。

## 为什么现在不改

1. **阶段4 交接文档确认数据源实际情况**：
   - CHGIS 是 Shapefile（.dbf 属性表），**无 GeoJSON 顶层 id**，标识在 properties。
   - AWMC / DARMC 是 GeoJSON，但语义标识同样在 properties（name / period 等），不在顶层 id。
2. 扩展 `Feature` 加 id 字段会动 `models.rs`，牵连阶段4/6/7 所有构造点，代价大。
3. 当前**没有任何数据源真正依赖顶层 id**。

## 触发条件（何时该回头处理）

阶段4 接入数据源时，若发现某源的 Feature 往返后**丢失了顶层 id 且该 id 是业务必需的**（不是能在 properties 里找到的），才回头扩展 `Feature` 结构。

## 正确改法（若触发）

1. `models.rs` 的 `Feature` 加 `pub id: Option<serde_json::Value>` 字段。
2. `geojson_feature_to_feature` 正向翻译时读 `gf.id` 存入。
3. `feature_to_geojson_feature` 反向翻译时写回 `gf.id`。
4. 所有 `Feature { ... }` 构造点补 `id: None`（或用 `..Default::default()`）。
5. 补往返测试：带 id 的 GeoJSON → Feature → GeoJSON，id 一致。

## 还债检查清单（处理时对照）

- [ ] 确认有数据源真的需要顶层 id（否则直接标 `已放弃`）
- [ ] models.rs Feature 加 id 字段
- [ ] geom.rs 双向翻译补 id 处理
- [ ] 补往返测试
- [ ] 更新看板 `readme+清单.MD` 该行状态
