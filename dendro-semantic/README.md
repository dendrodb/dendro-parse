# dendro-semantic

文本语义声明 → 编译语义 IR → 版本化数据库 meta schema。

- **权威输入**：配置目录中的 YAML/JSON 声明（`Entity` / `Aggregate` / `View` /
  `Extension` / `Binding` / `Policy` / `Type`）。声明是语义关系的唯一权威源；
  `dendro_ir::semantic` 中的 Rust 类型是链接/校验后的不可变编译表示。
- **编译**：`compile_directory(path, scope)` 严格解析（未知字段报错，拒绝 raw SQL
  表达式）→ 表达式 op schema/作用域/粗类型/环校验 → 链接引用 → 类型/聚合/扩展/视图/
  绑定/扩展字段策略校验、快照兼容性/breaking-change 诊断 → 生成内容寻址的
  `SemanticCatalogSnapshot`（`snapshot_id` + SHA-256 `content_hash`）。
- **索引 provenance**：`resolve_index_hints(snapshot, dialect, MetadataSnapshot)` 将
  逻辑 `indexHints` 映射到物理列并匹配物理索引，记录 origin/definition/来源与
  valid/ready/predicate；只有物理唯一索引精确强制时 `physical_unique_enforced` 才为
  true，逻辑 `unique` hint 不冒充强制约束。
- **数据库 meta schema**：`SqlMetaStore` 提供版本化 meta 表 DDL、不可变快照行、
  Entity/Field/Aggregate/Member/View/Extension/Binding/Policy/PolicyField/Type
  规范化行以及 scope 激活指针；`sync_directory(executor, dir, scope, activate, ...)`
  通过 `SemanticSqlExecutor` 执行，支持幂等重同步/原子快照发布；激活不同快照前
  与当前 active 快照做兼容性检查，breaking change 以 `semantic_compat` 拒绝激活
  （需显式迁移/upcast）；不修改业务表结构。
- **解析集成**：`InMemorySemanticProvider`（或任何实现 `dendro_ir::semantic::SemanticProvider`
  的 provider，从 DB/文件/远程加载快照）作为 `RewriteContext.semantic` 的独立 provider；
  lowering 先查物理 `MetaProvider`，未命中时解析实体/视图，改写 `std.scan` 到绑定
  物理 relation，并在 `std.field` 上映射/记录语义字段来源。扩展字段、列重命名、
  schema 限定物理 relation 都走这条路径；派生字段、Binding `expr`/`jsonPath` 字段与
  复合 Type 的 `member` 成员访问展开为标准 IR 表达式 op（含 `std.json_get` 按目标
  方言发射，保留 SSA dominance）；未解析语义字段失败关闭；View `count/collection`
  通过 aggregate member binding 解析 join 列并展开为 correlated `std.collection_count`，
  缺 member binding/非物理 join/非 root parent 等形态 fail-closed；Binding `joins`
  通用关系计划按需懒展开为 joined `std.scan` + `std.join(left|inner)`，支持多 join
  条件、共享 join 去重、joined 列 JSON 路径与派生表达式引用；`RewriteContext.access`
  （`with_access_context` 注入 `SemanticAccessContext`）驱动当前快照 Policy 的字段
  可见性检查（deny 优先/sensitive 默认拒绝/扩展嵌入 deny policy）、row condition 下推
  为 `std.filter`，被拒字段/wildcard fail-closed。

## CLI

`dendro-semantic` binary（无需数据库驱动）：

```sh
cargo run -p dendro-semantic --bin dendro-semantic -- check semantic/
cargo run -p dendro-semantic --bin dendro-semantic -- show semantic/ --entity sales.order --json
cargo run -p dendro-semantic --bin dendro-semantic -- plan semantic/ --dialect pg --activate --with-schema
cargo run -p dendro-semantic --bin dendro-semantic -- diff old-semantic/ semantic/ --json
cargo run -p dendro-semantic --bin dendro-semantic -- migrate-plan old-semantic/ semantic/ --json
cargo run -p dendro-semantic --bin dendro-semantic -- schema
```

`plan` 输出 JSON（`snapshot_id`/`content_hash`/`dialect`/`statements`），供应用通过
`SemanticSqlExecutor` 执行；数据库 `sync` 命令由应用适配层或独立 `dendro-cli` 提供，
不放入 `dendro-gateway`。

完整字段规范：[`docs/SEMANTIC-YAML-SPEC.md`](docs/SEMANTIC-YAML-SPEC.md)。

## 声明示例

```yaml
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
extensible:
  fields: true
fields:
  - { id: id, type: uuid, nullable: false, writable: false }
  - { id: order_no, type: string(32), nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Extension
id: acme.esg
version: "1.0.0"
namespace: acme
target: entity:sales.order
fields:
  - { id: eco_level, type: string(1), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: prod.pg.sales_order
target: entity:sales.order
scope: { dialect: pg }
relation: orders
fields:
  id: id
  order_no: order_number
  eco_level: extmap
```

`RecordVersioning` 文本值：`latest | pinned | inherit`。Owned Aggregate member 的
实体必须声明 `inherit`，聚合根实体必须是 `latest` 或 `pinned`；`Aggregate.root`
是 Entity 引用（不存在独立 AggregateRoot 对象）。

## Meta schema

表前缀 `dendro_semantic_`：

- `snapshot`（不可变快照文档 + hash/scope/apiVersion）
- `active`（scope → snapshot_id / epoch / activated_at）
- `entity` / `field`（owner_kind = entity/extension/view）
- `aggregate` / `aggregate_member`（含 `source_extension`）
- `view` / `extension` / `binding` / `policy` / `policy_field` / `type`

`ensure_schema_statements()` 返回跨 PG/MySQL/SQLite/DuckDB 兼容的
`CREATE TABLE IF NOT EXISTS` 语句；`activation_statement()` 按方言生成
`ON CONFLICT` / `ON DUPLICATE KEY UPDATE` 激活指针。调用方实现
`SemanticSqlExecutor` 对接具体连接/事务；单元测试见 `tests/semantic.rs`。
