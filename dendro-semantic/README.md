# dendro-semantic

文本语义声明 → 编译语义 IR → 版本化数据库 meta schema。

- **权威输入**：配置目录中的 YAML/JSON 声明（`Entity` / `Aggregate` / `View` /
  `Extension` / `Binding` / `Policy` / `Type`）。声明是语义关系的唯一权威源；
  `dendro_aef::semantic` 中的 Rust 类型是链接/校验后的不可变编译表示。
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
- **事务化文件存储适配**：`SemanticStorageAdapter`（无 DB driver、独立于
  `dendro-gateway`）以内容寻址不可变快照文件 + 每 scope active/epoch 指针 + 写前日志
  journal + 原子 rename 提交点 + 单写者锁 + append-only audit log 实现
  `sync_directory`/`sync_snapshot`/`activate_snapshot`/`load_active_snapshot`/
  `active_provider`/`list_scopes`/`list_snapshots`/`audit_log`；读取时重新校验
  snapshot 内容地址，崩溃后自动幂等回放已提交 journal；激活 breaking 快照同样以
  `semantic_compat` 拒绝；同一声明目录在不同 scope 生成独立快照，scope 间激活指针
  与 epoch 隔离；不执行任何业务表 DDL。
- **写入/DML 策略执行**：`SemanticDmlExecutor` 在参考内存行集上执行 INSERT/UPDATE/
  DELETE 最小闭环：write 字段策略（deny 优先/sensitive 需 allow）、row write policy
  USING/WITH CHECK 语义（UPDATE 候选行违规整条原子失败，UPDATE/DELETE 不可见行跳过并
  计入 `skipped_rows`）、predicate 引用字段的 read 策略（敏感字段需显式 allow）、
  必填/非空与 writable/derived 校验，返回 `DmlExecutionResult` 与
  `DmlPolicyDecision`（含 binding/physical relation）。
- **业务对象 / 扩展包层**：文本声明 `Package`/`ExtensionTable`/`Rule`/`Action`：
  `Package` 版本化/依赖/所有权唯一分组 Extension/View/Binding/Policy/Type/扩展表/
  rules/actions；逻辑 `ExtensionTable` 经 `Binding target: extension_table:<id>` 做
  物理映射并支持字段级 provenance；`Rule` 用结构化 IR `when`/`condition` + severity
  与 actions，`Action` 闭合为 `reject`/`set_field`/`emit_event`；`PackageRuntime`
  提供规则求值、声明式 action 执行（返回 mutated record/event payload/blocked）与
  extension table 解析；发布计划写入 package/extension_table/rule/action meta 表，
  兼容性检查覆盖包层变更。
- **BO View draft / 聚合事务**：`DraftManager` 实现聚合实例 draft 生命周期
  （`Open → Validated → Committed` / `Open|Validated → Discarded`，终态 fail-closed）、
  单聚合实例事务边界（root key + owned member，成员 join 必须与 root 父键一致，
  commit 原子替换整个聚合并递增 revision，discard 不改 committed），以及 draft/BO
  View 读写权限闭合（write 字段/行策略在候选行和最终验证时重放；read BO View 字段
  策略 deny 优先/sensitive 需 allow，行策略可见性过滤，draft overlay 与 committed
  读隔离）。
- **Pinned 记录版本与优化器 provenance 门禁**：`InMemorySemanticProvider::with_snapshot`
  保留按 id 寻址的历史快照，`PinnedSemanticProvider` 按 `PinnedRecordVersion` 使用写时
  历史结构/绑定并仅附加当前 active snapshot 策略（hash/版本化/历史缺失 fail-closed）；
  `dendro_ir::meta::ConstraintProvenance`（`PhysicalEnforced`/`Inherited`/`Logical`）与
  `TableDef::{rewrite_safe_unique_keys,has_rewrite_safe_unique_key}` 作为 DISTINCT /
  LEFT JOIN 消除等正确性改写的唯一门禁，逻辑声明与继承事实不授权改写。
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

`dendro-semantic` binary 与独立 `dendro-cli` binary 共享同一实现（无数据库驱动）：

```sh
cargo run -p dendro-semantic --bin dendro-semantic -- check semantic/
cargo run -p dendro-semantic --bin dendro-semantic -- show semantic/ --entity sales.order --json
cargo run -p dendro-semantic --bin dendro-semantic -- plan semantic/ --dialect pg --activate --with-schema
cargo run -p dendro-semantic --bin dendro-semantic -- diff old-semantic/ semantic/ --json
cargo run -p dendro-semantic --bin dendro-semantic -- migrate-plan old-semantic/ semantic/ --json
cargo run -p dendro-semantic --bin dendro-semantic -- schema

cargo run -p dendro-cli -- sync semantic/ --store /var/lib/dendro/semantic --scope tenant-a --activate --json
cargo run -p dendro-cli -- active --store /var/lib/dendro/semantic --scope tenant-a --json
cargo run -p dendro-cli -- load --store /var/lib/dendro/semantic --scope tenant-a
cargo run -p dendro-cli -- activate snap_<hash> --store /var/lib/dendro/semantic --scope tenant-a --json
cargo run -p dendro-cli -- scopes --store /var/lib/dendro/semantic --json
cargo run -p dendro-cli -- snapshots --store /var/lib/dendro/semantic --scope tenant-a --json
cargo run -p dendro-cli -- audit --store /var/lib/dendro/semantic --scope tenant-a --json
```

`--store <dir>` 也可通过 `DENDRO_SEMANTIC_STORE` 提供。`sync`/`active`/`load`/`activate`/
`scopes`/`snapshots`/`audit` 使用 `SemanticStorageAdapter` 文件存储；`plan` 输出 JSON
（`snapshot_id`/`content_hash`/`dialect`/`statements`），供应用通过
`SemanticSqlExecutor` 执行。`dendro-gateway` 仅处理 wire 协议，不接入数据库驱动或
语义存储适配层。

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
