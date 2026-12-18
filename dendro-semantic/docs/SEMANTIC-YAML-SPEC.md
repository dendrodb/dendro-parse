# Semantic YAML 声明规范（`dendro.semantic/v1`）

> 状态：与 `dendro-semantic` 当前编译器实现对齐的规范草案。
> 语义关系的权威来源是配置目录中的文本声明；`dendro_aef::semantic` 中的 Rust 类型是
> 链接、校验后的不可变编译快照。物理 `MetadataSnapshot` 不包含 Entity。

## 1. 目录与文件

- 输入是一个配置目录；递归读取 `.yaml` / `.yml` / `.json` 文件。
- 跳过以 `.` 开头的文件和目录；文件按路径排序处理，结果确定。
- YAML 支持 `---` 多文档；JSON 支持单个声明对象或声明对象数组。
- UTF-8；每个声明必须是顶层 mapping。
- 所有声明 body **严格模式**：未知字段报错（`deny_unknown_fields`），不做静默忽略。
- 声明之间不依赖文件顺序；引用通过稳定 ID/typed ref 解析。

## 2. 通用 envelope

每个文档必须包含：

```yaml
apiVersion: dendro.semantic/v1   # 必须精确匹配
kind: Entity                     # 见 §2.4；新增 SearchIndex（别名 Search）
id: sales.order                  # 必填稳定 ID
```

### 2.1 ID 与名称

- 对象 `id`：1..=128 字符，ASCII 字母/数字/`.`/`_`/`-`，不以 `.` 开头或结尾，不含 `..`。
- 字段/类型成员 `id`、`name`、`aliases` 同字符集且不含 `#`、`:`、空白，1..=128 字符。
- 身份引用必须带 kind 前缀：

```text
entity:sales.order
aggregate:sales.order
view:sales.order.form
extension:acme.esg
binding:prod.pg.sales_order
type:common.Money
policy:finance.read_credit_limit
```

- 字段引用：`<kind>:<owner-id>#<field-id>`，例如
  `entity:sales.order#id`、`extension:acme.esg#eco_level`。
- `name` 省略时默认等于字段 `id`；同一 Entity/View/Extension 内 `id`/`name`/`aliases`
  归一化后不得冲突。
- 多语言标签 `labels`（Entity/字段/View/Extension/字典/字典项均支持）为
  `locale -> text` mapping：locale 非空且仅含 ASCII 字母/数字/`-`/`_`，大小写不敏感
  不得重复；text 去空白后非空；非法报 `semantic_label`。查找按确定性回退：精确 locale
  （大小写不敏感）→ 基础语言匹配 → 显式 `label` → English locale → 排序后的首个 locale；
  标签只影响展示，不改变稳定 ID。
- 字段全局身份：
  - base 字段：`entity:<id>#<field-id>`
  - 扩展字段：`extension:<ext-id>#<field-id>`
  - 视图字段：`view:<id>#<field-id>`

### 2.2 表达式

`default`、`derived`、Binding 字段 `expr`、Binding `write`、Policy `condition` 必须是
**结构化 IR 对象**（YAML/JSON mapping，顶层包含非空字符串 `op`）：

```yaml
derived:
  op: add
  args:
    - { op: field, ref: "entity:sales.order#subtotal" }
    - { op: field, ref: "entity:sales.order#tax" }
```

- 顶层字符串（raw SQL）、数字、数组、null 一律报错 `semantic_expr`；未知 `op`、
  未知 key、错误参数个数/形状同样报错，严格 fail-closed。
- 支持的标量表达式 op（`args` 为表达式数组，递归校验）：

| op | 形状/约束 | 结果粗类型 |
|---|---|---|
| `literal` | `{op, value}`，value 为 bool/number/string/null | bool/数值/文本 |
| `field` | `{op, ref: "<kind>:<owner>#<field>"}`，必须解析到作用域内字段 | 字段类型粗分类 |
| `add/sub/mul/div/mod` | `args` 恰 2 个数值表达式 | 数值 |
| `concat` | `args` 恰 2 个非布尔标量 | 文本 |
| `eq/ne/lt/le/gt/ge` | `args` 恰 2 个非 collection 表达式 | 布尔 |
| `and/or` | `args` >=2 个布尔表达式 | 布尔 |
| `not` | `args` 恰 1 个布尔表达式 | 布尔 |
| `upper/lower` | `args` 恰 1 个非布尔标量 | 文本 |
| `abs` | `args` 恰 1 个数值表达式 | 数值 |
| `coalesce` | `args` >=1 个同类型非 collection 表达式（`null`/unknown 可混合） | 推断类型 |
| `cast` | `{op, args: [expr], type: "<逻辑类型>"}`，显式目标类型（类型名仅安全字符/空格/括号/逗号） | 按目标类型粗分类 |
| `json_get` | `{op, args: [document_expr, {op: literal, value: "<json path>"}]}`；路径按 IR `parse_json_path` 支持标识符、数组下标 `.0`/`[0]`、带引号 key（`["display name"]`/`['a.b']`，JSON 转义/`\uXXXX`）及可选 `$` 前缀（1..=512 字符、<=32 段） | unknown（写入非布尔字段需显式 `cast`） |
| `member` | `{op, args: [field_expr|member_expr], member: "<member>[.<member>...]"}`；字段类型必须是已声明 `form: struct` 的 Type，支持嵌套/点分成员链，最终成员必须为标量；全部成员必须存在且类型声明可解析 | 按最终成员声明类型粗分类 |
| `count` | `{op, input: {op: collection, ref: "<collection>"}}`，仅 view 字段（target 为 aggregate）；lowering 展开为关联 aggregate member 的 correlated `std.collection_count` | 数值 |
| `sum/avg` | `{op, input: {op: collection, ref: "<collection>"}, field: {op: field, ref: "<member>#<field>"}, distinct?: bool}`；成员字段必须为数值或 unknown；lowering 为 `std.collection_aggregate` | 数值 |
| `min/max` | 同上；成员字段必须为数值/文本/unknown | 沿用成员字段粗分类 |
| `count_distinct` | `{op, input: {op: collection, ref: "<collection>"}, field: {op: field, ref: "<member>#<field>"}}`；不允许额外 `distinct` 键，隐含去重计数 | 数值 |
| `collection` | `{op, ref: "<collection>"}`，仅 aggregate 目标 view 的字段内作为 collection aggregate 的 `input` | collection |

- 表达式字段引用作用域：Entity 字段只能引用本 Entity（含绑定到本 Entity 的扩展）
  字段；View 字段引用目标 root Entity / 本 View 字段/扩展；Extension 字段引用其目标
  作用域；Binding 字段 `expr` 引用目标 Entity 作用域；Policy `condition` 引用资源
  作用域并必须为布尔表达式。跨作用域、未知字段/extension/view 或 collection 均报错。
- 类型检查为粗粒度（bool/数值/文本/other/unknown）：布尔运算仅接受布尔；算术/abs
  仅接受数值或未知自定义类型；字段赋值必须兼容字段声明类型；`cast` 必须显式声明。
- 派生字段与 Binding `expr` 之间的字段引用图做环检测；自引用/循环引用硬错误
  `semantic_expr`。
- Binding `write` 使用独立写计划形状：`{op: update, relation: "<relation>",
  keys: ["<key>", ...]}`（`relation` 非空、`keys` 非空字符串数组）。
- 不允许 raw SQL 字符串在 lowering/emit 中原样回放。

### 2.3 YAML 注意

flow mapping 中的类型字符串如 `decimal(18,2)` / `enum(a, b)` 含逗号时必须加引号：

```yaml
- { id: price, type: "decimal(18,2)", nullable: false }
```

### 2.4 JSON Schema 与自动化对齐门禁

- `dendro_semantic::schema` 生成 JSON Schema（draft 2020-12）：
  - `declaration_json_schema()`：envelope（`apiVersion` const、`kind` 枚举含
    `extension_table`/`ExtensionPackage`/`DictionaryBO`/`ApprovalFlow` 等别名、`id`）
    与 14 个文档 kind 分支
    (`Entity/Aggregate/View/Extension/Binding/Policy/Type/Dictionary/ExtensionTable/Rule/Action/StateMachine/SearchIndex/Package`)，
    所有 body 严格 `additionalProperties: false`，属性集合包含 serde 的
    `rename`/`alias`/snake 别名；
  - `snapshot_json_schema()`：编译快照顶层信封与 `entities/aggregates/views/extensions/
    bindings/policies/types/dictionaries/packages/extension_tables/rules/actions/
    state_machines/search_indexes/provenance` 结构；
  - 结构化验证仅负责声明 envelope/对象形状/类型/必填/未知字段；表达式与
    write-plan 的语义域（op/引用/类型/环/raw SQL 拒绝）仍由语义表达式编译器执行，
    以保持 `semantic_expr` 等稳定错误码；schema 校验失败统一为
    `semantic_parse`（带 source 与 JSON path）；
- `parse_record` 在 serde 反序列化前对每个 YAML/JSON 文档执行
  `declaration_json_schema` 校验（fail-closed），随后 serde 仍保留
  `deny_unknown_fields` 与语义编译校验；
- 自动对齐漂移测试读取 `dendro-semantic/src/declaration.rs` 中全部 `Raw*` 结构体
  字段（含 `#[serde(rename/alias)]`）与 `$defs` 各文档/嵌套定义的 properties 集合
  精确比对；新增或重命名声明字段而不更新 schema 会导致测试失败；全部合法声明
  fixture 与非法结构负面示例均有 schema 回归测试；
- CLI：`dendro-semantic schema --json-schema [--snapshot]` 输出声明或快照 JSON
  Schema；`--snapshot` 不可脱离 `--json-schema` 单独使用。

## 3. `Entity`

```yaml
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
label: Sales Order                 # 可选
labels: { en: Sales Order, zh-CN: 销售订单 }  # 可选多语言标签
versioning: latest                 # latest|pinned|inherit，默认 latest
extensible:                        # 可选，默认全 false
  fields: true
  fieldPolicies: false             # 是否允许扩展声明自有字段的 deny 策略
  indexHints: false
  members: false
keys:                              # 可选
  - { fields: [id], primary: true }
fields:                            # 必填且非空
  - id: id                         # 必填稳定字段 ID
    name: order_id                 # 可选暴露名，默认 id
    labels: { en: Order ID, zh-CN: 单据号 } # 可选多语言字段标签
    aliases: [order_id]            # 可选旧名
    type: uuid                     # 必填逻辑类型字符串（含 dictionary:<id>）
    nullable: false                # 默认 true
    writable: false                # 默认 false
    sensitive: false               # 默认 false
    unique: false                  # 默认 false
    default: { op: literal, value: 1 }        # 可选
    derived: { op: upper, args: [{ op: field, ref: "entity:sales.order#order_no" }] } # 可选；与 writable/binding 互斥
    binding: binding:prod.pg.sales_order      # 可选；必须指向覆盖本字段的 Binding
    constraints:                   # 可选，见 §9.6
      - { kind: enum, values: [draft, confirmed] }
    indexHints:                    # 可选（也接受 index_hints）
      - { id: ix_orders_order_no, fields: [order_no], unique: false }
    annotations: { acme.esg: note }
crossFieldConstraints:             # 可选，见 §9.6（接受 cross_field_constraints alias）
  - id: confirmed_requires_amount
    code: confirmed_amount_required
    message: confirmed orders require positive amount
    condition: { op: literal, value: true }
```

校验规则：

- `fields` 非空；字段 `id`/`name`/`aliases` 冲突报错；
- `keys.fields` 必须解析到本 Entity 字段；空 key 报错；
- `derived` 与 `writable: true`、`derived` 与 `binding` 互斥；
- `binding` 若出现必须以 `binding:` 前缀引用存在且覆盖该字段的 Binding；
- `versioning: inherit` 仅允许 owned Aggregate member Entity；Aggregate root 不得为
  `inherit`；独立 Entity 只能 `latest` 或 `pinned`；
- `extensible` capability 决定允许 Extension 追加什么（fields / fieldPolicies /
  indexHints / members）；
- 字段 `labels` 与 `constraints` 的校验见 §9.6；`dictionary:<id>` 类型必须引用已声明
  的 `Dictionary`，否则报 `semantic_type`。

## 4. `Aggregate`

```yaml
apiVersion: dendro.semantic/v1
kind: Aggregate
id: sales.order
label: Sales Order Aggregate       # 可选
root: entity:sales.order           # 必填，必须指向 Entity
extensible:                        # 可选
  members: true
deletePolicy: cascade              # cascade（默认）|restrict|soft_delete
softDeleteField: is_deleted        # soft_delete 必填；root Entity 可写字段
softDeleteValue: true              # 可选；默认 true，非 null 标量
members:                           # 可选；仅 owned 成员
  - entity: entity:sales.order_line
    role: child                    # child|extension|detail，默认 child
    parent: entity:sales.order     # 可选，默认 root；必须是 root 或同聚合成员
    ownership: owned               # 可选；只允许 owned
    collection: lines              # 必填，聚合内唯一
    cardinality: many              # one|many，默认 many
    versioning: inherit            # 必须 inherit
    deletePolicy: cascade          # cascade（默认）|restrict|soft_delete
    softDeleteField: line_deleted  # soft_delete 必填；member Entity 可写字段
    softDeleteValue: true          # 可选；默认 true
    join:
      member_fields: [entity:sales.order_line#order_id]
      parent_fields: [entity:sales.order#id]
```

校验规则：

- 每个 Aggregate 恰好一个 root；root 必须解析到 Entity；
- root Entity 不能 `inherit`；
- member Entity 必须存在、不等于 root、声明 `versioning: inherit`；
- member 必须 `ownership: owned`；每个 owned Entity 最多属于一个 Aggregate；
- `parent` 关系无环，父必须是 root 或同 Aggregate member；
- `collection` 非空且聚合内唯一；
- `join.member_fields` / `join.parent_fields` 非空、长度相同，字段引用必须指向
  对应 Entity（含扩展字段）的真实字段；
- **不存在独立 `AggregateRoot` 对象/ID/kind**；root 只是 `Aggregate.root` 的角色；
- 跨聚合引用/关联不属于 Aggregate，不得声明 `inherit`。
- `deletePolicy` 与成员 `deletePolicy` 取值为 `cascade|restrict|soft_delete`（别名
  `delete_policy`/`softDeleteField`/`soft_delete_field` 等 YAML alias 同步支持）；
  `soft_delete` 必须在同层声明非空 `softDeleteField`（`softDeleteValue` 必须是非 null
  标量，默认 `true`），字段必须存在于目标 Entity 且 `writable: true`、非 derived；
  非 `soft_delete` 策略不得携带 `softDeleteField/softDeleteValue`；成员
  `soft_delete` 要求 Aggregate 也为 `soft_delete`；非法组合报 `semantic_aggregate`。

## 5. `View`

```yaml
apiVersion: dendro.semantic/v1
kind: View
id: sales.order.form
label: Sales Order Form            # 可选
target: aggregate:sales.order      # 必填：entity:... 或 aggregate:...
select:                            # 可选
  - "*"
  - "lines.*"
  - field: "extension:acme.esg#eco_level"
    as: eco_level
exclude:                           # 可选
  - "lines.qty"
fields:                            # 可选；仅只读派生字段
  - id: line_count
    type: integer
    nullable: false
    writable: false                # 必须 false
    derived: { op: count, input: { op: collection, ref: lines } }
persistence: inline                # inline|runtime-cte，默认 inline
extensible:                        # 可选
  fields: false
```

校验规则：

- `select` 支持 `*`、`<collection>.*`、`<collection>.<field>`、typed field ref/裸字段名；
  collection 必须存在于 Aggregate 目标；显式字段必须能解析；
  - `<collection>.*` 展开成员实体的纯物理字段（`kind: collection`，绑定到以
    `collection:<hop-collection>` 标识的 LEFT JOIN 计划链）；`as: <prefix>` 时输出名
    为 `<prefix>_<field>`，否则为字段暴露名；
  - `<collection>.<field>` 选择单个成员字段，`as` 直接设置输出名；
  - 嵌套 member collection（parent 为另一 owned member）按 root→祖先→目标 member
    展开多跳 join chain（`ResolvedColumnJoin.parent` 指向前一跳）；多个 collection
    同时选择时生成确定性 LEFT JOIN 链（交叉集合查询行展开），join ON 使用全部
    parent/member join 列对；
  - 展开后输出名（含 root/view/其他 collection）冲突时编译与解析均 fail-closed，
    需用 `as` 或 `exclude` 解决；
- `exclude` 同路径规则；支持 `<collection>.<field>` 与 `<collection>.*` 移除展开字段；
- View 自有 `fields` 必须 `derived`、`writable: false`、无 `binding`；名称不得与目标
  Entity 字段冲突；
- View 不生成物理 SQL VIEW/物化表；`persistence` 只是查询展开策略提示。

## 6. `Extension`

```yaml
apiVersion: dendro.semantic/v1
kind: Extension
id: acme.esg
version: "1.0.0"                   # 可选字符串
namespace: acme                    # 可选
owner: ACME Industry Team          # 可选
lifecycle: active                  # 可选：active（默认）| deprecated | tombstoned
target: entity:sales.order         # entity:...|view:...|aggregate:...
fields:                            # target 为 entity/view
  - id: eco_level
    type: string(1)
    nullable: true
    writable: false
    sensitive: false
    lifecycle: deprecated          # 可选：active（默认）|deprecated|tombstoned
    reason: use eco_rating         # 非 active 时可选的说明
    indexHints:
      - id: ix_sales_order_eco_level
        fields: [entity:sales.order#eco_level]
        unique: false
  - id: legacy_code
    type: string(16)
    nullable: true
    writable: false
    lifecycle: tombstoned
    replacedBy: eco_level          # 可选：必须引用本 Extension 已声明字段
    reason: legacy layout retired
fieldGroups:                       # 可选：字段组（extension 字段的逻辑分组）
  - id: eco
    fields: [eco_level]
expose:                            # 仅 target 为 view
  - { field: "entity:sales.order#order_no", alias: order_code }
members:                           # 仅 target 为 aggregate
  - entity: entity:acme.esg.order_esg
    role: extension
    parent: entity:sales.order
    ownership: owned
    collection: esg
    cardinality: one
    versioning: inherit
    join:
      member_fields: [entity:acme.esg.order_esg#order_id]
      parent_fields: [entity:sales.order#id]
policies:                          # 可选；仅 target 为 entity/view/aggregate 且开启 extensible.fieldPolicies
  - id: acme.esg.deny_eco_read     # 全局唯一 Policy ID
    fields: [extension:acme.esg#eco_level]  # 或裸字段名；只能引用本 Extension 自有字段
    actions: [read]
    effect: deny                   # 扩展内嵌策略必须是 deny（不能放宽 base 策略）
    roles: [analyst]
    condition:                     # 可选结构化布尔 IR，作用域为目标资源
      op: eq
      args:
        - { op: field, ref: "entity:sales.order#state" }
        - { op: literal, value: "draft" }
```

规则：

- 只能追加，不能修改/删除 base 字段、键、root、既有成员、已有视图字段或 base 策略；
- Entity target：需 `entity.extensible.fields`；`indexHints` 需
  `entity.extensible.indexHints`；`policies` 需
  `entity.extensible.fieldPolicies`；不允许 `expose`/`members`；
- View target：需 `view.extensible.fields`；扩展字段必须 `derived`、只读、无 binding；
  `expose` 只追加暴露/别名；`policies` 需 `view.extensible.fieldPolicies`；
- Aggregate target：需 `aggregate.extensible.members`；只能追加新的 owned member，
  member Entity 必须已存在且声明 `inherit`；`policies` 需
  `aggregate.extensible.fieldPolicies`；不允许 fields/expose；
- 扩展字段 ID 在 Extension 内唯一；同目标字段暴露名冲突硬错误；不做优先级覆盖；
- 扩展字段全局身份 `extension:<ext-id>#<field-id>`；字段 ID 生命周期内不得复用；
- 生命周期与 tombstone：`lifecycle` 默认 `active`；`deprecated` 仍可解析/查询但
  `ResolvedSemanticColumn.deprecated=true`，lowering 在 `std.scan` 记录
  `semantic.field.{i}.deprecated=true`；`tombstoned` 字段从编译后快照的活动
  `ExtensionDef.fields` 中移除并保留 `field_lifecycle` tombstone provenance
  （`replacedBy`/`reason`），当前快照不再解析/投影该字段；扩展级 `lifecycle:
  tombstoned` 同样清空其活动 fields/expose/members/fieldGroups 且不再发布其内嵌
  policies（历史 pinned 快照仍按当时快照解释旧数据）；
- `fieldGroups`：字段组仅逻辑分组，id 在 Extension 内唯一，fields 非空且只能引用
  本扩展的活动/已弃用字段（tombstoned 字段 fail-closed），每个字段最多属于一个组；
  编译后用 `ResolvedFieldGroup { extension_id, id, fields }` 出现在
  `ResolvedSemanticRelation.field_groups`，lowering 在 `std.scan` 记录
  `semantic.field_group_len`/`semantic.field_group.{i}.{extension_id,id,field_len,
  field.{j}}` provenance；
- 生命周期兼容性：扩展/字段标记 `deprecated` 为 compatible 事件
  （`extension_deprecated`/`extension_field_deprecated`），`tombstoned` 为 breaking
  事件（`extension_tombstoned`/`extension_field_tombstoned`，要求显式迁移），
  tombstoned 扩展不可直接 reactivate（`extension_lifecycle_changed` breaking）；
  字段组删除/变更 `extension_field_group_removed|changed` breaking，新增
  `extension_field_group_added` compatible；
- `lifecycle`/`reason`/`replacedBy` 仅允许在 Extension 字段上声明；非法生命周期值、
  active 字段携带 reason/replacedBy、自替换或 replacedBy 指向未声明字段均
  `semantic_extension` fail-closed；
- Extension 不能创建/修改物理表，不自动执行 DDL；
- `policies` 内嵌策略：`id` 全局唯一（与顶层 Policy 及其他扩展冲突即报错）；`resource`
  锁定为 Extension.target；`fields` 非空且只能解析到本 Extension 自身字段（编译后规范化为
  `extension:<ext-id>#<field-id>`）；`effect` 必须为 `deny`；`condition` 为可选结构化
  布尔表达式；`extension_id` 记录在编译快照 PolicyDef 上作为归属 provenance。扩展策略
  绝不修改/放宽 base Policy；实际字段权限与行过滤下推复用统一 Policy 执行/下推路径
  （见 §10.4/§10.10），tombstoned Extension 的内嵌策略不进入活动快照。

## 7. `Binding`

```yaml
apiVersion: dendro.semantic/v1
kind: Binding
id: prod.pg.sales_order
target: entity:sales.order         # 必填 entity: 引用
scope:                             # 可选
  dialect: pg                      # pg|postgres|postgresql|mysql|sqlite|duckdb|any/省略
  deployment: prod                 # 可选
  tenant: tenant-a                 # 可选
relation: public.orders            # 必填物理 relation（可 schema.table）
joins:                             # 可选；可复用的物理扩展表 join 计划
  - id: esg                       # Binding 内唯一 join id
    relation: public.order_esg    # 被 join 的物理 relation
    kind: left                    # left（默认）| inner
    on:                           # 非空；parent relation（默认 base）与 joined relation 物理列等值
      - { left: id, right: order_id }
      - { left: tenant_id, right: tenant_id }
  - id: metrics                   # 多跳 join：parent 指向前序 join
    parent: esg
    relation: public.order_metrics
    kind: inner
    on:
      - { left: metric_id, right: id }
      - { left: tenant_id, right: tenant_id }
fields:                            # 每个非 derived 字段必须被覆盖
  id: id
  order_no: { column: order_number }
  eco_level: { join: esg, column: eco_level }          # joined relation 列
  eco_score: { join: esg, column: payload, jsonPath: metrics.score } # joined 列内 JSON 路径
  extmap_field: { column: extmap, jsonPath: 'eco["display.name"]' } # 复杂 JSON key 路径
  address:                         # composite struct 多列/嵌套物理展开
    members:
      street: street_col
      geo:
        members:
          lat: geo_lat_col
          lng: geo_lng_col
fieldGroups:                       # 可选；组级映射（与 fields 互斥同字段）
  - extension: acme.esg            # 必填 Extension ID（alias extensionId/extension_id）
    group: extmap_group            # 必填 Extension fieldGroups[].id（alias groupId/group_id）
    column: extmap                 # 共享物理列模式必填
    jsonPath: esg                  # 可选组级基路径
    fields:                        # 必填；必须完整覆盖组内非 derived 成员
      eco_level: eco               # 简写 = 相对 JSON path
      carbon_score: { jsonPath: metrics.carbon } # 完整路径 esg.metrics.carbon
  - extension: acme.esg
    group: table_group
    join: esg                      # 扩展表列模式：无 column，必须指定 join
    fields:
      esg_order_id: order_id       # 简写 = joined relation 直接物理列
      esg_note: { column: note }
write:                             # 可选；存在 writable 字段时必填
  steps:                           # 单步简写 { op, relation?, keys, ... } 仍兼容
    - op: upsert                   # insert|update|delete|upsert|merge
      relation: public.orders      # 省略默认 binding.relation；或 join relation
      keys: [id]                   # update/delete/upsert/merge 必填
      conflictKeys: [id]           # 可写 conflict/conflict_keys/conflictKeys；upsert/merge 默认 keys
      assignments: [order_no]      # 可选写字段 allowlist
    - op: merge
      relation: public.order_esg   # 必须是 base relation 或 joins.*.relation
      keys: [id]
      assignments: [eco_level]
annotations: {}                    # 可选
```

规则：

- Binding 是唯一允许引用物理 relation/column 的声明位置；
- `target` 必须是 `entity:`；扩展字段通过目标 Entity 的 Binding 字段映射覆盖；
- `fields` key 可为字段 id/name/alias，编译后规范化为稳定字段 id；
- 每个映射字段必须有值来源：纯 `column`、`expr`、`column` + `jsonPath`，或
  `join` + `column`（可叠加 `jsonPath`）之一；`jsonPath` 必须伴随 `column` 且不能与
  `expr` 组合；`join` 必须指向本 Binding 的 `joins[].id`、必须伴随 `column`、不能
  与 `expr` 组合；不能映射 `derived` 字段；
- `fieldGroups`（组级 Binding/extmap 映射，详见 §10.20）：
  - `extension` 必须指向已存在且 target 与 Binding target 一致的 Extension，
    `group` 必须是该 Extension 声明的 `fieldGroups[].id`；同一 `(extension, group)`
    在一个 Binding 内不得重复映射；
  - 共享物理列模式（提供 `column`，可附组级 `jsonPath` 基路径与可选 `join`）：
    每个成员提供相对 JSON path（简写字符串或 `{jsonPath}`），必须为非空且不以 `$`
    开头；编译经 IR `combine_json_paths` 规范化为完整 `jsonPath`，物理列取组
    `column`，`join` 取组 `join`；
  - 扩展表列模式（省略 `column`，必须提供 `join`，且不得提供组/成员 `jsonPath`）：
    每个成员提供 joined relation 直接物理列（简写字符串或 `{column}`）；
  - 成员必须完整覆盖组内全部非 derived 字段且只能引用该 Extension/组内字段；未知
    Extension/组/成员、缺失成员、derived 成员映射、模式混用（共享列模式成员带
    `column` / 表列模式成员带 `jsonPath`）、空 JSON path、非法 join 引用均
    `semantic_binding` fail-closed；
  - 同一字段不得同时出现在 `fields` 与 `fieldGroups` 或被多个组映射（冲突报
    `semantic_binding`）；编译将组映射展开为与 per-field 完全等价的
    `BindingFieldDef`（`BindingDef.fields`），同时保留 `BindingDef.field_groups:
    BindingFieldGroupDef[]` 元数据；
  - 解析结果在每个 `ResolvedSemanticColumn` 上保留
    `field_group_id`/`field_group_extension_id` provenance，并在
    `ResolvedSemanticRelation.field_groups` 中暴露 `binding_id/column/json_path/join`；
    lowering 在 `std.scan` 写入 `semantic.field.{i}.field_group_id/
    field_group_extension_id` 与 `semantic.field_group.{i}.{binding_id,column,
    json_path,join_id}` provenance；
  - 写入计划仅支持直接物理列（扩展表列模式可写入）；共享 JSON 列映射写入在
    lowering 中显式 fail-closed（`expression/json/member mapping`），不生成 raw SQL
    或隐式 JSON 更新；索引 hint 仅将无 JSON path 的直接物理列视为可重写下推子集，
    JSON path 字段以 issue fail-closed；字段策略/脱敏与 per-field 映射一致，mask
    作用于提取后的字段值而非原始 JSON 文档；
- 复合 struct 字段额外支持递归 `members` 映射：`members` 仅可用于已声明 `form:
  struct` 的字段/成员，必须完整覆盖 Type 的全部成员（未知/缺失成员报
  `semantic_binding`），与同层 `column/expr/jsonPath/join` 互斥；叶子成员可用纯列/
  `column + jsonPath`/join 绑定，嵌套 struct 成员可递归 `members` 或绑定到单列 JSON
  对象；成员内不允许 `expr`（显式 fail-closed）；解析结果写入
  `ResolvedSemanticColumn.members: ResolvedCompositeMember[]`（递归记录成员
  field_id/type/physical_column/json_path/join），多列成员直接选择对应物理列，无额外
  JSON 猜测；
- `joins`（结构化关系计划）：
  - `id` 用 `validate_identifier` 规则且在 Binding 内唯一；可选 `parent`（别名
    `from`）默认 null 表示从 base relation join，否则引用同 Binding 的前序 join id
    构成多跳链；`relation` 非空且只在此处引用物理对象；`kind` 默认 `left`，仅允许
    `left|inner`；
  - `on` 非空且每项 `left`/`right` 非空；同一 `(left,right)` 不得重复；`left` 是
    parent relation（parent 为空时 base，否则父 join）的物理列，`right` 是被 join
    relation 的物理列；
  - `parent` 必须存在、不能自引用且不得形成环（`unknown parent join` / `parent cycle`
    编译时报 `semantic_binding` fail-closed）；
  - 绑定字段引用 join 后，`column` 是 joined relation 的列；未被子字段/派生表达式/
    collection parent 使用的 join 计划不会出现在生成 SQL 中；引用 child join 时
    lowering 自动沿 `parent` 补齐全部祖先 join；
  - lowering 将所需 join 计划按确定性拓扑序（父先于子、同层按 join id）懒加载为
    `std.scan(joined relation)` + ON 比较/AND 逻辑 + `std.join(kind)`：无 parent 的
    left 列以 base scan prefix 限定，有 parent 的 left 列以父 join alias 限定；同一
    join 被多个字段共享只展开一次，生成 alias 避开已有 qualifier，并把 base scan 的
    使用替换为 join 结果以保持 SSA dominance；emitter 生成标准 JOIN 链；
  - 缺 join 定义、空/重复 on、未知 kind、非法 parent 或与 expr 冲突均报
    `semantic_binding`；解析阶段对手工构造的缺失/非法 join 元数据 fail-closed；
- `jsonPath` 使用 IR `parse_json_path` 的结构化语法（1..=512 字符、最多 32 段）：
  支持标识符路径 `account.tier`、旧式数字下标 `items.0.code`、`items[0]`、带引号 key
  `meta["display name"]` / `meta['a.b']`（JSON 风格转义与 `\uXXXX`）及可选 `$`
  前缀；拒绝空段/非法转义/未闭合引号；emitter 按方言安全转义（PG 数组路径逐段转义，
  MySQL/SQLite/DuckDB 对特殊 key 输出 quoted member）；
- 每个非 `derived` 字段（base + 目标 entity 上的 extension fields）必须在每个有效
  Binding 中有值来源；
- 任何映射字段 `writable: true` 时 Binding 必须有结构化 `write` 对象；`write` 可为
  单步简写或 `{ steps: [...] }`（1..=32 步、按声明顺序执行）；每步 op 为
  `insert|update|delete|upsert|merge`，`relation` 省略默认 `binding.relation`，否则
  必须是 `binding.relation` 或 `joins.*.relation`；`update/delete/upsert/merge`
  要求非空 `keys`，`insert` 不允许 `keys`/conflict，`delete` 不允许
  `assignments`，`upsert/merge` 的 `conflict_keys` 默认等于 `keys` 且必须为 `keys`
  子集，`update/upsert/merge` 的 `assignments` 不能包含 key/conflict 字段；所有
  key/conflict/assignment 字段必须解析为实体字段并具有指向该 step 目标 relation 的
  直接物理列映射（`expr`/`jsonPath`/`members` 或映射到其他 relation 均
  `semantic_binding` fail-closed）；`insert/upsert/merge` 的 key/conflict 字段必须
  writable，`update/delete` 的 key 字段可只读；
- 同一 target + scope `(dialect, deployment, tenant)` 不能重复定义；
- 运行时 binding scope 解析：`SemanticScopeContext { dialect, deployment?, tenant? }` 经
  `BindingScope::matches_scope` 匹配（绑定声明的 dialect/deployment/tenant 约束必须被
  运行时 scope 满足；未提供的 deployment/tenant 不会匹配声明了该维度的绑定），按约束数
  `specificity` 选择最高者；同最高 specificity 多候选以 `ambiguous semantic bindings`
  fail-closed；无候选 fail-closed（仅无 deployment/tenant 约束的 dialect/wildcard
  binding 可作为更低 specificity 回退）；
- `SemanticCatalogSnapshot::{binding_for_entity_in_scope, resolve_relation_in_scope,
  resolve_relation_in_scope_with_policy_snapshot}` 与
  `SemanticProvider::resolve_relation_in_scope` 贯穿 Entity/View/collection/member
  binding 解析；`ResolvedSemanticRelation.binding_scope` 记录命中的 BindingScope，
  lowering 在 `std.scan` 写入 `semantic.binding_scope.{dialect,deployment,tenant}`
  provenance；索引 hint provider 解析同样按 scope 选择绑定；
- 查询上下文通过 `RewriteContext::with_scope(&SemanticScopeContext)` 注入运行时 scope，
  `parse_to_ssa`/`parse_oql_to_ssa` 的语义回退/索引选择均使用该 scope；若 scope.dialect
  与 output_dialect 不一致则 `does not match output dialect` fail-closed；物理表命中
  仍优先且不依赖 semantic scope；测试见 `tests/binding_scope_resolution.rs` 与
  `spec/binding-scope.allium`。
- 当前 lowering 支持 physical column 映射、`column + jsonPath` 标量提取以及标量
  `expr` 展开（算术/比较/逻辑/字符串函数/coalesce/cast/json_get/member/嵌套派生
  引用）为 `dendro-ir` 标准表达式 op；`member` 与 `json_get` 合并为一次 JSON 路径
  提取，`std.json_get` 按目标方言发射
  PG `CAST(... AS jsonb) #>> '{a,b}'`、SQLite `json_extract(..., '$.a.b')`、
  MySQL `JSON_UNQUOTE(JSON_EXTRACT(..., '$.a.b'))`、
  DuckDB `json_extract_string(..., '$.a.b')`；View 的 `count/collection` 聚合已展开为
  标准 `std.collection_count`（见 §5/§10.2），member 缺 binding、join 字段非物理列、
  嵌套 parent 缺失/成环等不支持形态显式 fail-closed；
- `relation` 可含 schema（`schema.table`），emit 时按目标方言拆分引用。

## 8. `Policy`

```yaml
apiVersion: dendro.semantic/v1
kind: Policy
id: finance.read_credit_limit
resource: entity:sales.order       # entity:|view:|aggregate: 且必须存在
fields: [entity:sales.order#credit_limit]
actions: [read]
effect: allow                      # allow|deny，默认 allow
roles: [finance.reader]
condition:                       # 可选结构化布尔 IR
  op: gt
  args:
    - { op: field, ref: "entity:sales.order#credit_limit" }
    - { op: literal, value: 0 }
mask:                            # 可选：read 输出脱敏规则
  kind: redact                   # redact | partial
  replacement: "***"             # 可选，1..=64 字符
lane: semantic_filter            # 可选：semantic_filter（默认）| native_rls
```

规则：

- `resource` 类型前缀合法且对象存在；
- `actions` 或 `fields` 至少一个非空；
- `condition` 必须是结构化布尔表达式对象，引用必须在资源作用域内解析且粗类型为 bool；
- 每个声明按当前快照在 lowering/binder 阶段求值：
  - `actions` 为空表示适用于所有动作；非空时仅包含 `read`（不区分大小写）的策略参与
    查询（lowering 动作固定为 `read`）；`roles` 为空表示公开策略，非空时需与运行时
    `SemanticAccessContext.roles` 任一角色匹配（不区分大小写）；
  - 应用策略（`fields` 非空，或 `fields` 为空且 `condition` 为空）控制字段可见性：
    `effect: deny` 命中字段即拒绝（deny 优先于 allow），无匹配 deny 时非敏感字段默认可读；
    `sensitive: true` 字段默认拒绝，必须存在匹配的 `effect: allow` 字段策略才可读；
  - `condition` 非空且适用的策略作为行过滤下推：`allow` 策略要求 `WHERE condition`，
    `deny` 策略追加 `WHERE NOT(condition)`，多个过滤条件 AND 组合；`condition` 引用
    受保护字段时不额外受字段可见性限制（仅用于下推谓词）；字段策略附带 condition
    时同样贡献行过滤（保守收紧）；
  - 查询引用被拒绝字段（含 derived 表达式间接引用/别名引用）立即失败关闭并报告
    policy id；Policy 保护或含敏感字段的 semantic scan 上使用 `SELECT *` wildcard
    显式拒绝，不猜测投影安全；未提供 access context 时按空角色集合求值（公开策略
    生效，带角色策略不生效，sensitive 字段仍默认拒绝）；
  - 行过滤条件以标准 IR 表达式（`std.field`/`std.compare`/`std.logic`/`std.not`）
    注入底层 `std.filter`，兼容扩展表 join/JSON path/派生字段映射；emitter 输出
    普通 `WHERE` 谓词；
- `mask`（字段脱敏，可选）要求 `fields` 非空、`effect: allow`，且 `actions` 为空或包含
  `read`；`redact` 只接受可选 `replacement`（不得设置 `keep_prefix`/`keep_suffix`），
  `partial` 要求 `keep_prefix` 或 `keep_suffix` 至少一个 > 0；`replacement` 若提供必须为
  1..=64 字符。默认替换值分别为 `"***"` / `"*"`。运行时按最低 policy id 确定性解析
  匹配的 read mask；`NULL` 保持 `NULL`，长度不超过 `keep_prefix + keep_suffix` 的值
  退化为 replacement；`apply_read_masks` 与 BO View draft/committed 读取返回
  `FieldMaskApplication { field_id, policy_id, kind }` provenance；SQL 投影 lowering
  只重写投影输出表达式（WHERE/过滤谓词与 DML `semantic.dml_projection` 不脱敏），
  发射 `SUBSTR`/`LENGTH`/`CONCAT`（SQLite 用 `||`）并记录
  `semantic.mask_len`/`semantic.mask.i.{field_id,policy_id,kind}` 属性；
- `lane`（可选）为空或 `semantic_filter` 表示语义过滤下推（默认）；`native_rls` 要求
  存在行 `condition`，编译为 `PolicyDef.lane = RlsLane::NativeRls`。IR
  `rls_lane_matrix()` 声明仅 PostgreSQL 具备 `native_row_security`，全部方言支持
  `semantic_filter` 且默认 `semantic_filter`；`resolve_rls_lane(dialect, requested,
  native_attested)` 对非 PG 的 native 请求以不支持失败关闭，对 PG native 请求要求
  显式 native 强制 attestation 否则失败关闭。显式 attestation 为
  `NativeRlsAttestation { dialect, policies, relations?, provenance? }`，通过
  `RewriteContext::with_native_rls_attestation` 注入；`policies` 必须非空并逐项命名
  被 attest 的 policy id，`relations` 为空表示覆盖该方言下已命名 policy 的所有物理
  关系，非空时大小写不敏感精确匹配 `schema.table` / `table`。
  `resolve_policy_rls_lane(dialect, policy, physical_relation, attestation)` 要求：
  非 PG 的 native 请求以 unsupported fail-closed（即使提供 attestation）；PG native
  必须提供 attestation，其 dialect 必须等于输出 dialect，且 policy id 与物理关系均被
  覆盖；`semantic_filter` policy 不受 attestation 影响。parser lowering 对 PG 且已
  attest 的 `native_rls` 行策略不再合成语义 `std.filter`（也不为其 condition 单独
  插入 join），在 `std.scan` 上记录 `semantic.policy.native_rls=true`、`pg.rls.native`、
  `pg.rls.lane`、`pg.rls.policy_len`、`pg.rls.policy.{i}`/`.action`/`.relation`/
  `.enforced` 及 `pg.rls.attestation.*` provenance；DML 的 native write policy 同样
  不合成语义写行过滤，并把 `pg.rls.*` provenance 复制到 `std.insert`/`std.update`/
  `std.delete`。缺少/不匹配/未覆盖 attestation 或非 PG 方言均显式 fail-closed；
  `SemanticDmlExecutor` 在执行前执行同样校验（参考内存执行器仍以语义条件防御性求值）；
- Policy 声明本身不是物理 RLS/GRANT DDL，编译/发布/激活/sync 永不隐式执行 DDL；
  `native_rls` 行策略的物理落地只经 §10.13 的显式 plan/render/execute 投影步骤；
  旧 pinned 快照不能绕过当前策略（provider 仅返回当前快照附加的策略）；
- Extension 内嵌的扩展字段策略（见 §6 `policies`）要求目标开启 `fieldPolicies`、
  只针对本 Extension 字段且 `effect: deny`，不会修改或放宽 base Policy；其运行时
  参与字段拒绝与行过滤，不允许 allow 放宽。

## 9. `Type`

```yaml
apiVersion: dendro.semantic/v1
kind: Type
id: common.Money
form: struct                       # scalar|struct|enum，默认 scalar
fields:                            # struct 必须非空
  - { id: amount, type: "decimal(18,2)", nullable: false }
  - { id: currency, type: string(3), nullable: false }
variants: []                       # enum 必须非空
```

- `form` 默认 `scalar`；`struct` 需非空 `fields` 且成员 id 唯一；`enum` 需非空
  `variants` 且唯一；成员类型非空；
- 仅 `struct` 可声明 `fields`，仅 `enum` 可声明 `variants`，`scalar` 两者均不可声明；
- 字段 `type` 必须是内置逻辑类型（`boolean/integer/decimal(p,s)/string(n)/text/uuid/
  date/time/timestamp/json/.../enum(...)`，参数形式严格校验）、已声明 Type ID、
  `type:<id>` 显式引用，或 `dictionary:<id>` 字典引用（见 §9.6）；未知类型名/未知
  字典报错 `semantic_type`；
- Type 成员之间的引用必须解析且不得形成环（循环引用报 `semantic_type`）；
- 复合 Type 字段的物理展开由 Binding 负责：可绑定 JSON 列、`column + jsonPath`
  子对象、递归 `members` 多列/嵌套映射；通过 `{op: member, args: [...], member:
  "amount" | "geo.lat"}` 或嵌套 `member` 表达式读取成员；lowering 沿
  `ResolvedCompositeMember` 树解析叶子并合并 JSON 路径（如 `addr.geo.lat`）为一次
  提取；成员链最终必须是标量，选择中间 struct 成员、缺失成员、路径中间为标量等均
  `semantic_expr` fail-closed。

## 9.5 业务对象 / 扩展包层（`Package` / `ExtensionTable` / `Rule` / `Action`）

```yaml
apiVersion: dendro.semantic/v1
kind: ExtensionTable
id: acme.esg.audit
label: ESG Audit
fields:
  - { id: order_id, type: integer, nullable: false, writable: false }
  - { id: note, type: string(64), nullable: true, writable: true, sensitive: true }
---
apiVersion: dendro.semantic/v1
kind: Rule
id: acme.esg.rule_eco
target: entity:sales.order
phase: post_write                 # pre_write|post_write|invariant（默认 invariant）
when:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#state" }
    - { op: literal, value: confirmed }
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#eco_level" }
    - { op: literal, value: A }
severity: error
message: confirmed orders need eco level A
actions: [acme.esg.action_flag]
---
apiVersion: dendro.semantic/v1
kind: Action
id: acme.esg.action_flag
target: entity:sales.order
effect: set_field
field: review_flag
value: { op: literal, value: NEED_REVIEW }
---
apiVersion: dendro.semantic/v1
kind: Action
id: acme.esg.action_emit
target: entity:sales.order
effect: emit_event
event: acme.esg.audit
payload:
  order_id: { op: field, ref: "entity:sales.order#id" }
---
apiVersion: dendro.semantic/v1
kind: Action
id: acme.esg.action_calc
target: entity:sales.order
effect: invoke_handler
handler: acme.scoring.calc       # 注入的 ActionHandlerProvider 名称
input:                           # 结构化 SemanticExpr（input/args/arguments alias）
  order_id: { op: field, ref: "entity:sales.order#id" }
  subtotal: { op: field, ref: "entity:sales.order#subtotal" }
---
apiVersion: dendro.semantic/v1
kind: StateMachine                  # alias: ApprovalFlow
id: acme.order_flow
target: entity:sales.order
field: state
initial: draft
states:
  - { name: draft, terminal: false }
  - { name: reviewed, terminal: false }
  - { name: approved, terminal: true }
  - { name: rejected, terminal: true }
transitions:
  - id: submit
    from: draft
    to: reviewed
    guard:
      op: gt
      args:
        - { op: field, ref: "entity:sales.order#amount" }
        - { op: literal, value: 0 }
    actions: [acme.esg.action_emit]
  - id: approve
    from: reviewed
    to: approved
    approval:
      roles: [manager]
      approvalsRequired: 2
      rejectTo: rejected
---
apiVersion: dendro.semantic/v1
kind: Package
id: acme.esg
version: "1.2.0"
namespace: acme
dependencies:
  - { id: core.erp, version: "1.0.0" }
extensions: [acme.esg.fields, acme.esg.view_ext]
views: [acme.esg.order_view]
bindings: [acme.esg.order_binding, acme.esg.audit_binding]
extensionTables: [acme.esg.audit]
rules: [acme.esg.rule_eco]
actions: [acme.esg.action_flag, acme.esg.action_emit]
```

规则：

- `Package`：`version`/`namespace` 可选校验；`dependencies` 必须存在且声明版本与
  目标 package 版本一致（不得自依赖/重复/循环）；`extensions`/`views`/`bindings`/
  `policies`/`types`/`extensionTables`/`rules`/`actions` 引用必须存在、不可重复，
  且任一对象最多归属一个 package（重复归属 `semantic_package` fail-closed）。
- `ExtensionTable`：逻辑扩展表声明（至少一个字段）；字段不可 derived、不可声明
  `binding`；物理映射只能经 `Binding` `target: extension_table:<id>`，且每个表都需
  binding 覆盖其字段；`resolve_extension_table(table, dialect)` 返回字段/物理列/
  provenance，无对应方言 binding 时保留逻辑 schema（physical/binding 为空）。
- `Rule`：`target` 为 entity/aggregate/view；`when` 可选布尔表达式，`condition` 为
  必填布尔表达式（false 触发 violation）；`phase: pre_write|post_write|invariant`
  （默认 invariant；`pre_write`/`invariant` 在写前执行，`post_write`/`invariant` 在
  动作/处理器更新后的记录上执行）；`severity: error|warning|info`（默认 error）；
  `actions` 引用已存在且目标 root 与 rule 兼容的 Action；非法 phase 报
  `semantic_rule`。
- `Action`：`target` 同规则；`effect` 为 `reject { message? }`、`set_field { field,
  value }`、`emit_event { event, payload }` 或 `invoke_handler { handler, input }`；
  `set_field` 仅允许目标实体可写非 derived 字段且 value 类型可赋值；`invoke_handler`
  要求非空无空白 `handler` 名与结构化 `input`（alias `args`/`arguments`）表达式，且
  不得混合 reject/set_field/emit_event 字段，否则 `semantic_action` fail-closed；
  `when` 可选布尔；不接受 raw SQL/核心硬编码业务逻辑；运行时只返回结构化结果。
- `StateMachine` / `ApprovalFlow`：`target` 为 entity/aggregate/view；`field` 必须
  存在于目标 root Entity 且非 derived；`initial` 必须在声明的 `states` 中；state
  `name` 非空且唯一，`terminal` 默认 false；transition `id` 唯一，`from`/`to` 必须
  引用已声明 state，terminal 状态不得有出向 transition，`guard` 为结构化布尔
  `SemanticExpr`，`actions` 引用已存在且目标 root 兼容的 Action；`approval` 声明
  非空唯一 `roles`、`approvalsRequired >= 1`（默认 1）与可选 `rejectTo`（必须引用
  已声明 state）；非法声明 `semantic_state_machine` fail-closed。
- `StateMachineRuntime`：`initialize_record(machine, object, record)` 在缺失/null
  状态字段写入 `initial`，已有非法状态 `semantic_state_invalid`；`transition(...)`
  校验 target 匹配、当前状态为字符串、状态已声明且非 terminal（`semantic_state_terminal`）、
  transition from 与当前状态一致（`semantic_state_transition`）、guard 通过
  （`semantic_state_guard`）；无 approval 时把状态字段更新为 `to` 并追加
  `transition_completed` 审计事件（含 actor/action ids）；有 approval 时创建
  `ApprovalRequest`（status pending）并不改记录，追加 `transition_requested` 审计
  并返回 `PendingApproval`。
- 审批流：`approve(request_id, record, access)` 要求 pending request、当前状态仍等于
  from（`semantic_state_conflict`）、guard 重新通过、调用者角色命中 `required_roles`
  （`semantic_state_approval_denied`）、同一 approver identity（principal 或排序 roles）
  未重复审批（`semantic_state_approval_duplicate`）；阈值未达到时保留记录不变并追加
  `approval_recorded`，达到 `approvalsRequired` 时原子更新状态字段、request 置
  `approved` 并追加 `approval_recorded` + `transition_completed`。`reject(request_id,
  record, access, reason?)` 校验 pending/state/角色后置 `rejected`；若 transition 配置
  `rejectTo` 则状态字段移动到 `rejectTo`，否则记录不变；追加 `transition_rejected`
  审计（含 actor/reason）。`approval_request`/`pending_approvals`/`audit_log` 暴露
  状态；非法/过期/重复操作均 fail-closed。
- 兼容性：新增 state machine/state/transition 为 compatible；删除或修改 state
  machine/state/transition（含 guard/approval 变更）为 breaking 并生成
  `migrate_semantic_object`/retire 迁移步骤。
- `PackageRuntime`：`evaluate(package, object_id, record)` 按 package.rules 顺序求值
  所有 phase，violation 依序执行 actions（`set_field` 更新工作记录，`emit_event` 返回
  payload，`invoke_handler` 调用注入的 `ActionHandlerProvider`，`reject` 或 severity
  error 使 `blocked=true`）；`evaluate_write(package, object_id, record)` 返回
  `PackageWriteEvaluation { package_id, object_id, record, pre_write, post_write?,
  blocked }`：先执行 pre_write+invariant 规则与动作/handler；若 pre 阻塞则跳过
  post_write；否则在动作更新后的记录上执行 post_write+invariant 规则并再次反映
  actions/handler patch；每个 `RuleEvaluation` 带 `phase`。`execute_action` 仅执行
  package 声明的 action；`extension_table(s)` 解析包拥有的扩展表。
- 可注入 Action Handler：`PackageRuntime::with_action_handler(Arc<dyn
  ActionHandlerProvider>)`；`ActionHandlerProvider::invoke(ActionHandlerInvocation
  { action_id, handler, target, object_id, input, record }) -> ActionHandlerOutcome
  { fields, events: ActionHandlerEvent[], message?, payload }`。invoke_handler 执行时：
  未注入 provider 报 `semantic_action_handler_unavailable`；provider 返回错误报
  `semantic_action_handler`；`outcome.fields` 每个 patch 字段必须解析为目标实体
  非 derived 且 `writable: true` 字段（未知/重复/不可写/derived 均 fail-closed），
  canonical field id 写回工作记录；`events` 名称非空；handler 动作结果在
  `ActionOutcome { effect: "invoke_handler", handler, fields, events, message, payload }`
  中返回结构化 provenance，不执行 raw SQL。
- 元数据发布写入 `dendro_semantic_package`/`dendro_semantic_extension_table`/
  `dendro_semantic_rule`/`dendro_semantic_action`（以及 extension table 的 field 行）；
  兼容性检查对 package 版本/内容、扩展表、rule、action 的增删改做保守分类。

## 9.6 字典 BO、多语言标签与值类型约束

```yaml
apiVersion: dendro.semantic/v1
kind: Dictionary                    # alias: DictionaryBO
id: common.currency
label: Currencies
labels: { en: Currencies, zh-CN: 币种 }
items:
  - code: CNY
    label: Chinese Yuan
    labels: { zh-CN: 人民币 }
    sortOrder: 1                    # 也接受 sort_order；>= 0，默认 0
    attributes: { minorUnit: 2 }    # 可选标量属性
  - code: USD
    label: US Dollar
    enabled: true                   # 默认 true
    sortOrder: 2
---
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
fields:
  - { id: currency, type: "dictionary:common.currency", nullable: true, writable: true }
  - id: amount
    type: decimal(18,2)
    constraints:
      - { kind: range, min: 0, max: 1000000, exclusiveMax: false }
      - kind: currency
        precision: 10
        scale: 2
        currencies: [USD, CNY]      # 可选；为空且 currencyField 是字典类型时按启用项校验
        currencyField: currency
crossFieldConstraints:
  - id: confirmed_requires_amount
    code: confirmed_amount_required
    message: confirmed orders require positive amount
    condition:
      op: or
      args:
        - { op: ne, args: [{ op: field, ref: "entity:sales.order#status" }, { op: literal, value: confirmed }] }
        - { op: gt, args: [{ op: field, ref: "entity:sales.order#amount" }, { op: literal, value: 0 }] }
```

字典声明规则：

- `id` 按通用 ID 规则校验；`labels` 使用上述多语言标签规则（`semantic_label`）；
- `items` 必须非空；`code` 非空、去除空白后不得大小写不敏感重复；每项 `label`/
  `labels` 文本非空；`sortOrder >= 0`（默认 0）；`enabled` 默认 true；
- `attributes` 只允许标量（bool/number/string）非 null 值，不允许嵌套对象/数组/null；
- `parent` 若出现必须引用本字典中另一 item，不得自引用或形成环；未知 parent/环均
  `semantic_dictionary` fail-closed；
- 字典写入快照 `dictionaries`，provenance key 为 `dictionary:<id>`；
- 字段 `type: "dictionary:<id>"`（或 `type:dictionary:<id>` 统一别名路径）必须引用
  已声明的 Dictionary，未知字典报 `semantic_type`；表达式类型粗分类为文本。

字段值约束（`SemanticFieldDef.constraints`，每个字段同类约束最多一条，重复/未知
`kind`/未知字段报 `semantic_constraint`）：

- `enum`：`values` 非空且去重；
- `range`：`min`/`max` 至少提供一个且为有限数值，`min <= max`；
  `exclusiveMin`/`exclusiveMax`（及 snake_case alias）为布尔；
- `currency`：`precision` 1..=38，`scale <= precision`；`currencies` 可选且非空项
  唯一；`currencyField`（或 `currency_field`）必填且必须解析到本 Entity 其他字段
  （不得指向自身）；
- `unit`：`allowedUnits`（或 `allowed_units`）必填且非空、唯一；`unitField`（或
  `unit_field`）必填且必须解析到本 Entity 其他字段（不得指向自身）。

跨字段约束（`EntityDef.constraints` / `crossFieldConstraints`）：

- `id` 按标识符规则校验且在同一 Entity 内唯一；`condition` 为结构化布尔
  `SemanticExpr`，按 Entity 作用域校验，非布尔/未知引用报 `semantic_expr`；
- 可选 `message`/`code` 非空；非法结构报 `semantic_constraint`；
- 所有约束均为语义声明/运行时校验，不会隐式生成 `ALTER TABLE`/`CHECK` 等物理 DDL。

运行时：

- `DictionaryRuntime`（`dendro_semantic::DictionaryRuntime`）：`dictionaries`/
  `dictionary` 查询；`resolve_item`/`validate_code(require_enabled)` 按 code 大小写
  不敏感解析，默认开启校验拒绝 disabled 项；`enabled_items`/`children(dictionary,
  parent)` 返回启用项并按 `(sortOrder, code)` 确定性排序；`ancestors` 返回从根到父的
  祖先链；`dictionary_label`/`item_label` 按多语言标签回退规则解析；缺失/禁用/
  非法父级报 `semantic_dictionary`。
- `ValueConstraintValidator::validate_record(entity_id, record)` 收集确定性
  `ConstraintReport { valid, violations[] }`：缺失或 null 字段跳过字段级校验；
  - `dictionary:<id>` 字段要求字符串且为启用项 code，否则 `dictionary_value`；
  - `enum` 非匹配值/非字符串 `constraint_enum`；`range` 非数值或越界（含严格边界）
    `constraint_range`；
  - `currency` 非数值/小数位超 scale/整数位超 `precision-scale`
    `constraint_currency`（constraint 后缀 `:numeric`/`:scale`/`:precision`）；
    companion `currencyField` 必须存在且为字符串（`:currency_field`），若声明
    `currencies` 命中其一，或 companion 为已声明字典类型且值是该字典启用项；否则
    `constraint_currency`；
  - `unit` 数值字段要求为数值，companion `unitField` 必须存在且字符串命中
    `allowedUnits`，否则 `constraint_unit`（后缀 `:numeric`/`:unit_field`）；
  - 每个 `crossFieldConstraints` 以 `evaluate_condition` 求值，false 时产生
    `field_id: null`、`constraint: "cross_field:<id>"`、`code` 为自定义或
    `constraint_cross_field`、message 为自定义或默认文案；表达式求值失败报
    `semantic_constraint_expr`；
  - `validate_record_strict` 存在 violation 时返回 `semantic_constraint_validation`
    （消息含各 violation code/message）。
- 兼容性：新增/删除字典、item 增删/启用停用/层级属性/标签顺序变更均分类：
  Entity/字段多语言标签变化 (`entity_label_changed`/`field_label_changed`)、
  新增字典/item、禁用项重新启用、label/sortOrder 变更为 compatible；删除字典
  (`dictionary_removed`)、删除 item、启用项变禁用 (`dictionary_item_disabled`)、
  修改 parent/attributes、修改字段 `constraints` (`field_constraints_changed`) 或
  cross-field 约束增删改均为 breaking；迁移计划将字典变更映射为
  `migrate_semantic_object`（删除映射 `retire_semantic_object`），字段/跨字段约束
  变更映射为 `review_constraint_or_security`。

## 10. 编译与发布语义

编译流程：

```text
load .yaml/.yml/.json (sorted)
  → strict parse
  → link + validate extensions/aggregates/views/bindings/policies/types
  → validate expression schema/scope/type/cycles
  → canonical JSON + SHA-256
  → SemanticCatalogSnapshot { snapshot_id = "snap_<hash>", content_hash }
```

兼容性检查（`check_snapshot_compatibility(previous, next) -> CompatibilityReport`）：

- 输出确定性变化列表 `changes[] = { severity: compatible|breaking, code, object, message }`；
- 保守判定：删除/修改既有 Entity 字段（类型、暴露名、派生表达式、default、nullable
  收紧、writable 移除、unique 增加、sensitive 移除、binding 引用变化、字段/跨字段
  值约束变化）、删除实体/聚合/视图/扩展/绑定/类型、删除字典或字典 item/禁用既有
  启用项/修改层级或属性、修改 key/root/成员/投影/binding 物理映射（含组级映射
  `binding_field_group_changed`/`binding_field_group_removed`；新增
  `binding_field_group_added` 为 compatible）/策略内容、
  切换 `versioning`、给类型增加必填字段、以及新增严格化策略（`allow`）均为 breaking；
- 加性且兼容：新增可空/有 default/derived 的字段、新增带绑定的可空扩展字段、新增
  实体/视图/扩展/聚合成员/deny 策略/绑定映射等为 compatible；新增非空且无
  default/derived 的字段为 `required_field_added` breaking；
- `SqlMetaStore::sync_snapshot(..., activate=true)` 在激活不同快照前与当前 active
  快照比较；存在 breaking change 时返回 `semantic_compat` 拒绝激活（候选快照仍可
  以 `activate=false` 发布），必须通过显式迁移/upcast 计划后再激活；`pinned` 旧
  快照仍可加载，不会因新快照而静默改变解释。

迁移/upcast 计划：

- `build_migration_plan(previous, next) -> MigrationPlan` 由 compatibility report 生成；
- 兼容变更 steps 为空；每个 breaking change 生成确定性 `MigrationStep { kind, object,
  code, requires_upcast, description }`，例如 `upcast_field`、`recompute_field`、
  `backfill_field`、`backfill_null_values`、`establish_version_baseline`、
  `rebind_physical_plan`、`review_policy_migration`、`upcast_type`；
- 计划是纯诊断，不执行 DDL/DML、不生成 raw SQL；`requires_upcast()` 标记需要显式
  upcast 表达式的步骤；执行器由 §10.14 的 `execute_migration` 显式驱动，执行 receipt
  作为 breaking 快照激活门禁的显式凭证。

发布 plan：

- `ensure_schema_statements()`：`CREATE TABLE IF NOT EXISTS dendro_semantic_*`；
- `build_publish_plan(snapshot, dialect, activate, epoch, activated_at)`：
  - 插入 `dendro_semantic_snapshot`（含完整快照 JSON document）；
  - 插入规范化 `entity`/`field`/`aggregate`/`aggregate_member`/`view`/`extension`/
    `binding`/`policy`/`policy_field`/`type` 行；
  - `activate=true` 时追加方言对应 upsert（PG/SQLite/DuckDB `ON CONFLICT`，
    MySQL `ON DUPLICATE KEY UPDATE`）；
- `SqlMetaStore::sync_directory/sync_snapshot` 通过 `SemanticSqlExecutor` 执行：
  - 相同 `snapshot_id` + 相同 hash 幂等跳过；
  - 相同 `snapshot_id` 不同 hash 报错；
  - 不得修改业务表。

### 10.2 索引 hint 与物理索引 provenance

`resolve_index_hints(snapshot, dialect, &MetadataSnapshot) -> Vec<IndexHintProvenance>`：

- 通过目标 dialect 的 entity binding 把 hint 字段解析为物理列（表达式/JSON 路径映射
  标记为非直接列）；字段未解析、缺 binding、物理 relation 缺失或无匹配索引写入 `issues`；
- `matched_indexes` 只记录物理索引键列前缀匹配的已验证结构：名称、relation、method、
  unique/primary/valid/ready、key/expression columns、predicate、includes、origin、
  definition 及 relation `sources`（物理 provenance）；
- `physical_unique_enforced` 仅在存在 valid+ready、非 partial、无表达式键且键列恰好等于
  hint 物理列的物理 unique/primary 索引时为 true；逻辑 `unique: true` hint 永远不伪装
  为物理强制约束；声明 unique 但未物理强制时写入 issue；
- 契约类型与解析逻辑统一位于 `dendro_aef::semantic`（`PhysicalIndexProvenance` 增加
  `provenance: ConstraintProvenance` 与 `allows_rewrite: Boolean`）；`
  resolve_index_hints_from_provider`/`resolve_entity_index_hints_from_provider` 优先读取
  `MetaProvider::relation_metadata` 的 rich `RelationMetadata`（保留 valid/ready/
  partial/expression/origin），不可得时回退 compact `TableDef.indexes` 并按
  `IndexDef.provenance` 分类；`dendro-semantic` 保留兼容包装与 rich snapshot 入口。
- **代价选择与下推（`apply_index_selection`）**：语义 scan 经上述 provenance 解析后：
  - 将完整 `IndexHintProvenance[]` JSON 写入 `std.scan` 的 `semantic.index_hints` 属性
    （及 `semantic.index_hint_len`）；
  - 从 `std.filter` 谓词树提取该 scan 的 AND 合取条件（`std.compare` 等值/范围、
    `std.in_list` 等值、`std.between` 范围，带常量整数边界时交给 `CostModel::
    range_selectivity` 与 `TableStats` NDV/histogram；OR/否定/未知形态保守忽略）；
  - 仅从 `matched_indexes` 中 `allows_rewrite=true && valid && ready && !partial &&
    expression_keys.is_empty()` 的物理强制索引作为候选，要求索引键列前缀与谓词列匹配
    （等值列可继续向后，范围列结束前缀）；用 `dendro_ir::cost::CostModel` 的
    `index_scan_cost(rows, selectivity)` 与 `scan_cost(rows)` 比较，选择总成本最低者
    （并列按索引名确定性排序；不优于全表扫描则不选）；
  - 选中时在 `std.scan` 写入 `cost.index.selected=true`、`name`、`relation`、`method`、
    `unique`/`primary`、`provenance=physical_enforced`、`key_len/key.{i}`、
    `prefix_len/prefix.{i}`、`candidates`、`selectivity`、`estimated_rows`、
    `estimated_cost`、`scan_cost`、`reason=lowest_cost` 及 `pushdown`/`pushdown_style`；
  - 下推：MySQL 发射 `USE INDEX (<index>)`，SQLite 发射 `INDEXED BY <index>`；PostgreSQL
    与 DuckDB 仅保留 IR 注解（无索引 hint 语法）；逻辑/未验证/partial/表达式索引绝不
    触发选择或 SQL 下推；`parse_to_ssa` 与 `parse_oql_to_ssa` 共用同 pass；测试见
    `tests/index_selection.rs`、`spec/index-selection.allium`。

### 10.3 View `count/collection` 集合聚合

- 仅允许在 View 自有字段（或 target 为 view 的 Extension 字段）的派生表达式中使用
  `{op: count, input: {op: collection, ref: "<collection>"}}`；View target 必须为
  aggregate，collection 必须是该 aggregate（含扩展追加）声明的成员集合；
- 解析阶段通过 aggregate member entity 在目标 dialect 的 Binding 解析物理 relation
  与 join：member join 字段必须映射为纯物理列（JSON 路径/表达式 join fail-closed），
  parent 字段必须属于对应 parent entity（hop0 为 root，嵌套 member 为前一 member
  entity）；支持非 root parent 多跳成员链（`ResolvedCollectionHop` 记录 root→member
  完整 hops，缺失 parent/member binding 或环 fail-closed）；结果记录在
  `ResolvedSemanticRelation.collections[]`；
- 编译器校验同作用域字段引用/类型/collection 存在性；lowering 生成
  `std.collection_count` 标准 op（parent key 表达式作为 SSA 操作数，relation/alias/
  member_columns 作为结构化属性；alias 避开外层 qualifier 冲突）；`count` 可嵌套在
  算术/比较/布尔表达式中，也可出现在 WHERE/HAVING 等 filter 中；
- emitter 按目标方言发射 correlated scalar subquery：
  - 单跳：`(SELECT COUNT(*) FROM <member-relation> AS <alias> WHERE
    <alias>.<member_col> = <parent-expr> [AND ...])`；
  - 多跳：`(SELECT COUNT(*) FROM <hop0-relation> AS <a0> JOIN <hop1-relation> AS <a1>
    ON <a0.parent_col> = <a1.member_col> ... WHERE <a0.member_col> = <root-expr> ...)`；
  - PG/MySQL/SQLite/DuckDB 均使用标准 SQL 形状，不使用 raw SQL 字符串回放；
- Collection aggregate（`sum`/`avg`/`min`/`max`/`count_distinct`）：编译器校验
  `input` 为 aggregate collection 且 `field` 为该成员实体（或其 Extension）的标量
  成员字段（`sum`/`avg` 仅数值，`min`/`max` 仅数值/文本，`count_distinct` 排除
  collection；`sum`/`avg`/`min`/`max` 可选布尔 `distinct`，`count_distinct` 不接受
  `distinct` 键）；lowering 复用 `lower_collection_relation`（parent key 操作数 +
  relation/alias/member/hop 属性）并附加 `function`/`field`（最终 hop 成员物理列）/
  `distinct` 生成 `std.collection_aggregate`；emitter 发射 correlated scalar
  subquery：`SUM`（`COALESCE(SUM([DISTINCT ]col), 0)`）、`AVG`、`MIN`、`MAX`、
  `COUNT(DISTINCT col)`，支持单跳与多跳 hop JOIN 链；
- 多对多去重与大结果集下推：
  - `apply_many_to_many_dedup`：当查询存在 View collection LEFT JOIN（child scan
    `semantic.join_id` 以 `collection:` 开头），且显式 `std.project` 的投影表达式
    完全不引用任何 collection join alias 时，在 project 上记录
    `semantic.dedup=true`/`semantic.dedup_reason=many_to_many_root_projection`/
    `semantic.dedup_collection_joins`；emitter 发射 `SELECT DISTINCT`，使根级投影
    不会因多集合 fan-out 重复行；投影包含 collection 字段时保持行展开语义且不加
    DISTINCT；
  - `apply_large_result_aggregate_pushdown`：仅当模块无既有 `std.join`、恰好一个
    非 join 语义 root scan、所有 `std.collection_count`/`std.collection_aggregate`
    的父键操作数均为 root `std.field`，且存在 `std.limit`/`std.offset` 分页或
    root scan usable/non-stale 统计（或 `MetaProvider::stats`）显示
    `rows >= 1000` 时，将每个 collection count/aggregate 重写为
    `std.derived_aggregate` + `std.join(kind=left)`：
    `LEFT JOIN (SELECT <agg> AS __value, <root join col> AS __k{i} ... FROM <hops>
    GROUP BY <root join col> ...) AS __dendro_agg_N ON root.key = __dendro_agg_N.__k{i}`；
    count/count_distinct/sum 结果外包 `COALESCE(..., 0)` 保持空集合语义；root scan
    记录 `cost.aggregate_pushdown=true`、`reason=pagination_grouped_aggregate|
    large_result_grouped_aggregate`、`count` 与 `rows`；条件不满足时保留 correlated
    scalar subquery。该优化不改变结果语义、不引入隐式 DDL，MySQL/SQLite/PG/DuckDB
    均生成标准派生表 JOIN；测试见 `tests/collection_aggregates_pushdown.rs` 与
    `spec/collection-aggregate.allium`；跨 hop 聚合仍使用 `ResolvedCollectionHop`
    最终 hop 别名与成员物理列；
- `ResolvedSemanticCollection` 同时解析 `parent_columns`（与 `member_columns` 等长
  对齐）、`hops: ResolvedCollectionHop[]`（root→member 多跳关系/成员列/父子列）及
  `columns`（`ResolvedSemanticCollectionColumn`：`field_id`/`logical_name`/
  `physical_column`/`type_name`/`nullable`/`sensitive`/`writable`/`extension_id`）；
  View select 展开的 collection 字段记录 `ResolvedSemanticColumn.kind = Collection`、
  `join_chain: ResolvedColumnJoin[]`（每跳 `join_id: "collection:<hop-name>"`、
  `parent: 前序 join id`、`on: parent_columns = member_columns`）与 final `join`，
  lowering 复用通用 join 插入按拓扑序生成 `std.join` 链（嵌套 collection 自动补齐
  祖先 join），交叉集合查询与多个 `count(collection)` 可同时使用。

### 10.4 运行时权限与行过滤下推

- `RewriteContext` 增加可选 `access: Option<&SemanticAccessContext>`（`with_access_context`
  注入）；`SemanticAccessContext { roles, principal? }` 属于 IR 语义层契约；
- Provider 解析 Entity/View 时把资源匹配的 Policy 附加到
  `ResolvedSemanticRelation.policies`（含 entity/view/root aggregate 资源及扩展内嵌
  policy），scan 元数据携带解析出的 columns（含 sensitive）、policies 与派生/join/
  collection 信息；
- lowering 在 postpass 中：
  1. 解析/校验每个用户引用的语义字段（含表达式内部字段引用与 derived 递归），
     拒绝被 deny 或未授权的 sensitive 字段；
  2. 对所有适用策略的 `condition` 构造 IR 谓词（allow 直接、deny 包 `std.not`，
     多个 `AND`）并插入 `std.filter`，位于扩展表 join 之上、用户 projection/filter
     之下（通过替换 scan 使用保持 SSA dominance）；
  3. 对受保护 semantic scan 的 wildcard projection fail-closed；
- 支持嵌套在派生表达式/View/扩展字段/扩展表 join 与 JSON 路径字段上的引用；
- 写入/DML policy 执行、字段脱敏/掩码（部分值可见）、数据库原生 RLS 车道矩阵与
  attestation/PG 下推闭环已按 §10.7–§10.10 实现；policy 审计矩阵与数据库侧原生
  RLS 显式部署投影/DDL 已按 §10.12–§10.13 实现。

### 10.5 事务化文件存储适配与多 scope 管理

`SemanticStorageAdapter` 是无需数据库驱动的参考存储适配层，位于 `dendro-semantic`，
不依赖也不接入 `dendro-gateway`，不修改任何业务表：

```text
<store>/
  snapshots/snapshot_<hex(snapshot_id)>.json   不可变快照文档
  scopes/scope_<hex(scope)>.json               scope active 指针（snapshot/hash/epoch/time）
  txn/<txid>.json                              已提交写前 journal
  audit.jsonl                                  append-only 发布/激活审计
  store.lock                                   单写者锁（PID）
```

- **事务提交协议**：每次变更先将完整 `StorageTransaction { txid, snapshot?, active?, audit }`
  原子写入 `txn/<txid>.json`（temp + fsync + rename + dir fsync）作为提交点；随后幂等
  物化不可变快照、active 指针与审计事件，再移除 journal。任何操作（`open` 与每次读写）
  先按 txid 顺序回放已提交 journal，因此崩溃后不会丢失已提交激活；重复回放按 epoch/
  snapshot_id 与 audit txid 去重，不产生重复审计。
- **内容地址校验**：快照必须携带合法 scope、`snapshot_id = snap_<recomputable_hash>`；
  写入与读取均重算 canonical snapshot hash，文件被篡改或损坏时以 `semantic_storage`
  失败关闭。
- **幂等与 scope 隔离**：同一 `snapshot_id` + 相同 hash 的重同步不插入重复快照/记录、
  不推进 epoch；相同 id 不同 hash 拒绝；同一声明目录在不同 scope 编译得到不同
  `snapshot_id`，每个 scope 拥有独立 active 指针与 epoch；激活时校验快照属于该 scope
  并对当前 active 执行 `check_snapshot_compatibility`，breaking change 以
  `semantic_compat` 拒绝，active/epoch 保持不变；显式迁移/upcast 后经
  `sync_snapshot_with_migration` / `sync_directory_with_migration` /
  `activate_snapshot_with_migration` 携带 `MigrationExecutionReceipt` 解锁 breaking
  激活，审计 action 记录 `publish_activate_migrated` / `activate_migrated`。
- **加载与历史**：`load_active_snapshot(scope)`/`active_provider(scope)` 从文件恢复
  当前 active 快照并构造 `InMemorySemanticProvider` 供 `dendro-parse` 解析；
  `load_snapshot(snapshot_id)` 可按内容地址加载任何保留的不可变历史快照；
  `list_scopes`/`list_snapshots(scope?)`/`audit_log(scope?)` 提供多 scope 盘点与审计。

### 10.6 BO View draft 与聚合实例事务语义

- `DraftManager::begin_aggregate_draft(aggregate_id, root_record_key)` 建立单聚合实例
  `DraftTransactionBoundary { draft_id, aggregate_id, root_entity, root_record_key,
  snapshot_id, base_revision, member_entities, status }`；同一 `(aggregate_id,
  root_record_key)` 同时仅允许一个未终结 draft；
- 生命周期：`Open`（唯一可写状态）→ `Validated`（只读校验结果）→ `Committed`
  （原子提交，revision+1）；`Open`/`Validated` 可 `Discarded`；`Committed`/
  `Discarded` 为终态，非法转换与终态修改均 `semantic_draft_state` 失败关闭；
- 写边界：`set_root_field` / `set_member_field` / `remove_member` 只允许 root 与
  owned 成员实体（含扩展成员）；成员记录必须提供 key；字段必须存在、非 derived 且
  `writable: true`；字段 write 策略（deny 优先、敏感字段需显式 allow）与 write 行策略
  以候选行评估，验证/提交时对 dirty 字段、全部成员行和最终行重放；成员 join 声明的
  member→parent 字段值必须与 root 记录一致，否则 `semantic_draft_boundary`；
- 提交与丢弃：`commit_draft` 仅接受 `Validated`，原子替换整个聚合实例（root + owned
  members）并记录 draft 写时 `snapshot_id` 与递增 revision；`discard_draft` 不改变
  committed 状态；
- BO View 读取：`read_draft_bo_view` 读取 draft overlay、`read_committed_bo_view`
  读取 committed 状态；两者按 view target 匹配聚合实例，对所选字段应用 read 字段
  策略（敏感的 `sensitive` 字段需显式 allow，deny 优先，失败为
  `semantic_draft_denied`）并对行应用 read 行策略（allow 条件不满足或 deny 条件满足
  时返回空行/不可见）；view 选择/排除与 aliases 生效；表达式/JSON/join 派生视图
  字段在 draft 读中显式失败关闭。

**持久化 DraftStore（`dendro_semantic::FileDraftStore`）**

- 文件参考实现：目录内 `drafts.json`（`format_version: 1`，含 `store_revision` 与
  `DraftManagerState { snapshot_id, committed, drafts, next_id }`）作为 draft/
  committed overlay 持久化 sidecar，旁路不改业务表、不执行 DDL；每次写入使用
  temp+fsync+rename 原子提交，任何失败保留旧的完整状态。
- 跨进程锁：`drafts.lock` 以原子 `create_new` 保存持有者 PID；同一进程重入或活跃
  其他进程持锁时以 `semantic_draft_locked` fail-closed，所有操作（含失败路径）通过
  RAII 释放锁；残留锁若 PID 对应 `/proc/<pid>` 不存在则在下次获取/打开时显式恢复并
  在恢复报告中标记 `stale_lock_recovered`。
- 打开/恢复：`FileDraftStore::open(root, snapshot)` 默认按
  `DraftStoreRecoveryPolicy::FailOnSnapshotMismatch` 打开；`open_with_policy` /
  `open_with_report` 支持 `DiscardIncompatibleDrafts`，后者将绑定其他 snapshot 的
  非终态 draft 标记 `Discarded`、把 store header 重绑到当前 snapshot 并保留 committed
  记录，返回 `DraftStoreRecoveryReport { policy, snapshot_id, store_revision,
  active/terminal draft count, committed aggregate count, removed_temp_files,
  stale_lock_recovered, incompatible_drafts_discarded }`；`recover()` 可在运行时显式
  重跑恢复。`drafts.json` 缺失/损坏、未知 format_version、重复 committed 记录、
  draft id/boundary 不一致或 active draft 指向错误 snapshot 均以
  `semantic_draft_store` fail-closed，不静默丢弃状态；残留 `.drafts.json.tmp-*`
  临时文件在恢复时清理并计数。
- revision CAS：每次成功持久化变更递增 `store_revision`；`commit_draft` 重新加载
  pinned 磁盘状态并校验 draft `base_revision` 与当前 committed aggregate revision
  相等，被其他写入推进时以 `semantic_draft_revision_conflict` 拒绝且不修改状态；
  `commit_draft_cas(draft_id, expected_store_revision, expected_base_revision,
  access)` 额外校验持久化 `store_revision == expected_store_revision`，不匹配返回
  `semantic_draft_store_conflict`；校验均通过后才执行正常 draft 校验/提交并递增
  revision。
- 放弃/清理策略：`discard_draft` 将 Open/Validated draft 持久化为 `Discarded`，
  committed 不变；终态 draft 不再阻塞同一聚合实例新建 draft；
  `prune_terminal_drafts()` 显式移除 Committed/Discarded draft 并持久化，保留全部
  committed aggregate 记录；跨 store handle 的同聚合实例活跃 draft 冲突仍返回
  `semantic_draft_conflict`。
- 测试：`dendro-semantic/tests/draft_store.rs`、`spec/draft-store.allium`、`tests/spec_draft_store.rs`。

### 10.7 写入 / DML 字段与行 Policy 执行

`SemanticDmlExecutor::new(snapshot, dialect)` 在参考内存行集上执行
`execute_insert` / `execute_update` / `execute_delete`：

- 目标必须解析为 Entity（View/Aggregate/未知对象 fail-closed）；binding 与物理
  relation 信息随 `DmlExecutionResult` 返回。
- 写入字段（INSERT 值 / UPDATE assignments）必须存在、非 derived 且 `writable: true`，
  并通过 write 字段策略（`deny` 优先；sensitive 无匹配 allow 拒绝；空 actions 适用于
  所有动作，roles 需匹配当前 access）；未知/不可写字段返回 `semantic_dml_field`，
  策略拒绝返回 `semantic_dml_denied`；INSERT/UPDATE 候选行还必须满足非空/必填字段。
- 行策略：write 行策略适用于 INSERT/UPDATE/DELETE 的只写动作检查。INSERT 新行必须
  满足所有 allow 条件且不命中 deny 条件；UPDATE 先以旧行过滤（不可见行保持不变并计入
  `skipped_rows`），候选新行违反 write 行策略时整条 UPDATE fail-closed 且不修改任何
  行；DELETE 按 predicate 匹配后仅删除通过 write 行策略的行，其余计入 `skipped_rows`。
- Predicate 引用的字段需通过 read 字段策略（敏感字段需要显式 read allow），
  否则 `semantic_dml_denied`；字段引用由 `SemanticExpr`（`field` 等结构化 IR）
  解析并求值，无 raw SQL。
- `DmlExecutionResult { kind, entity_id, binding_id, physical_relation, matched_rows,
  affected_rows, skipped_rows, decision: DmlPolicyDecision }`；`DmlPolicyDecision`
  记录 kind/target/allowed/denied_fields/matched/affected/skipped/reasons。

### 10.8 SQL DML lowering/emit 与 Policy 注入

`parse_to_ssa(sql, input_dialect, output_dialect, context)` 的 SQLite 输入路径支持
单行 `INSERT`、单表 `UPDATE`、`DELETE`，输出 `std.insert`/`std.update`/`std.delete`：

- `std.table` 承载绑定物理 relation；`std.scan` 携带语义对象/字段属性与
  `semantic.dml_target=true`；`std.project` 承载 INSERT values / UPDATE assignments 的
  SSA 表达式，assignment 列名规范化到物理列（Binding 映射）；`std.update`/
  `std.delete` 的 write row policy 条件通过 `std.logic AND` 注入 WHERE predicate；
  `std.insert` 的 write row policy 通过 `std.filter` 注入投影 input。
- 字段策略：INSERT/UPDATE 目标字段经解析后的语义列检查存在、非 derived、`writable`
  与 write 字段策略（deny 优先、sensitive 无 allow 拒绝、expr/jsonPath/join 映射显式
  fail-closed）；WHERE/assignment 表达式中引用的语义字段由 read 字段策略检查（敏感
  字段无 allow 拒绝）；policy 生成的 field ops 标记 `semantic.policy_generated` 不重复
  做用户字段授权。
- lowering 属性：`semantic.object_id`/`semantic.snapshot_id`/`semantic.binding_id`/
  `semantic.object_kind`/`semantic.policy.row_filtered`/`semantic.policy.write_policy_checked`、
  `alias`、`columns_len`/`columns.i`。
- emit：INSERT（无 filter）`INSERT INTO relation (cols) VALUES (...)`；带行策略 filter
  时 `INSERT INTO relation (cols) SELECT cols FROM (SELECT expr AS col, ...) AS
  __dendro_insert WHERE <policy>`；UPDATE `UPDATE relation [AS alias] SET col = expr
  WHERE ...`；DELETE `DELETE FROM relation [AS alias] [WHERE ...]`；支持 pg/mysql/
  sqlite/duckdb 输出。
- minimal 范围外显式 `unsupported`/fail-closed：多行 INSERT、INSERT SELECT、
  DEFAULT VALUES、UPSERT/ON CONFLICT、RETURNING、WITH、VIEW/Aggregate target、DML
  trivia/comments、semantic INSERT 无显式列名、tuple assignment/UPDATE FROM。

### 10.9 Pinned 记录解析与优化器 provenance 门禁

- `PinnedRecordVersion { object_id, record_key, snapshot_id, content_hash, pinned_at? }`
  是 pinned 记录/聚合实例的不可变版本载体值；`RecordVersionCarrier` 契约提供
  `pin_record`/`record_version`/`record_versions`/`unpin_record`，具体物理承载由
  引擎/provider 注入，不修改业务表结构；
- `PinnedSemanticProvider` 校验 pin、快照存在性与 hash、`versioning: pinned`；
  解析逻辑表时结构/绑定/列映射来自写时历史快照，但 policy 只从当前 active 快照
  附加（当前策略覆盖历史读取）；历史快照缺失、hash 不匹配、非 pinned 对象或缺少
  active policy 上下文均 fail-closed；
- `resolve_index_hints` 的 `physical_unique_enforced` 同样要求
  `RelationMetadata::index_provenance(index).allows_rewrite()`（introspect 来源的
  valid+ready 非 partial 纯列唯一索引）；file/logical 来源或未验证索引永远不标记为
  物理强制；
- optimizer 改写安全门禁：`dendro_ir::meta::ConstraintProvenance` 分
  `physical_enforced | inherited | logical`；只有来自 introspect、非继承、本地、
  enforced+validated 的约束/主键，以及 valid+ready 非 partial 且键仅列的物理唯一
  索引归为 `physical_enforced`；`RelationMetadata::to_table_def` 保留分类，旧数据/
  未验证/文件声明/语义声明一律降级 `logical`；SQLite lowering 的 DISTINCT 消除与
  LEFT JOIN 消除只能使用 `TableDef::rewrite_safe_unique_keys()` 中的唯一键。

### 10.10 字段脱敏/掩码执行与数据库原生 RLS 车道矩阵

- 字段脱敏（`FieldMaskDef::{Redact, Partial}`）在 `dendro-semantic/src/masking.rs`
  执行：`mask_for_policies` 按 policy id 排序选择首个 allow、匹配 read 动作/角色且
  命中字段的 read mask；`apply_mask_value` 对非 `NULL` 值执行 redact/partial，
  `NULL` 保持 `NULL`，短值（字符数 <= `keep_prefix + keep_suffix`）退化为 replacement；
  `apply_read_masks(snapshot, entity_id, values, access)` 返回脱敏后的字段映射与
  `FieldMaskApplication` 列表；
- SQL 投影 lowering 的 `apply_projection_masks` 只在非 wildcard、非 DML 投影的
  `std.project` 输出表达式上应用 mask，递归重写嵌套表达式（函数/算术等），在消费者
  前插入 `std.function`（`SUBSTR`/`LENGTH`/`CONCAT` 或 `std.arith`）保持 SSA dominance，
  并在 `std.project` 上记录 `semantic.mask_len` 与逐项
  `semantic.mask.{i}.{field_id,policy_id,kind}`；WHERE/过滤谓词保持未脱敏原字段；
- BO View draft/committed 读（`DraftManager::read_draft_bo_view`/
  `read_committed_bo_view`）在字段策略通过后应用 read mask，返回
  `DraftViewRow.masks` provenance；draft overlay 的脱敏不污染 committed 记录；
- RLS 车道矩阵、显式 attestation 与 PG 下推闭环：
  - `dendro_aef::semantic::{RlsLaneCapability, rls_lane_matrix, resolve_rls_lane}`
    声明各方言能力（PG 唯一 `native_row_security: true`；全部方言
    `semantic_filter: true` 且默认 `semantic_filter`）；非 PG 请求 `native_rls` 返回
    unsupported，PG `native_rls` 需 `native_attested=true` 否则失败关闭；
  - `NativeRlsAttestation { dialect, policies, relations, provenance }` 由
    `RewriteContext::with_native_rls_attestation` 显式注入；`resolve_policy_rls_lane`
    校验非空 policy 列表、attestation dialect 等于输出 dialect、policy id 与物理关系
    覆盖（空 relations 覆盖该方言下命名 policy 的全部物理关系，非空按
    `schema.table`/`table` 大小写不敏感精确匹配）；非 PG 始终 fail-closed unsupported；
  - parser SELECT lowering 对 PG 且已 attest 的 `native_rls` read row policy 跳过
    语义 `std.filter` 合成、不为其 condition 引入 join，在 `std.scan` 上写入
    `semantic.policy.native_rls=true`、`pg.rls.native/lane/policy_len`、
    `pg.rls.policy.{i}`/`.action`/`.relation`/`.enforced` 与 `pg.rls.attestation.*`；
    混合 `semantic_filter` policy 时后者仍生成 `std.filter`；DML 的 attest 过的
    `native_rls` write policy 同样跳过语义写行过滤（`row_filtered=false`）并把
    `pg.rls.*` 复制到 `std.insert`/`std.update`/`std.delete`；
  - `SemanticDmlExecutor::with_native_rls_attestation` 对适用的 native lane policy
    执行同一 `resolve_policy_rls_lane` 校验（非 PG/缺少/不匹配返回
    `semantic_dml_rls` fail-closed），通过后参考内存执行器仍保留语义条件求值；
  - 新增 IR `tests/semantic_contract.rs` native attestation 契约测试、
    `tests/semantic_native_rls.rs`、`dendro-semantic/tests/native_rls.rs` 并扩展
    `spec/masking-rls.allium`。

### 10.11 OQL 解析/lowering 入口

- `dendro_parse::parse_oql_to_ssa(oql, output_dialect, context: Option<&RewriteContext>) ->
  Result<ParsedOql, String>` 是方言中立的 OQL 入口；`ParsedOql { module, root,
  output_dialect }` 提供 `emit_sql()`/`emit_exact_sql()`；
- OQL 语法（大小写不敏感关键字，可选尾部分号）：

```text
SELECT [DISTINCT] (* | <expr> [AS <alias>], ...)
FROM <semantic-object> [AS <alias>]
[WHERE <bool-expr>]
[ORDER BY <expr> [ASC|DESC], ...]
[LIMIT <int> [OFFSET <int>]]
```

  - 表达式支持字段路径（`field`、`alias.field`、或 view collection `lines.qty` 映射到
    展开列的 `field_id`）、整数/浮点/单引号字符串/TRUE/FALSE/NULL、比较
    `= <> != < <= > >=`、`AND/OR/NOT`、`+ - * / %`、一元负号、`IS [NOT] NULL`、
    `[NOT] IN (...)`、`[NOT] BETWEEN ... AND ...` 与括号；函数调用、子查询等不支持
    构造显式 fail-closed；WHERE 与逻辑运算要求布尔表达式，非字段投影表达式必须带
    `AS` alias，重复输出名报错；
  - FROM 目标必须是 `SemanticProvider` 中可解析的 Entity 或 View（**不回退物理
    metadata**；无 `SemanticProvider`、未知对象、`inherit` 直接解析等 fail-closed）；
    默认 alias 为对象名最后一段小写/清洗（`sales.order.form` → `form`），`AS` 可覆盖；
  - OQL 直接 lowering 到标准 IR SSA：`std.scan`（带语义属性）、`std.field`/字面量/
    `std.compare`/`std.logic`/`std.not`/`std.arith`/`std.is_null`/`std.in_list`/
    `std.between`、`std.filter`、`std.project`、`std.distinct`、`std.sort`、
    `std.limit`，随后复用同一 `apply_semantic_field_maps`（字段映射/派生展开/集合
    count/join 展开/Policy/RLS/脱敏）与 cost-aware pass；不存在 raw SQL 字符串回放；
  - 支持 View 的 collection 展开字段与 derived `count` 字段、Policy 行/字段过滤、
    masking 与 native RLS attestation 语义；不支持构造/语法错误带 byte offset 与
    原因 fail-closed。

### 10.12 Policy 审计矩阵

- `build_policy_audit_matrix(snapshot, dialect, attestation)` 返回
  `PolicyAuditMatrix { snapshot_id, dialect, entries, semantic_filter_count,
  native_rls_count, fail_closed_count, masked_count, row_condition_count,
  field_policy_count, lanes }`；每个 `PolicyAuditEntry` 记录 `policy_id`、`resource`、
  `effect`、`actions`、`roles`、`fields`、`has_condition`、`mask_kind`、
  `requested_lane`、`effective_lane`、`attested`、`fail_closed`、`reason`、`provenance`；
- native_rls 条目先按目标 dialect 能力与显式 attestation（含绑定物理关系）解析；
  缺少 attestation、dialect 不匹配、policy/relation 未覆盖、非 PG 方言或无物理绑定时
  记录 `effective_lane = null`、`fail_closed = true` 与 reason，不静默降级为
  `semantic_filter`；`semantic_filter` 条目正常计数；mask/condition/field policy 与
  lanes 能力矩阵随结果输出；
- CLI：`dendro-semantic policy-audit <dir> [--scope S] [--dialect ...]
  [--attest-policy ID]... [--attest-relation R]... [--json]` 输出矩阵；存在
  fail-closed 条目时仍可输出 JSON/文本但进程非零退出（CI 门禁）。

### 10.13 数据库原生 RLS 显式部署 DDL 投影

- 该能力是显式、独立的部署步骤，绝不在编译、发布、激活、`sync` 或 `plan` 时隐式
  执行任何 DDL；`Policy` 声明本身仍不修改业务表。
- IR 结构化契约：`RlsDeploymentPlan { snapshot_id, dialect, tables, statements,
  source_policy_ids }`、`RlsDeploymentTable { relation, enable_row_security,
  force_row_security, policy_ids }`、`RlsDeploymentStatement { policy_name,
  entity_id, relation, command, mode, roles, using_predicate, check_predicate,
  source_policy_id }`，其中 `RlsDeploymentCommand` 为 `all|select|insert|update|
  delete`，`RlsDeploymentMode` 为 `permissive|restrictive`。
- `dendro_semantic::plan_rls_deployment(snapshot, dialect, RlsDeploymentOptions
  { force_row_security })` 仅投影 `lane: native_rls` 的行策略（`semantic_filter`
  与字段 mask 不进入 DDL）；仅支持 PostgreSQL，resource 必须是 entity 或 aggregate
  root（view 目标、未知/无绑定实体、未知 action、缺失 condition 均以
  `semantic_rls_deployment` fail-closed），默认 `force_row_security = true`。
- 每个绑定物理 relation 生成一条 permissive baseline（`FOR ALL`、`USING (TRUE)`、
  `WITH CHECK (TRUE)`、`TO PUBLIC`），随后每个 policy 生成 restrictive 语句：
  `actions: [read]` → `FOR SELECT`（using；allow 原条件，deny 为 `NOT(条件)`）；
  `actions: [write]` → `FOR INSERT`（仅 WITH CHECK）、`FOR UPDATE`（USING + WITH
  CHECK）、`FOR DELETE`（仅 USING）；actions 为空或同时含 read+write → `FOR ALL`；
  roles 为空映射 `PUBLIC`，否则按声明生成 PG role 列表；policy 名与角色均带内容
  hash 或显式标识符并满足 PostgreSQL 63 字节上限。
- `dendro_parse::render_rls_deployment_sql(&plan, &snapshot)` 校验 plan dialect 为
  PG、snapshot id 匹配、表/语句/来源 policy 集合一致、policy 名全局唯一且合法、
  USING/WITH CHECK 与 command 的合法组合（SELECT/DELETE 不得有 WITH CHECK、INSERT
  不得有 USING、ALL/UPDATE 两者齐全）、引用 policy 必须位于 `native_rls` lane；随后
  emit 幂等 DDL：`ALTER TABLE ... ENABLE ROW LEVEL SECURITY`、可选
  `ALTER TABLE ... FORCE ROW LEVEL SECURITY`、每条策略 `DROP POLICY IF EXISTS` +
  `CREATE POLICY ... ON ... AS PERMISSIVE|RESTRICTIVE FOR ... TO ... USING (...)
  WITH CHECK (...);`。语义条件经 IR lowering 复用字段物理映射/派生/JSON 路径解析为
  PG predicate SQL；标识符按 PostgreSQL 规则双引号转义；不匹配/非法计划 fail-closed。
- 执行契约：`dendro_semantic::execute_rls_deployment(executor, statements)` 仅通过
  应用提供的 `SemanticSqlExecutor` 逐条执行非空 DDL（无 driver 依赖、不隐式连接/
  事务），空语句 fail-closed；测试覆盖 `dendro-semantic/tests/rls_deployment.rs`、
  `tests/rls_deployment.rs`、`spec/rls-deployment.allium` 与
  `tests/spec_rls_deployment.rs`。

### 10.14 语义快照 breaking-change 显式 upcast/migration 执行器

- 执行器位于 `dendro-semantic/src/migration.rs`，与 `build_migration_plan` 共用同一
  breakingChange 计划；任何 breaking step 必须由恰好一个显式 `MigrationAction
  { kind, object, code, target_field?, expression?, snapshot_id?, note? }` 覆盖。
  `MigrationActionKind` 与 `MigrationStep.kind` 一一对应：
  `upcast_field`、`backfill_field`、`backfill_null_values`、`recompute_field`、
  `retire_or_alias_field`、`establish_version_baseline`、`rebind_physical_plan`、
  `review_policy_migration`、`review_constraint_or_security`、`upcast_type`、
  `migrate_semantic_object`、`retire_semantic_object`、`manual_migration`；`upcast`、
  `backfill`、`recompute`、`upcast_type`（及所有 `requires_upcast=true` 步骤）必须提供
  结构化 `SemanticExpr`（绝不接受 raw SQL），`establish_version_baseline` 不得携带
  表达式且 `snapshot_id` 若提供必须等于目标快照。
- 覆盖校验 fail-closed（`semantic_migration`）：兼容快照不接受 actions；缺少、重复、
  额外、未知或 kind/object/code 不匹配的 action 均拒绝。表达式在结构化 `SemanticExpr`
  上解释执行（`literal`/`field`/算术 `add|sub|mul|div|mod`/`concat`/比较/`and|or|not`/
  `upper|lower|abs`/`coalesce`/`cast` 到 text/integer/number/boolean），字段引用支持
  `entity:<id>#<field>` / `extension:<id>#<field>` 或裸字段名并按旧/目标快照字段映射；
  不支持 op、除零、类型转换失败或不可比较值以 `semantic_migration_expr` fail-closed。
- `execute_migration(previous, next, actions, records) -> MigrationOutcome { records,
  receipt }`：
  - 输入 `MigrationRecord { entity, record_key, snapshot_id?, fields }` 必须引用旧快照
    实体与已知字段，重复 record key 或未知字段以 `semantic_migration_record` 拒绝；
  - 按计划确定性顺序执行：`upcast_field` 总是计算并写入目标字段；
    `backfill_field`/`backfill_null_values` 仅在字段缺失或 null 时填入表达式结果；
    `recompute_field` 总是重算；`retire_or_alias_field` 支持 expression / target_field
    迁移或按目标快照字段集移除旧字段；`establish_version_baseline` 将匹配记录
    `snapshot_id` 固化为目标快照；`retire_semantic_object` 对 extension 移除其字段；
    物理/策略/约束/对象/类型/manual 步骤作为显式确认动作记录（不修改行数据）；
  - 结果记录按 `(entity, record_key)` 稳定排序，校验目标快照字段集与必填/null 约束
    （`semantic_migration_validation` fail-closed），生成 `MigrationExecutionReceipt
    { previous/next snapshot id+content hash, compatible, steps[], record_count,
    transformed_record_count, output_digest }`，其中 `output_digest` 为规范化输出记录
    JSON 的 SHA-256 hex。
- 激活闭合：`validate_migration_receipt(previous, next, receipt)` 校验 snapshot
  id/hash、compatibility、receipt step 集合与当前 `build_migration_plan` 完全一致、
  transformed 计数与 digest 形状；`SqlMetaStore` 新增
  `sync_snapshot_with_migration` / `sync_directory_with_migration`，
  `SemanticStorageAdapter` 新增 `sync_snapshot_with_migration` /
  `sync_directory_with_migration` / `activate_snapshot_with_migration`。仅当携带
  校验通过的 receipt 时才允许覆盖 breaking compatibility 门禁；无 receipt 仍返回
  `semantic_compat`，伪造/不匹配/兼容快照多余 receipt 返回 `semantic_migration`；
  `activate=false` 携带 receipt、无 active 快照时携带 receipt 均 fail-closed；receipt
  不改变隐式 DDL 纪律，业务数据写回仍由应用/Provider 显式完成。
- CLI：`migrate-execute <previous-dir> <next-dir> <actions.json> <records.json>
  [--scope S] [--json]` 读取结构化动作/记录 JSON，执行上述 executor 并输出
  `MigrationOutcome`；测试 `dendro-semantic/tests/migration_executor.rs`、
  `dendro-semantic/tests/semantic.rs`、`dendro-semantic/tests/cli.rs` 及
  `spec/semantic-migration.allium`/`tests/spec_semantic_migration.rs`。

### 10.15 显式事务适配、Aggregate 原子写入与持久化版本载体

本节描述 M1 最小闭环的运行时契约（声明格式不变，能力由 IR 契约与
`dendro-semantic` 参考实现提供）：

- **事务适配器**：`SemanticSqlExecutor` 新增默认 fail-closed 的事务/savepoint
  钩子（`begin_transaction`、`commit_transaction`、`rollback_transaction`、
  `create_savepoint`、`rollback_to_savepoint`、`release_savepoint`），未实现时返回
  `semantic_tx_unsupported`。`SemanticTransaction<E>` 以 RAII 包装单个 executor：
  `execute`/`query`/`savepoint`/`rollback_to`/`release` 经活动事务句柄转发，
  `commit()` 显式提交，`rollback()` 显式回滚，未提交即 Drop 时自动尝试回滚；
  savepoint 名必须非空，提交失败时不静默吞错。该适配器不依赖具体数据库驱动，
  也不进入 `dendro-gateway`。
- **Aggregate 原子写入**：IR 契约 `AggregateMutationKind { upsert, delete }`、
  `AggregateWriteRequest`（`aggregate_id`、`root_record_key`、
  `expected_revision?`、`idempotency_key?`、`kind`、`root`、`members`）、
  `AggregateWriteReceipt`（revision/previous_revision/snapshot_id/
  outbox_event_ids/request_digest/replayed）与 `OutboxEvent`。
  `AggregateWriteRuntime::execute(request, access)` 在单个原子提交点前完成全部
  校验：
  - 字段名归一为 canonical field id；未知字段、`writable: false` 或 derived 字段
    写以 `semantic_write_field` 拒绝；write 字段策略（deny 优先、sensitive 需显式
    allow）与 write 行策略拒绝以 `semantic_write_denied` 拒绝；
  - 必填/null 约束违反为 `semantic_write_validation`；成员实体必须是 aggregate
    owned member（含扩展成员）且成员 join 字段必须能与父记录（root 或父成员）
    匹配，否则 `semantic_write_boundary`；
  - 乐观并发：未提供 `expected_revision` 时仅允许新建（`current_revision == 0`）；
    提供时必须严格等于当前 revision；删除必须显式预期 revision 且目标存在
    （`semantic_write_concurrency`/`semantic_write_missing`）；upsert 成功后
    revision+1 并保留 `previous_revision`；
  - 幂等：提供 `idempotency_key` 时计算规范化请求 JSON 的 SHA-256 digest；相同
    key+digest 重放返回原 receipt（`replayed: true`）且不重复写记录/outbox，
    相同 key 不同 digest 以 `semantic_write_idempotency` 拒绝；
  - outbox：每次成功写入/删除在同一原子提交点追加确定性事件 id
    `outbox:<aggregate>:<root_key>:<revision>:<kind>`，事件类型
    `aggregate.upserted` / `aggregate.deleted`，与 record/revision/idempotency
    一起提交；任何校验失败都不改变 records/revisions/idempotency/outbox。
  - 删除按聚合实例边界移除 root+owned members（owned 成员随聚合级联），删除前
    重新评估 root/成员 write 行策略；删除请求携带 root/member payload 时
    fail-closed。
- **持久化 pinned 记录版本载体**：`FileRecordVersionStore` 实现
  `RecordVersionCarrier`，将 `PinnedRecordVersion` 持久化到旁路 sidecar JSON
  （不修改业务表、不执行 DDL）；写入使用 temp+fsync+rename 原子提交，内存状态
  仅在持久化成功后更新。pin 是不可变绑定：相同 `(snapshot_id, content_hash)` 重试
  幂等，不同快照/内容 hash 以 `record version store` 错误 fail-closed；支持
  `record_version`/`record_versions`/`unpin_record` 与重开恢复；损坏 JSON 或
  持久化文件内同 key 冲突在 `open` 时 fail-closed。
- 测试：`dendro-semantic/tests/aggregate_write.rs`、Allium 规范
  `spec/transaction-write.allium` 与 `tests/spec_transaction_write.rs`。

### 10.16 Binding 写计划 lowering 与显式事务执行

- **结构化请求**：IR 契约 `BindingWriteRequest { target, binding_id?, key, values }`
  经 `dendro_parse::lower_binding_write_plan(request, output_dialect, context)` 降低为
  `ParsedWritePlan { target, binding_id, output_dialect, steps }`；每步
  `ParsedWritePlanStep { op, ir_op, entity_id, binding_id, relation, module, root,
  output_dialect }` 包含已验证的 IR module（`std.insert/std.update/std.delete/
  std.upsert`），`emit_sqls()` 输出各步 canonical SQL，`emit_sql()` 以 `;\n` 连接，
  `verify()` 可重跑 verifier。
- **请求语义**：`target` 必须是 Entity（View/Aggregate 只读 fail-closed）；可选
  `binding_id` 必须存在、target 匹配且匹配运行时 scope（`context.scope` 或
  output_dialect scope；显式 scope.dialect 必须等于 output_dialect）；未提供时使用
  provider 的 scoped binding 解析。字段名可为字段 id/name/alias 或
  `<owner>#<field>`；请求中的每个 key/value 字段必须被 plan 至少一个匹配 relation
  的 step 消费，否则 fail-closed；每个 step 只消费映射到其目标 relation 的字段
  （多表共享请求按 relation 过滤）；update/delete/upsert/merge 的 key 值可来自
  `request.key` 或 `request.values`（两者同时提供时必须一致）；upsert/merge 要求
  所有 keys/conflict 字段有值且至少一个非 key 赋值；update 要求至少一个赋值且
  不可改 key 字段；insert/update/upsert/merge 校验 writable/字段 write 策略（deny
  优先、sensitive 需 allow）、标量类型与必需字段；缺失字段若声明 literal default
  则自动写入（非 literal default fail-closed 要求显式值）；不支持的嵌套 JSON 值
  fail-closed。
- **多表 lowering**：每个 step 以该 step 目标 relation 过滤后的合成语义扫描解析
  直接物理列，生成 `std.insert`/`std.update`/`std.delete`/`std.upsert`（upsert 与
  merge 均 lower 到 `std.upsert`，原 op 保留为 `semantic.write.plan.op`）；
  `semantic.object_id`/`snapshot_id`/`binding_id`/`policy.*`/`semantic.write.step_index`
  等 provenance 附加在 DML op；write row policy 对 insert/upsert/merge 通过
  `std.filter` 投影 input 注入，对 update/delete 与 key predicate 以 `std.logic AND`
  合并；native RLS attestation 行为沿用 DML 规则（PG attested+covered 时跳过语义
  过滤并复制 `pg.rls.*` attrs，其余 fail-closed）；若某 step 的 row policy 条件引用
  了该目标 relation 上不存在的字段（例如 base 字段上的行策略应用到 joined extension
  relation），lowering fail-closed 而不是生成错误的未过滤/不可执行 SQL。
- **upsert/merge emit**：`std.upsert` 由 `dendro-parse/src/emit_ir.rs` 按输出方言发射：
  PG/SQLite/DuckDB 为 `INSERT ... ON CONFLICT (conflict_cols) DO UPDATE SET col =
  EXCLUDED/excluded.col ...`，MySQL 为 `INSERT ... ON DUPLICATE KEY UPDATE col =
  VALUES(col) ...`；带 write row policy 时插入部分为
  `INSERT ... SELECT cols FROM (SELECT expr AS col) AS __dendro_insert WHERE pred`
  （再追加 conflict/duplicate 子句）；缺 table/columns/conflict/update columns 时
  emitter fail-closed。
- **显式事务执行**：多步 plan 生成的是按序语句列表，调用方必须用
  `SemanticTransaction::begin(executor)` 显式逐条 `execute` 并 `commit()`，任一步失败
  时 `rollback()`（或未提交 Drop 自动回滚）；`tests/binding_write_plan.rs` 用可回滚
  mock executor 验证 commit 后全部语句可见、第二步失败时第一步不进入 committed 状态
  且 log 为 begin/execute/execute/rollback（无 commit）；任何 lowering 校验/策略失败
  在产生事务/语句之前 fail-closed。
- 测试：`dendro-semantic/tests/write_plan_compile.rs`（多步/legacy 规范化、字段/关系/
  conflict/assignments/writable/直接列映射校验与负面用例）、
  `tests/binding_write_plan.rs`（多 relation upsert/merge/update/delete lowering、
  SQLite/PG/MySQL/DuckDB emit、literal default、类型/必需/字段策略/请求相关性 fail-
  closed、joined relation row policy fail-closed、显式事务 commit/rollback）、Allium
  `spec/write-plan-lowering.allium` 与 `tests/spec_write_plan_lowering.rs`。

### 10.17 迁移批量执行、断点续跑与失败回滚编排

- **批处理执行器**：`dendro_semantic::FileMigrationBatchStore`（
  `dendro-semantic/src/migration_batch.rs`）以
  `MigrationBatchOptions { batch_size, failure_policy: pause|rollback,
  max_batches? }` 对 `MigrationRecord[]` 分批调用 `execute_migration`。
  `batch_size` 与 `max_batches`（若提供）必须 >= 1（`semantic_migration_batch`）；
  输入先经 `normalize_migration_records` 全局校验重复/未知实体/字段并按
  `(entity, record_key)` 排序，使批边界不受调用方记录顺序影响；每批变换与单条
  记录独立，最终 `MigrationOutcome.records` 与 `receipt`（steps affected 累加、
  transformed count、排序输出 JSON 的 SHA-256 `output_digest`）与一次性
  `execute_migration` 完全一致，并通过 `validate_migration_receipt`。
- **持久化 checkpoint**：目录内 `migration-checkpoint.json`（
  `MIGRATION_BATCH_FORMAT_VERSION = 1`）原子 temp+fsync+rename 保存
  `MigrationBatchProgress` 及内部状态：`migration_id`（previous/next snapshot
  id+content hash、规范化 actions digest、规范化输入 records digest、batch_size
  的 SHA-256）、`total_records/total_batches/completed_batches/processed_records`、
  `staged_records`、逐步 affected 累加、`status ∈
  running|paused|completed|failed|rolled_back`、可选 `failure` 与完成后的
  `receipt`；`staged_digest` 为当前 staged records 的 SHA-256。`drafts`/迁移状态
  损坏、未知版本、计数/staged 不一致、完成状态缺 receipt 等以
  `semantic_migration_checkpoint` fail-closed；目录下 `migration.lock`
  PID 跨进程锁（stale `/proc` 恢复 + RAII 释放）使并发执行显式失败
  `semantic_migration_locked`。
- **暂停与断点续跑**：每次完成一个 batch 即原子写 checkpoint 并追加审计；
  `max_batches` 达到而仍有剩余批次时持久化 `paused` 并返回
  `MigrationBatchOutcome { status: Paused, batches_executed, resumed_from_batch,
  progress, outcome: None }`；此时 `run` 拒绝覆盖 checkpoint
  （`semantic_migration_checkpoint`），`resume(previous,next,actions,records,
  options)` 严格校验 checkpoint 身份（快照 id/content hash、actions digest、输入
  digest、batch_size），不匹配 fail-closed 且不改 checkpoint；匹配时从
  `completed_batches` 继续执行并返回 `resumed_from_batch`。已完成的 checkpoint
  对 `run`/`resume` 幂等重放（`batches_executed = 0`，返回相同 `MigrationOutcome`，
  追加 `replayed` 审计），不重复提交 target；无 checkpoint 调用 `resume` 报
  `semantic_migration_checkpoint`。
- **失败/回滚与 target 提交**：`migration-target.json` 仅在全部批次完成并生成
  合法 receipt 后原子替换（JSON `MigrationRecord[]`）；任何失败/暂停/回滚都不
  修改已有 target。某批 `execute_migration` 失败时：
  - `failure_policy: pause`：checkpoint 保留已完成 staged 进度并持久化
    `status = failed`、`failure = error.message`，返回原错误；可后续 `resume`
    （重试失败批次，不重做已完成批次）或 `rollback`；
  - `failure_policy: rollback`：追加 `failed`/`rollback` 审计、删除 checkpoint
    丢弃 staged 进度、保持 target 不变并返回原错误；
  - 显式 `rollback()` 仅允许非 `completed` checkpoint：返回 `progress` 副本
    （`status = rolled_back`）、原子删除 checkpoint、追加 rollback 审计、保持
    target 不变；无 checkpoint 返回 `None`；已完成迁移拒绝 rollback
    （`semantic_migration_checkpoint`）。
- **审计持久化**：`migration-audit.jsonl` 追加 JSONL 事件
  `MigrationBatchAuditEvent { action, migration_id, batch_index?, completed_batches,
  processed_records, status, message? }`，记录 `started`、每批
  `batch_completed`、`paused`、`failed`、`rollback`、`completed`、`replayed`；
  `audit_log()` 读出事件列表，损坏行 fail-closed。
- 测试：`dendro-semantic/tests/migration_batch.rs`（暂停/重开/续跑最终 outcome
  与一次性 execute 相等、幂等重放、checkpoint 身份/batch_size/input/actions 冲突、
  显式 rollback 与 target 保留、pause/rollback 失败策略与审计顺序、live lock
  fail-closed）、`spec/migration-batch.allium` 与 `tests/spec_migration_batch.rs`。

### 10.18 聚合删除策略与双写/切读/回滚切换编排

- **聚合删除策略**（`AggregateWriteRuntime` 删除路径）：
  - root `deletePolicy: cascade`（默认）：执行成员各自 deletePolicy（`cascade`
    移除 member rows、`restrict` 在存在 member rows 时以
    `semantic_write_delete_restricted` 拒绝、`soft_delete` 标记并保留），全部通过后
    物理移除聚合记录；outbox `aggregate.deleted` payload 带
    `delete_mode: "physical"`；
  - root `deletePolicy: restrict`：只要 owned member rows 存在即
    `semantic_write_delete_restricted` 拒绝且状态/outbox 不变；无 member rows 时物理
    删除 root 记录；
  - root `deletePolicy: soft_delete`：保留聚合记录，把 root `softDeleteField` 设为
    `softDeleteValue`（默认 `true`），成员按 member deletePolicy 处理（cascade 移除、
    restrict 阻止、soft_delete 保留并标记 member 字段）；`AggregateWriteOutcome.record`
    返回软删除后的记录，revision 递增，outbox `aggregate.deleted` payload
    `delete_mode: "soft"`；标记字段写入必须 `writable`、非 derived、通过字段 write
    策略（sensitive 需 allow）与候选行 write 行策略，拒绝以
    `semantic_write_denied`/`semantic_write_delete_policy` fail-closed 且不产生部分
    修改；
  - 删除/软删除与其他 Aggregate 写入共享单原子提交点（records/revisions/idempotency/
    outbox 一起提交），任何校验/策略失败不改变状态；测试见
    `dendro-semantic/tests/aggregate_delete_policy.rs` 与
    `spec/aggregate-delete-policy.allium`。
- **双写/切读/回滚切换编排**（`dendro_semantic::CutoverOrchestrator`，
  `dendro-semantic/src/cutover.rs`）：
  - 阶段机：`SourceOnly`（读写仅 source）→ `DualWrite`（读 source、读写
    source+target 双写）→ `CutRead`（读 target、写/删仍双写以保留回滚能力）→
    `Completed`（读写/删除仅 target、source 退休）；`DualWrite|CutRead` 可
    `rollback` 进入 `RolledBack`（读写/删除回到 source，target 保留供审计）；
    非法阶段转换以 `semantic_cutover_state` fail-closed；每次成功转换记录
    `CutoverTransition { from, to, reason? }`。
  - 一致性门禁：`cut_read()` 要求 source/target 记录集合（entity/record_key/fields）
    完全一致，否则 `semantic_cutover_inconsistent` 且阶段保持 `DualWrite`；
    `cut_read_with_migration(previous, next, actions)` 先用显式
    `execute_migration` 把 source 记录转换为目标快照形态，再与 target 比较，可用于
    迁移后切读验证并记录 `reason: "migration_verified"`。
  - 双写原子补偿：`write`/`delete` 在 DualWrite/CutRead 下先记录 source 旧值，
    写/删 source 后写/删 target；若 target 返回错误（`semantic_cutover_target`），
    按旧值恢复（重写或删除）source，保持阶段与两侧数据不变后返回原错误；若补偿也
    失败以 `semantic_cutover_rollback` fail-closed。
  - 目标抽象：`CutoverTarget` trait（read/list/write/delete，要求单记录 write/delete
    失败不改状态）；提供 `MemoryCutoverTarget`（可注入 write/delete 失败）与
    `FileCutoverTarget`（JSON sidecar atomic temp+rename，无 DDL）；测试见
    `dendro-semantic/tests/cutover.rs`、`spec/cutover.allium`。

### 10.19 事务固定 snapshot 与组合 Provider 参考实现

- **固定事务快照**：IR 契约 `TransactionSnapshotPin { snapshot_id, content_hash,
  epoch }`。`FixedSnapshotSemanticProvider::begin(Arc<dyn SemanticProvider>)` 在事务
  开始时捕获 base provider 的 active snapshot 与 epoch 并冻结：`epoch()` 返回固定
  epoch，`active_snapshot()` 始终返回固定快照，`resolve_relation`/
  `resolve_relation_in_scope` 使用固定快照；`snapshot(id)` 对固定 snapshot id 返回
  固定快照、对其他历史 id 仍可委托 base 读取历史快照；
  `resolve_relation_at_snapshot` 使用历史快照结构 + **事务固定快照**的当前策略
  （base 后续激活切换不会改变历史 pinned 记录读取所用的当前策略）。
  `begin_at(base, snapshot_id)` 可显式固定指定历史快照；缺失/空 snapshot 以
  `semantic_provider_composition` fail-closed。
- **组合语义 Provider**：`CompositeSemanticProvider::new(Vec<SemanticProviderLayer
  { name, provider }>)` 要求层非空、名称非空且唯一；`resolve_relation`/
  `resolve_relation_in_scope` 查询所有层，多个层返回完全相同的 `ResolvedSemanticRelation`
  时接受，不同解析以 `composite semantic provider conflict` fail-closed（禁止隐式
  遮蔽）；`snapshot(id)` 在多层返回相同快照时接受、不同内容冲突；`active_snapshot`
  取第一个有 active 快照的层；`semantic_names` 为各层并集；`epoch` 按层 epoch 确定性
  混合（任一层 epoch 变化即改变）；`pin_transaction()` 对每层调用
  `FixedSnapshotSemanticProvider::begin` 并返回 `PinnedCompositeSemanticProvider
  { provider, pins: Vec<(layer_name, TransactionSnapshotPin)> }`，事务内所有层
  （包括扩展语义层）都固定快照且保留历史读取。
- **文件语义 Provider**：`StorageSemanticProvider { adapter: SemanticStorageAdapter,
  scope }` 每次 `active_snapshot`/`resolve_relation` 跟随存储文件 active 指针（与
  snapshot-bound `active_provider` 不同），`epoch` 取 active record epoch，`snapshot(id)`
  可加载历史不可变快照；文件读取 hash 校验/无 DDL 语义沿用 §10.5。
- **组合观测 Provider**：`CompositeObservabilityProvider::new(Vec<
  ObservabilityProviderLayer>)`（层名非空唯一）；`capabilities` 合并：server_version
  取首个 Some、其余布尔能力按 OR；`settings`/`server_status` 按层顺序合并（先层优先，
  保留不同 key）；`relation`/`index`/`query_observation`/`latest_profile`/`feedback`
  先层命中优先；`relations`/`indexes` 聚合各层并按对象/index 去重（先层优先）；
  `sessions`/`locks`/`query_observations` 聚合；`epoch` 按层确定性混合。
- **运行时组合包**：`RuntimeProviderComposition { metadata: Arc<dyn MetaProvider>,
  observability: Arc<dyn ObservabilityProvider>, semantic: Arc<
  CompositeSemanticProvider> }`（`new` 或 `with_single_semantic`）；
  `begin_transaction()` 返回 `RuntimeProviderTransaction`（固定语义层 pins、
  metadata/observability shared、`rewrite_context()` 生成携带固定语义 provider 的
  `RewriteContext`）；物理 metadata 仍优先于语义回退（现有 `CompositeCatalog` 组合
  introspect base + YAML/TOML 文件 overlay，文件只追加 ext/checks/value_types，不覆盖
  物理结构），整个组合路径仅存在于 `dendro-parse`/`dendro-semantic`，不进入
  `dendro-gateway`。
- 测试：`dendro-semantic/tests/provider_composition.rs`（固定快照冻结/历史策略固定/
  显式历史 pin、组合语义层解析/冲突 fail-closed/names 并集/pin 全部层、组合观测能力
  与先层优先/去重/epoch、文件 StorageSemanticProvider 跟随 active 并保留历史）、
  `tests/provider_composition.rs`（物理 introspect + YAML overlay + 文件语义 storage
  + 扩展语义 provider + 组合观测端到端 lowering：事务 A 固定快照在激活切换到 B 后
  仍走旧绑定/旧观测 stats，新事务 B 在 tenant t2 scope 走新增 scoped 绑定，物理表名
  仍优先）、Allium `spec/provider-composition.allium` 与
  `tests/spec_provider_composition.rs`。

### 10.20 字段组级 Binding/extmap 语义

- **IR 契约**：`BindingFieldGroupDef { extension_id, group_id, column?, json_path?,
  join?, fields: BTreeMap<BindingFieldGroupMemberDef { column?, json_path? }> }` 加入
  `BindingDef.field_groups`；`ResolvedSemanticColumn` 增加
  `field_group_id`/`field_group_extension_id`；`ResolvedFieldGroup` 增加
  `binding_id/column/json_path/join`；IR 新增公开辅助 `render_json_path`/
  `combine_json_paths(base?, relative)`（相对路径不得以 `$` 开头，组合后经
  `parse_json_path` 规范化并受 32 段/512 字符上限约束）。
- **编译展开与冲突检测**：`compile_binding` 严格解析 `fieldGroups` 结构/模式/join
  引用并拒绝重复组映射；`validate_bindings` 规范化成员到目标字段 canonical id，
  校验 Extension/target、声明的 field group 与成员覆盖，检测 per-field 冲突与跨组
  重复字段，随后把每个成员展开为完整 `BindingFieldDef`（共享列模式合成完整
  `jsonPath = combine(group.jsonPath, member.jsonPath)`，表列模式合成 `join +
  column`），并保留规范化 `BindingFieldGroupDef`。任何未知/缺失/模式混用/冲突均以
  `semantic_binding` fail-closed，不产生部分快照。
- **解析与 lowering**：组映射解析出的字段与显式 per-field 映射完全等价（包括 View
  展开、复合 JSON 成员推导、策略/脱敏/索引 hint 解析）；`ResolvedSemanticColumn`
  记录 `field_group_id` 与 `field_group_extension_id`，lowering 在 `std.scan` 输出
  per-field provenance 与 field group 元数据（`binding_id/column/json_path/join_id`）。
  带 `jsonPath` 的脱敏投影作用于提取后的字段值（redact 直接替换提取结果为 mask
  值，partial 作用于提取结果），不再对原始 JSON 文档应用 mask。
- **写入与兼容性**：write-plan lowering 支持表列模式组映射的直接列写入与多表
  upsert/merge；共享 JSON 列组映射参与写入时显式 fail-closed（不隐式生成 JSON
  update）。兼容性：新增组映射 `binding_field_group_added` compatible；修改/删除组
  映射 `binding_field_group_changed`/`binding_field_group_removed` breaking，字段
  有效映射变化继续报告 `binding_field_changed`，迁移计划映射对应步骤。
- 测试：`dendro-semantic/tests/field_group_binding.rs`（编译/展开/冲突/兼容性、
  字段策略与 mask）、`tests/field_group_binding.rs`（扫描/View/策略/mask lowering,
  provenance attrs、表列组写入计划与 JSON 组写入 fail-closed）、Allium
  `spec/field-group-binding.allium` 与 `tests/spec_field_group_binding.rs`。

### 10.21 显式 View/字段/扩展表物化与导出投影

- **IR 契约**：`SemanticMaterializationPlan { plan_version, plan_id, plan_hash,
  snapshot_id, content_hash, dialect, target: MaterializationTarget, physical_relation?,
  format: MaterializationFormat, refresh_policy: MaterializationRefreshPolicy, columns:
  MaterializationColumn[], query: MaterializationQuery, row_policies:
  MaterializationRowPolicy[], snapshot_marker: MaterializationSnapshotMarker, audit:
  MaterializationAudit }`，常量 `MATERIALIZATION_PLAN_VERSION =
  "dendro.materialization/v1"`、`MATERIALIZATION_EXPORT_FORMAT_VERSION =
  "dendro.materialization.export/v1"`、snapshot 标记列
  `__dendro_snapshot_id`/`__dendro_content_hash`。目标支持 Entity/View/ExtensionTable/
  Field（`field:<entity>#<field>` 或 `entity:<entity>#<field>`）；格式支持
  `table|json|csv`；刷新策略 `manual|snapshot`。列携带 field_id/output_name/type/
  nullable/sensitive、`masked`/`mask_policy_id`/`mask: FieldMaskDef`；query 记录源
  对象/根 Entity/字段；row_policies 记录适用 read 行策略 id/effect/结构化 condition；
  audit 记录 roles/applied policy ids/mask policy ids/source relation；`plan_id =
  "mat_<plan_hash>"`，hash 为排除 plan_id/plan_hash 后 canonical JSON 的 SHA-256。
- **计划构建（`dendro_semantic::plan_materialization`）**：解析目标与字段（空字段表示
  目标全部列；字段 id/name/alias/typed ref 匹配，未知/重复/歧义 fail-closed），按
  roles 执行字段 read 策略（deny 优先、sensitive 需显式 allow、输出列名需 ASCII
  identifier 且不重复/不与 marker 冲突）、解析 read mask（`mask_for_policies`）、
  收集适用 read 行策略（native_rls 行策略因缺少 SQL attestation fail-closed）、记录
  source relation；`table` 格式要求合法 `physical_relation`（table 或
  schema.table）且 export 格式不得声明。构建/渲染/执行均非 compile/sync/activate
  副作用，不隐式执行 DDL/DML/文件写入。
- **SQL 渲染（`dendro_parse::render_materialization_sql`）**：Entity/View/Field 目标
  经 OQL 入口 `parse_oql_to_ssa` 使用计划快照与 roles lowering（复用字段/行策略、
  脱敏、JSON path mask 修复与索引选择）并 emit 源查询；ExtensionTable 目标按
  显式解析出的物理 binding 结构化渲染列投影；`table` 格式额外生成
  `DROP TABLE IF EXISTS <target>;` 与
  `CREATE TABLE <target> AS SELECT __dendro_src.*, '<snapshot_id>' AS
  "__dendro_snapshot_id", '<content_hash>' AS "__dendro_content_hash" FROM (<query>)
  AS __dendro_src;`（所有标识符按方言安全引用）；`json|csv` 仅输出源查询，
  statements 为空。渲染前校验 plan_version/snapshot/content hash/目标/列/关系形状，
  不匹配 fail-closed；渲染器纯函数不连接数据库。
- **显式 SQL 执行（`dendro_semantic::execute_materialization_sql`）**：仅接受
  `table` 计划与非空语句列表，校验 plan hash，经 `SemanticSqlExecutor` +
  `SemanticTransaction` 显式 begin/execute/commit，任一语句失败自动 rollback 并
  返回诊断；executor 不支持事务时 fail-closed；返回 `MaterializationReceipt`。
- **文件导出执行（`dendro_semantic::execute_file_export`）**：仅接受 `json|csv`
  计划，校验 snapshot 匹配与 plan hash；按计划 row_policies 过滤行（使用快照
  `evaluate_condition`，allow=false / deny=true 剔除），按列 mask 应用脱敏，缺失
  字段写 null，CSV 对嵌套值 fail-closed 并按 RFC 4180 转义；JSON artifact 带
  format_version/plan_id/plan_hash/snapshot_id/content_hash/target/columns/rows
  信封，CSV 带输出列 + `__dendro_snapshot_id`/`__dendro_content_hash` 标记列。
  artifact 与 `.meta.json` sidecar（含 plan hash/snapshot/content/rows/output_digest）
  经 temp+fsync+rename 原子写入，另追加 `.audit.jsonl`（applied/replayed/
  rolled_back）；同 plan/snapshot 重跑返回 `replayed=true` 且不重写 artifact；
  不同计划执行前备份旧 artifact/meta，`rollback_file_export(output, expected_plan_hash)`
  校验当前 meta/digest/plan hash 后原子恢复备份或删除首次导出并返回
  `MaterializationRollbackReceipt`；untracked 文件、损坏/不匹配 state、digest 篡改
  均 fail-closed。
- **CLI**：`materialize-plan`/`export-plan` 仅编译并输出计划 JSON/摘要（诊断输出，
  不执行 SQL 或写文件），支持 `--relation`/`--fields`/`--roles`/`--format`/
  `--refresh`/`--dialect`/`--scope`/`--json`。
- 测试：`dendro-semantic/tests/materialization.rs`（计划/目标/策略/脱敏/hash、JSON/CSV
  导出/filter/marker/audit/sidecar/幂等重放/备份回滚/快照不匹配、SQL executor 事务
  commit/rollback/tamper）、`tests/materialization_projection.rs`（table/export/field/
  extension-table 渲染、策略与 mask 注入、snapshot marker、MySQL 引用、形状/tamper
  fail-closed）、`tests/cli.rs`（materialize-plan/export-plan 诊断输出）、Allium
  `spec/materialization-projection.allium` 与 `tests/spec_materialization_projection.rs`。

### 10.22 Meta schema 版本升级与并发激活 CAS

- **版本与注册表**：`META_SCHEMA_VERSION = 2`（v1 为原始基线，无版本表；v2 新增
  `dendro_semantic_meta_schema`：`id BIGINT PRIMARY KEY, schema_version BIGINT,
  updated_at VARCHAR(64)`）。`ensure_schema_statements()` 包含该表
  `CREATE TABLE IF NOT EXISTS` 以及原有全部元数据表；`SqlMetaStore::ensure_schema`
  仅在检测到全新数据库（快照表缺失）时写入当前版本行，已存在的 legacy v1 数据库
  不会被隐式升级/标记版本，必须显式调用升级执行器。
- **升级计划与兼容校验**：`check_meta_schema_compatibility(from, to) ->
  MetaSchemaCompatibilityReport` 拒绝 0 版本、未来版本（`to > META_SCHEMA_VERSION`）、
  降级（`from > to`）与无支持的升级路径，记录 checks/issues；`plan_meta_schema_upgrade
  (dialect, from, to, applied_at) -> MetaSchemaUpgradePlan` 生成确定性 steps/
  statements（`1 -> 2` 创建版本表并写入版本行，含方言 upsert SQL 与参数；
  `applied_at` 非空），`plan_hash` 为 canonical SHA-256；`from == to` 生成空 steps
  no-op 计划。`validate_meta_schema_data` 读取全部快照与 active 指针：快照文档必须可
  解析、`snapshot_id`/`scope`/`content_hash` 与行一致且重算内容 hash 一致，active 指针
  必须引用同 scope 的已存快照且 `epoch >= 1`，作为迁移前/后数据兼容门禁。
- **升级执行器**：`SqlMetaStore::upgrade_meta_schema(executor, target_version,
  applied_at)` / `upgrade_meta_schema_to_current` 在 `SemanticTransaction` 内读取当前
  版本（缺失版本表/行视为 legacy v1）、校验兼容与 preflight 数据、执行计划语句并
  校验版本行与 postflight 数据（快照/active scope 计数保持不变）；任一步失败
  rollback 且 `semantic_meta_schema` fail-closed；重复执行同目标版本返回
  `MetaSchemaUpgradeReceipt { applied: false, replayed: true, statements_executed: 0 }`；
  `meta_schema_version` 对缺失版本表返回 `None`，升级/同步/激活绝不隐式升级版本。
- **并发激活 CAS**：`ActivationCasExpectation = any|none|epoch(i64)`；
  `SqlMetaStore::activate_snapshot_cas` / `activate_snapshot_with_migration_cas` 在显式
  事务内加载目标快照、当前 active 与 active snapshot，先检测目标已激活的幂等 replay
  （`replayed=true`、不改 epoch），再校验 expectation/兼容性/迁移 receipt；已有 active
  时执行 `UPDATE ... SET snapshot_id=?, epoch=?, activated_at=? WHERE scope=? AND
  epoch=?` 并检查 affected rows == 1，无 active 时使用 plain INSERT（竞争写入
  fail-closed），任何并发竞争以 `semantic_activation_conflict` 回滚且不改变指针；
  成功后 epoch = previous + 1（首次为 1）返回 `ActivationOutcome { activated,
  replayed, previous_epoch, epoch, attempts, ... }`。
- **幂等重试与 sync 集成**：
  `activate_snapshot_idempotent(..., ActivationRetryOptions { max_attempts })` 对
  conflict 做有界重试（`max_attempts >= 1`），重试期间若目标已被并发激活则返回
  `replayed=true`，耗尽仍冲突 fail-closed；`sync_snapshot`/`sync_snapshot_with_migration`
  在 executor 支持事务时经事务 + CAS（`Any`）原子发布并激活，失败 rollback；不支持
  事务的旧 executor 回退 legacy 路径保持兼容；`activate_snapshot`/
  `activate_snapshot_with_migration` 为 CAS API 封装。
- 测试：`dendro-semantic/tests/meta_schema.rs`（版本/计划/hash/兼容报告、fresh
  ensure_schema 标记 v2 与 legacy 不隐式升级、显式升级/重放/损坏数据 preflight/
  dangling active/失败 rollback/future 版本、CAS expectation/replay/冲突回滚/并发重试
  恢复/幂等重放、事务 sync 兼容性与迁移 receipt 授权）、Allium
  `spec/meta-schema-upgrade.allium` 与 `tests/spec_meta_schema_upgrade.rs`。

### 10.23 OData v4 查询协议 lowering

- **入口与契约**：`dendro_parse::parse_odata_to_ssa(target, query, output_dialect,
  context) -> Result<ParsedOdata, String>`；`target` 仅接受语义 Entity/View 名
  （可带 `entity:`/`view:` 前缀，剥离后解析），`query` 为 OData URI query string
  （允许前导 `?`），按 URI query 规则 percent-decode（`+` 视为空格，非法转义爆错）；
  不支持物理表回退或 raw SQL 回放。`ParsedOdata { module, root, output_dialect,
  projected_fields, expanded_collections, count: Option<ParsedOdataCount>, limits,
  effective_limit, keyset: Option<ParsedOdataKeyset> }` 提供 `emit_sql`/
  `emit_exact_sql` 与 `emit_count_sql`；所有表达式/算子落到 `std.*` IR 并经过与
  OQL/SQL 相同的 semantic bind、策略、脱敏、集合 join、index provenance/
  cost selection/rewrite 后处理。`parse_odata_batch_to_ssa` 处理 query-only
  `$batch`（见 §10.27）。
- **支持子集**（OData v4 子集，边界显式 fail-closed）：
  - `$filter`：比较 `eq/ne/gt/ge/lt/le`、逻辑 `and/or/not` 与括号、算术
    `add/sub/mul/div/mod`、`in (v1,...)`、`eq null`/`ne null`（lower 为
    `std.is_null`/`IS NOT NULL`，其它 null 比较拒绝）；字符串函数
    `contains/startswith/endswith`（第二参数必须为字符串字面量，转义 `%`/`_`/`\\`
    后 lower 为 `LIKE ... ESCAPE '\\'`）、`tolower/toupper/trim/length`、`concat`
    (>=2 参数)、`substring(str,start[,len])`（OData 0-based 转 SQL 1-based）；
    属性路径用 `/` 分段（或含点单段），引用字段须通过当前快照字段/策略/scope 校验；
    支持集合 lambda `collection/any(v: v/field <op> literal)` 与 `all(...)`（单比较或
    null 比较，lower 为 `std.collection_predicate` 的 correlated `EXISTS` /
    `NOT EXISTS ... IS NOT TRUE`，详见 §10.27）。
  - `$select`：逗号分隔属性路径或单独 `*`；路径段映射 ASCII 输出别名（多段/含点
    以下划线连接，如 `lines/sku -> lines_sku`），重复/非法别名 fail-closed；无
    `$select` 且无 `$expand` 默认 `*`（受策略保护 scan 的 wildcard fail-closed）。
  - `$expand`：目标 View 已暴露的集合投影列（字段 id 形如
    `<collection>.<field>`）；语法 `collection` 或 `collection($select=f1,f2[;$expand=child(...)])`
    （`$select` 支持 `*` 表示全部，`$expand` 支持嵌套集合展开，最大深度 4），输出为
    扁平别名 `<collection>_<field>` / `<parent>_<child>_<field>` 并复用 View 集合
    LEFT JOIN/策略；未指定 `$select` 时显式投影根列 + expand 集合列；`$select=*`
    不能与 `$expand` 组合；嵌套集合必须满足 parent→child hop 链、未知集合/字段、
    重复/非法别名、其它展开选项或超深度 fail-closed。
  - `$apply`：支持 `filter(<expr>)`（可链式在 groupby/aggregate 之前）、
    `groupby((key1, key2[, key as alias]), aggregate(...))`（key 列表可省略
    aggregate，支持 `value with sum|min|max|average/avg|countdistinct as alias` 与
    `$count as alias`）及 standalone `aggregate(...)`；groupby/aggregate 与 `$select`/
    `$expand`/`$orderby`/`$count=true`/`$skiptoken` 组合 fail-closed，group/aggregate
    后继续变换 fail-closed；`$top/$skip` 可应用于聚合输出，结果仍经策略/索引/代价
    后处理；详见 §10.27。
  - `$orderby`：逗号分隔属性表达式，每项可选 `asc`（默认）或 `desc`；由共享
    lower 校验 scalar/策略。
  - `$top`/`$skip`：非负十进制整数（超出 i64/负数/非数字 fail-closed），映射
    `std.limit` limit/offset；`$skiptoken` 支持 keyset 续页（见 §10.26），不可与
    `$skip` 组合。
  - `$search`：非空全文查询文本，解析为单个目标 SearchIndex（见 §10.24）；按索引
    `lane` 走 DB 原生 `std.search` 或外挂 SearchProvider（返回 keys/scores 并注入主键
    `IN` 过滤），与 `$filter` AND 组合；`$count=true` 的独立查询同样包含搜索谓词；
    空 `$search`、无索引、多索引、未注入/名称不匹配 provider、非法 key/重复 key/
    非有限 score 均 fail-closed。
  - `$count`：仅 `true|false`；`true` 生成独立 `ParsedOdataCount` 查询，仅复用
    目标 + `$filter` + `$search`（不含 `$select/$expand/$orderby/$top/$skip`）lower 为
    `SELECT COUNT(*) AS count ...`；若过滤条件需要集合 join 则显式 fail-closed。
  - 策略/租户/集合/索引复用：行策略注入 filter、字段策略拒绝/敏感校验、
    脱敏仅重写投影，集合 expand 复用 `std.join`/correlation，index hint 解析/代价
    选择/MySQL/SQLite 下推均与 OQL/SQL 相同（修复策略 filter 包装 scan 后未限定字段
    index predicate 提取，使 policy + filter 场景仍可命中物理索引）。
- **不支持形态（fail-closed 列表）**：未知/重复 query option、`$format` 等未实现
  选项、畸形 percent-encoding、非法 `$top/$skip`、`$filter` 非布尔、复合 lambda
  谓词（lambda 内仅支持单比较/null 比较）、未支持函数（含 `has`/动态第二参数
  `contains`）、非法 `$select`/`$orderby`/`$expand`/`$apply` 形状、未知目标/字段/
  集合、嵌套 expand 非 parent→child hop 或超过深度、`$apply` 不支持变换/聚合函数
  或与 select/expand/orderby/count/skiptoken 冲突、策略拒绝与受保护 scan wildcard、
  `$batch` changeset/write/request body/非法 header/边界、
  `$count=true` 集合 join 过滤。
- 测试：`tests/odata_lowering.rs`、`tests/odata_extensions.rs`、`tests/query_governance.rs`
  （filter/select/expand/orderby/top/skip/count/keyset/apply/lambda/nested expand/batch
  与策略/脱敏/集合/索引/限额治理、不支持形态 fail-closed）、Allium
  `spec/odata-lowering.allium`/`spec/odata-extensions.allium` 与对应 spec 测试。

### 10.24 全文搜索（文本声明、能力矩阵、DB 原生 / 外挂 Provider）

- **声明**：新增 `SearchIndex`（别名 `Search`）：
  ```yaml
  apiVersion: dendro.semantic/v1
  kind: SearchIndex
  id: orders_search
  target: entity:sales.order        # 或 view:<id>
  fields: [order_no, note]          # 规范字段 id/别名或 <kind>:<id>#<field>
  lane: db_native                   # db_native（默认）| external
  provider: memory                  # lane=external 必填；db_native 禁止
  language: simple                  # 默认 simple，安全 token
  ```
  编译校验 target 为存在 Entity/View，字段非空/唯一/可解析到目标字段（含扩展
  字段与 View 暴露字段），拒绝 boolean 等非可搜索类型；错误码 `semantic_search`；
  provenance 记录 `search_index:<id>`；快照类型 `SemanticCatalogSnapshot.search_indexes`
  及查询 `search_index(reference)` / `search_indexes_for_target(target)`。
  兼容性：新增 index 为 compatible（`search_index_added`），修改目标/字段/lane/
  provider/language 为 breaking（`search_index_changed`），删除为 breaking
  （`search_index_removed`），并生成显式 migration step（不隐式 DDL）。
- **IR 契约与能力**：`dendro-ir` `SearchLane { db_native, external }`、
  `SearchCapability { dialect, native_fulltext, external_provider }`、
  `search_capability_matrix()`（PG/MySQL native+external，SQLite/DuckDB 仅 external）、
  `resolve_search_lane(dialect, requested, external_provider_available)` 对不支持组合
  fail-closed；`SearchProvider` trait（`provider_name`、`capabilities`、`search`）与
  `SearchRequest`/`SearchHit`/`SearchResponse`、`SearchProviderCapabilities`；
  表达式 op `std.search(fields..., query, language?) -> !bool` 已注册，capability
  表 PG/MySQL 为 native、SQLite/DuckDB 为 unsupported。
- **DB 原生 lowering/emit**：`std.search` 在 PG 渲染为
  `to_tsvector(lang, coalesce(cast(field as text), '') || ...) @@ plainto_tsquery(lang, query)`；
  MySQL 渲染为 `MATCH(col...) AGAINST ('query' IN NATURAL LANGUAGE MODE)`，要求操作数
  为同一关系别名的直接字段且仅支持默认 `simple` language；SQLite/DuckDB emit 明确
  fail-closed 并提示改用 external Provider。OQL 新增 `SEARCH(field, ..., 'query'
  [, 'language'])` 表达式 lowering 到 `std.search`；OData `$search` 复用同一路径。
- **外挂 Provider 与策略/租户集成**：external lane 必须由 `RewriteContext`
  `with_search_provider` 注入且 `provider_name` 与声明匹配；调用前按目标当前 read
  policy 校验所有索引字段（deny 优先、sensitive 需 allow，违规在调用 provider 前
  失败）。`SearchRequest` 携带 index/target/query/fields/language/roles/tenant/
  deployment/provider；`limit=None, offset=0` 由本地语义查询应用 policy 后分页。
  Provider 只返回 `SearchHit { record_key, score }`；lowering 校验 provider 名称、
  非空唯一 key、有限 score，将 key 按目标 root Entity 单列主键类型转为 typed literal
  并构造 `std.in_list`（无 hit 为 `false`），与 `$filter` AND；最终 SQL 仍经过完整
  语义扫描/绑定 scope/行策略/脱敏/tenant 过滤，主键缺失或复合主键、key 非法均
  fail-closed。
- **参考实现**：`dendro_semantic::MemorySearchProvider` / `MemorySearchDocument`
  提供确定性内存外挂 Provider：按 index_id 与 tenant/deployment 精确隔离，query
  token 化后全 token 匹配，score 为出现次数，按 score desc + record_key 排序，
  支持 offset/limit 与 total；重复文档/非法请求/ provider 名称不匹配 fail-closed。
- **测试**：`dendro-semantic/tests/search.rs`（编译/规范字段/错误/兼容性/migration、
  MemorySearchProvider 排序分页租户隔离与 fail-closed）、`tests/fulltext_search.rs`
  （PG/MySQL native SQL 与 policy/mask/count、SQLite/DuckDB native fail-closed、
  OQL SEARCH、external key filter + tenant binding scope + policy/mask/count、
  missing/mismatch provider、非法 key/重复 key/无 hit、字段策略拒绝/敏感拒绝、缺失/
  多索引、View target 与 OData 集成）、Allium `spec/fulltext-search.allium` 与
  `tests/spec_fulltext_search.rs`。

### 10.25 OpenAPI / 声明式 UI 元数据投影

- **入口与契约**：`dendro_aef::api_projection` 定义唯一中立契约类型
  （`ApiProjection`/`ApiProjectionOptions`/`ApiResourceProjection`/
  `ApiFieldProjection`/`ApiValueSchema`/`ApiPolicyProjection`/
  `ApiMaskPolicyProjection`/`ApiCollectionProjection`/`ApiDictionaryProjection`/
  `ApiStateMachineProjection`/`ApiSearchIndexProjection`/`ApiTypeProjection` 与
  `UiMetadataProjection`/`UiResourceProjection`/`UiFieldProjection`/
  `UiSectionProjection`/`UiCollectionProjection`/`UiOptionProjection` 及枚举
  `ApiResourceKind`/`ApiSchemaKind`/`UiControlKind`）。`dendro-semantic` 提供
  `build_api_projection(snapshot, &ApiProjectionOptions { locale, route_prefix })`、
  `api_projection_hash`、`validate_api_projection`、`render_openapi_document`/
  `render_openapi_json`、`render_ui_metadata_json`。投影是显式纯函数，不是
  compile/load/activate/sync 的副作用；只含语义元数据，绝不读取/输出物理
  relation/column、“SELECT”等 raw SQL 或 gateway/wire 逻辑（清空 snapshot.bindings
  后生成的投影与原始投影完全一致）。
- **内容寻址与校验**：`projection_version = "dendro.api-projection/v1"`、
  `openapi_version = "3.1.0"`、`ui_version = "dendro.ui-metadata/v1"`；`projection_hash`
  为清空 `projection_id`/`projection_hash` 后 canonical JSON 的 SHA-256，`projection_id
  = "api_<hash>"`；校验拒绝版本不匹配、空 snapshot/content/locale/id/hash、非规范
  route_prefix（需以 `/` 开头、无 `//`/`..`/`?`/`#`、无尾随 `/`）、重复
  object_id/schema_name/operation_id/route、重复字段/集合输出名、空字段资源、悬空
  type_ref、search/expand 能力与元数据不一致、UI 空 sections/悬空 field_ids 及 hash
  篡改。
- **资源与字段投影**：所有 Entity 与 View 生成稳定资源（`route` 为
  `<prefix>/entities/<id>` 或 `<prefix>/views/<id>`，`schema_name`/`operation_id`
  由 kind+id 清洗派生；清洗后冲突 fail-closed）。Entity 字段包含 base + 未
  tombstoned 扩展字段并保留 `extension_id`/deprecated/fieldGroups；View 按
  `select`（空或含 `*` 为全 target 字段，否则显式 root 字段/别名）、`exclude`、
  View 自有 derived fields、target View extensions 与 Aggregate collection 展开
  （`<collection>.*` 或 `<collection>.<field>`、`as` 前缀/别名、`exclude` 过滤）
  生成只读 root/collection 字段并校验输出名唯一；`ApiValueSchema` 映射内置/声明
  struct/enum/dictionary 类型（format/max_length/type_ref/dictionary_id/enum/
  properties/required/nullable/items），字段保留 constraints/annotations/labels/
  本地化 title/required/read_only/derived/sensitive/deprecated/aliases 与
  access（policy_ids/allow/deny/masks 含 policy roles/mask）。
- **策略/字典/状态机/搜索/类型**：资源收集其自身及 root Entity/Aggregate 的 policies
  （含 condition/effect/actions/roles/mask/lane），字段 access 反映 read allow/deny/mask
  provenance；`dictionaries` 输出本地化 label/labels/items（enabled/sort_order/parent/
  attributes）；`state_machines` 输出 states/transitions；`search_indexes` 输出
  index targets/fields/lane/provider/language；`types` 输出 struct/enum Type schema；
  `query` 能力反映 OData 子集（`$filter/$select/$orderby/$top/$skip/$count/
  $skiptoken`，按需 `$search`/`$expand`）。
- **OpenAPI/UI 渲染**：OpenAPI 3.1 文档包含 info snapshot/projection/locale 扩展、
  paths GET 查询操作（operationId/tags/query parameters 含 `$filter/$select/$orderby/
  $top/$skip/$skiptoken/$count` 及按需 `$search/$expand`、200 `{value:[...],
  @odata.count}` 与 400/403 错误响应）、components.schemas（资源对象 schema + 声明 Type schema，
  字段 readOnly/enum/format/anyOf-null/$ref 与 `x-dendro-*` 字段/策略/脱敏/约束/
  集合 provenance）、`x-dendro-dictionaries`/`x-dendro-state-machines`/
  `x-dendro-search-indexes`；UI metadata 输出跨 locale 的字段控件（text/textarea/
  number/money/unit/checkbox/date/date_time/time/select/json/object/unknown）、
  options（dictionary/enum）、required/read_only/sensitive/masked/searchable/
  state_machine_id/field_group_id/policy_ids、分组 sections（main + extension
  fieldGroups）与 collections 表单列；两份 JSON 渲染均确定性可复现。
- **CLI**：`dendro-semantic api-projection <dir> [--scope S] [--locale L]
  [--route-prefix P] [--openapi | --ui | --json]`；默认输出摘要行，`--openapi`
  输出 OpenAPI 3.1 JSON，`--ui` 输出声明式 UI metadata JSON，`--json` 输出中立
  `ApiProjection` JSON；`--openapi`/`--ui` 互斥且不可与 `--json` 组合。
- **测试与规范**：IR `tests/api_projection.rs`、`spec/api-projection.allium`；
  `dendro-semantic/tests/api_projection.rs`（资源/字段/策略/脱敏/字段组/集合/字典/
  状态机/搜索/类型/本地化/清空 bindings 等价、OpenAPI/UI 渲染确定性且无物理名/
  raw SQL、无效选项与篡改/重复 schema fail-closed）与 CLI 测试；Allium
  `spec/api-projection.allium` 与 `tests/spec_api_projection.rs`。

### 10.26 keyset / 游标分页与查询安全治理

- **IR 契约**：`dendro_aef::query_governance` 是唯一契约源：
  - `SortDirection { asc, desc }`、`KeysetOrderKey { field, direction }`、
    `KeysetCursorValue { null, bool, int, number, text }`、
    `KeysetCursorPayload { version, snapshot_id, content_hash, object_id, order,
    filter_fingerprint, scope, values }` 与 `KeysetCursorBinding`。
  - `encode_keyset_cursor`/`decode_keyset_cursor` 输出不透明
    `dck1.<base64url-json>.<checksum>`（SHA-256 截断校验）；结构校验拒绝空/重复
    order key、order/value 数量不匹配、NULL 边界值、非法 numeric literal（禁止
    blank/NaN/Inf/SQL 尾部内容），绑定校验拒绝跨 snapshot/content hash/target/
    scope/filter/search/order 重放；`query_filter_fingerprint` 对规范化 filter/search
    文本做 SHA-256。
  - `QueryLimits { timeout_ms?, max_rows?, max_bytes?, max_page_size? }`（配置值必须
    > 0）、`QueryCancelToken` 协作取消、`QueryGovernanceError { kind, limit,
    observed, message }` 与稳定错误码 `query_timeout`/`query_max_rows`/
    `query_max_bytes`/`query_max_page_size`/`query_cancelled`；`QueryStreamPage
    { rows, bytes, has_more, next_cursor? }`（`has_more=true` 必须有非空
    next_cursor）；`QueryGovernor` 以显式 `now_ms` 跟踪 rows/bytes/pages/deadline，
    `QueryStreamSink::on_page` 提供流式消费契约；`QueryGovernanceContract` 聚合
    `dendro.query-governance/v1`。
- **RewriteContext 集成**：`RewriteContext` 新增 `query_limits`/`cancel_token` 字段与
  `with_query_limits`/`with_cancel_token` builder；OQL/OData lowering 开头与结束检查
  取消（`query_cancelled`）并校验 limits（零值 fail-closed）；`ParsedOql` /
  `ParsedOdata` 携带 `limits` 与 `effective_limit`。
- **限额语义**：`max_rows` 拒绝显式请求超过上限（`query_max_rows`）；未显式 limit 时
  自动注入 `max_rows` 作为 `std.limit`（`effective_limit` 反映）；OData
  `max_page_size` 额外拒绝 `$top` 超限（`query_max_page_size`）并在未给 `$top` 时注入
  页面上限（与 `max_rows` 取较小值）；`timeout_ms`/`max_bytes` 由 `QueryGovernor`
  在执行/流式分页期间按显式时钟与页面字节/行计数强制（解析层不生成方言专用 SQL
  超时或 raw SQL hint）。count 查询忽略 keyset cursor 与分页，仅统计 filter/search
  下的总行数。
- **OData `$skiptoken` keyset 分页**：
  - 要求目标 row query 提供非空 `$orderby`；每个 order 项必须是直接 scalar 字段路径、
    非可空（nullable 字段 fail-closed）、无重复、非 collection 投影、类型支持
    keyset（bool/integer/number/text、enum/dictionary 视作 text；struct/json/binary
    fail-closed），且必须包含目标 root Entity 声明的主键字段作为稳定 tie-breaker；
    不满足时带 `$skiptoken` 请求显式 fail-closed；无 token 的首屏仍允许非稳定排序
    但 `ParsedOdata.keyset` 为 `None`。
  - `ParsedOdata.keyset: Option<ParsedOdataKeyset { object_id, snapshot_id,
    content_hash, order, filter_fingerprint, scope, current_values }>`；调用方用
    `encode_next_cursor(values)` 按 order 顺序签发下一页 token；scope 绑定包含
    dialect/deployment/tenant。
  - 续页解码校验 token 完整性/绑定与每个 cursor value 与字段类型匹配，然后生成
    lexicographic keyset 谓词（asc 用 `>`、desc 用 `<`；多键按
    `(k1 cmp v1) OR (k1 = v1 AND k2 cmp v2) ...` 展开）并 AND 到 `$filter`/全文搜索
    谓词，同时仍经过 semantic scan、字段/行策略、脱敏与 tenant binding；与 `$skip`
    组合、空 token、缺失/不稳定 `$orderby`、缺失主键、nullable/重复/不支持字段、
    token 篡改、filter/search/order/scope/snapshot 不匹配、值类型不匹配均 fail-closed。
- **测试与规范**：IR `tests/query_governance.rs`、`spec/query-governance.allium`；
  `dendro-parse/tests/query_governance.rs`（OData 首屏/续页 cursor 签发/解码/多键
  prediate/策略行过滤/count 忽略 cursor/SQLite 同契约、filter/order/scope/tamper/
  type/skip/order 稳定性 fail-closed、OData/OQL max_rows/max_page_size/默认 cap/
  零值/取消、QueryGovernor 流式页面 rows/bytes/timeout/cancel 治理）、Allium
  `spec/query-governance.allium` 与 `tests/spec_query_governance.rs`，以及
  `dendro-parse/src/lowering/governance.rs` 共享实现。

### 10.27 OData 扩展形态（`$apply` / lambda / 嵌套 `$expand` / `$batch`）

- **`$apply` 变换**：解析链式 `/` 变换，支持任意数量前置 `filter(<OData filter>)`
  与至多一个 `groupby((keys), aggregate(...))`/`aggregate(...)`，其后不再允许其他
  变换。group key 支持直接字段路径（可选 `as alias`，别名默认末段），aggregate 支持
  `path with sum|min|max|average|avg|countdistinct as alias` 与 `$count as alias`；
  输出名必须唯一合法。lowering 生成 `std.scan` → filter 链（外层 `$filter`+`$search`
  与 `$apply` filter  predicates）→ `std.aggregate`（structured `keys_len`/`aggs.*`/
  `aggs` SSA 索引，`std.function` SUM/AVG/MIN/MAX/COUNT [DISTINCT]/COUNT(*)）→
  `std.project`（key/agg aliases）→ 可选 `std.limit`，再经过共享 semantic field/
  策略/索引/代价 pass；空 group keys 的 aggregate 不生成 GROUP BY；仅含 filter 的
  `$apply` 归一化为普通 query filter。groupby/aggregate 与 `$select`/`$expand`/
  `$orderby`/`$count=true`/`$skiptoken` 组合、复杂路径/collection/JSON 字段、未知
  aggregate 函数或变换（如 `compute`）均 fail-closed。
- **集合 lambda**：`$filter` 支持 `collection/any(v: v/field <op> literal)` 与
  `all(...)`（也可 `v/field eq/ne null`），collection 路径支持单跳与嵌套路径
  （须匹配 View 已解析的 collection hop 名，如 `lines/notes/any(...)`）。lowering
  校验 member field 存在、非 sensitive 无 allow/deny 策略，然后构造
  `std.collection_predicate` IR 节点（parent-key operands + structured attrs：
  `quantifier` `any|all`、`operator`、`field`、`literal_kind`/`literal_value`、
  `member.*`/`hop.*` join metadata，绝不存 raw SQL）；emitter 渲染 correlated
  `EXISTS (SELECT 1 ...)`，`all` 渲染 `NOT EXISTS (... AND ((pred) IS NOT TRUE))`
  保留 NULL 三值语义。支持单比较（另一侧为 typed literal）或 null test；复合谓词、
  未知/未暴露 collection、未知字段、sensitive 无 allow、deny policy、错误类型值、
  多跳 collection metadata 缺失均 fail-closed。`std.collection_predicate` 注册为
  std op，PG/MySQL/SQLite/DuckDB capability 均 native。
- **嵌套 `$expand`**：解析 `$expand=parent($select=...;$expand=child($select=...))`
  递归展开（最大深度 4，重复 `$expand`/`$select` 或未知/非 `$select`/`$expand` 选项
  fail-closed）。每个 child 必须是目标 View 已解析 collection hop 链上的直接子集合
  （parent 出现在 child hops 倒数第二项），复用对应多跳 View LEFT JOIN 列，输出扁平
  别名 `<parent>_<child>_<field>` 并检查全局输出名唯一；
  `ODataExpandedCollection { collection, fields, children }` 递归暴露此结构。
  非 child hop、未知集合/字段、深度超限、重复别名或输出名冲突 fail-closed。
- **`$batch`**：新增 `dendro_parse::parse_odata_batch_to_ssa(batch_body, content_type,
  output_dialect, context) -> Result<ParsedOdataBatch, String>`，解析
  `Content-Type: multipart/mixed; boundary=...`（支持 quoted boundary，校验
  boundary 字符/长度）的 query-only batch 子集：
  `ParsedOdataBatch { boundary, parts: Vec<ParsedOdataBatchPart { content_id, target,
  query, parsed }> }`；每个 part 必须 `Content-Type: application/http`、
  `Content-Transfer-Encoding: binary`（如给）、可选 `Content-ID` 且全局唯一，请求行
  仅 `GET <relative-target> HTTP/1.1`（拒绝绝对 URL/`//`），允许 `OData-Version: 4.0`
  与接受 `application/json` 的 `Accept`，拒绝 request body、未知 part/request
  headers、changeset `multipart/mixed`、非 GET 方法、非 HTTP/1.1、畸形/缺失闭边界、
  non-empty epilogue、空 batch、重复 Content-ID 与超过
  `ODATA_BATCH_MAX_PARTS=64` 个 part；每 part 复用 `parse_odata_to_ssa`，享受相同
  语义策略/脱敏/租户/limits/cancel/keyset/apply/lambda 能力；批量解析不启动 HTTP
  服务、不改变 gateway（gateway 仍只 wire）。CLI 暂无 batch 命令；调用方从协议层/
  应用层传入 body 与 Content-Type。
- **测试与规范**：`tests/odata_extensions.rs`（apply groupby/aggregate/filter/
  countdistinct/keys-only/limit/policy 与 fail-closed 组合、lambda any/all/null/
  nested hop/策略 sensitive 拒绝与 fail-closed、nested expand 扁平 alias/joins/
  fail-closed、batch 正例/全部 fail-closed 形态）、Allium
  `spec/odata-extensions.allium` 与 `tests/spec_odata_extensions.rs`，IR
  `tests/collection_predicate.rs`。

### 10.28 外挂搜索引擎适配与索引同步运维

- **真实 HTTP/JSON 适配器**：`dendro-semantic` 新增
  `ElasticsearchSearchConfig` / `ElasticsearchSearchProvider`（实现
  `dendro_aef::search::SearchProvider`），面向 Elasticsearch 兼容 HTTP API：
  - Config：`provider_name`、`base_url`（仅 `http://`；`https://` 无 TLS 驱动显式
    fail-closed，不回退明文）、`timeout_ms`、`max_response_bytes`、`default_limit`、
    保留字段名（`record_key`/`tenant`/`deployment` 可配置）、可选 `auth_header`
    （Debug 脱敏，不泄漏令牌）；连接/读/写超时与响应大小上限 fail-closed，支持
    Content-Length 与 chunked 响应解码。
  - `search`：校验 provider 名/query/fields/limit 与保留字段冲突；构造 OData 对应的
    `bool.must.multi_match` + 可选 `tenant`/`deployment` `term` filters、`size`/`from`、
    `sort`（`_score desc` + key field asc）与 `_source:[key_field]`；解析
    `hits.total` 与 `hits.hits`，从 `_source.record_key`（fallback `_id`）取 key、
    `_score` 校验有限非负、重复 key fail-closed；HTTP 非 2xx/畸形 JSON/缺失 hits/
    空 key 均返回 `MetaError`；只返回 keys+scores，最终策略/脱敏仍由本地语义查询执行。
  - 索引运维方法：`ensure_index`（PUT `/<index>`，mapping 元数据字段 keyword、
    index.fields text + `analyzer: index.language`；200/201 created，400 已存在
    existing 幂等，其他错误 fail-closed）、`delete_index`（200/202 true、404 false）、
    `refresh`（POST `/<index>/_refresh`）、`health`（GET `/<index>/_count` 解析
    count；404 返回 reachable=true/status=missing/document_count=None）。
  - `bulk_sync(batch, refresh)`：`SearchSyncBatch` 校验（index_id/batch_id 非空、
    至少一项、key 唯一且 document/delete 不冲突、tenant/deployment 非空、保留字段
    不可被文档伪造）；生成 NDJSON action/source 对（index action `_index`/`_id`，
    source 带 `record_key`/tenant/deployment 与 fields；delete action），POST
    `/_bulk`（`refresh=true` 时 `/_bulk?refresh=true`），`errors:true` 提取首个 item
    error fail-closed；成功返回 `SearchSyncReceipt`（plan_hash、indexed/deleted）。
- **幂等同步与检查点**：IR 新增 `SearchSyncDocument`、`SearchSyncBatch`（validate +
  canonical SHA-256 `search_sync_batch_hash`）、`SearchSyncReceipt`、
  `SearchIndexEnsureReceipt`、`SearchIndexHealth`。`FileSearchSyncStore` 提供原子
  temp+fsync+rename 的 batch receipt 持久化（版本校验、同 batch_id+不同 plan_hash
  fail-closed、同 hash 幂等），`SearchIndexSyncExecutor` 提供 `dry_run`（不发 HTTP，
  校验存储冲突）与 `execute`（已存同 hash 直接返回 `replayed=true` 不发 HTTP；
  未存则调用 `bulk_sync` 并记录 receipt；bulk 失败不写检查点，允许同 batch_id 重试；
  重开 store 仍可重放）。同步操作均为显式调用，不在 compile/sync/activate 自动触发
  外部写入。
- **测试与规范**：`dendro-semantic/tests/search_engine.rs`（本地 TCP mock HTTP server
  验证搜索 DSL/tenant+deployment filters/headers/Redaction/hits 解析/全部 fail-closed、
  ensure_index/delete/refresh/health 请求与幂等、bulk NDJSON/dry-run/replay/持久化/
  冲突/错误重试/保留字段防伪造）、Allium `spec/search-engine-sync.allium` 与
  `tests/spec_search_engine_sync.rs`，以及 IR `tests/search.rs` 同步契约测试。

### 10.29 异步导入/导出任务

- **IR 契约（`dendro_aef::import_export_job`）**：`ASYNC_JOB_SPEC_VERSION = 1`、
  `ASYNC_JOB_CHECKPOINT_FORMAT_VERSION = 1`；`AsyncJobKind { import, export }`、
  `AsyncJobStatus { queued, running, paused, completed, failed, cancelled,
  rolled_back }`（显式 `can_transition_to` 表：queued→running/cancelled/rolled_back；
  running→paused/completed/failed/cancelled/rolled_back；paused/failed→running/
  failed/cancelled/rolled_back；completed 仅可显式→rolled_back；cancelled/rolled_back
  终端拒绝再运行）、`ImportFormat { json, ndjson, csv }`、`AsyncJobFailurePolicy
  { pause, rollback }`、`ImportFieldMapping { source, target, required }`、
  `AsyncJobSpec { spec_version, job_id, kind, snapshot_id, content_hash,
  target_object_id, batch_size, failure_policy, source_path?, output_path?,
  import_format?, mappings[], roles[], materialization_plan_id?,
  materialization_plan_hash? }`（kind-specific 校验：import 需 source_path/format 且
  无输出/plan、mapping source/target 非空且各自不重复；export 需 output_path 与
  plan id/hash 且无 source/format/mapping）、canonical `async_job_spec_hash`、
  `AsyncJobProgress`/`AsyncJobReceipt`/`AsyncJobAuditEvent`。
- **持久化存储（`dendro_semantic::FileAsyncJobStore`）**：目录级单 active job，
  原子 temp+fsync+rename `async-job.json` checkpoint、append+fsync
  `async-job.audit.jsonl` 审计、PID `async-job.lock`（stale PID 恢复/同 PID 冲突
  `semantic_async_job_locked`）；checkpoint 校验 format version/spec hash/input
  digest/records digest/总批次数与进度一致性/完成 receipt 与导出幂等证据，篡改或
  不匹配 fail-closed。
- **导入执行**：`run_import`/`resume_import` 接收 snapshot、spec、显式
  `ImportBatchSink`（`apply_batch` 原子批次 + 显式 `rollback(job_id)`；提供
  `MemoryImportSink` 参考实现）与 `AsyncJobRunOptions { max_batches? }`。新 job 先
  严格解析 JSON array/`{rows:[...]}` envelope、NDJSON（空行跳过）、RFC 4180 CSV
  （引号/逗号/换行/转义、header 非空且唯一、列数一致），按 mappings（或 identity
  field id/name/alias）映射到目标 `entity:<id>` 字段，未知/未映射列、重复/缺失
  required 映射、未知/歧义/派生的 target、CSV 类型转换失败、字段类型不匹配、
  非 nullable 缺失/null、主键缺失/非标量、重复 record key、`ValueConstraintValidator`
  （字典/枚举/范围/货币/单位/跨字段）违规、写字段策略 deny/敏感字段缺 allow、写行
  策略拒绝均 fail-closed（`semantic_import_mapping`/`semantic_import_validation`/
  `semantic_import_policy`），全部校验在任何 sink 写入前完成并绑定 snapshot id/
  content hash。通过后计算 raw input SHA-256 与 mapped records canonical digest，
  checkpoint 置 queued→running 并按 batch_size 分片调用 sink；每片成功原子写
  checkpoint 与 `batch_completed` 审计；`max_batches` 用尽转 paused；完成转
  completed 并写 completed 审计/返回 receipt；失败按 `failure_policy`：pause 转
  failed 保留 checkpoint（可 resume）；rollback 调用 sink.rollback、移除
  checkpoint 并记录 failed+rollback 审计后返回原错误。resume 仅在 checkpoint
  spec/job_id/hash 匹配且当前源文件 raw digest 不变时继续（源变更/checkpoint 不匹配
  均 `semantic_async_job_checkpoint` fail-closed），支持 persisted running 的崩溃
  恢复；completed job 幂等 replay（不重放 sink、记录 replayed 审计）；显式
  `rollback_import`（含 completed）与 `cancel_import` 调用 sink.rollback 持久化
  rolled_back/cancelled 终态；规范审计 action 覆盖 queued/started/batch_completed/
  paused/resumed/completed/replayed/failed/rollback/rolled_back/cancelled。
- **导出执行**：`run_export`/`resume_export` 接收 export `AsyncJobSpec`、
  materialization plan、snapshot 与 rows：校验 plan hash/目标/snapshot 与 spec
  plan_id/hash/target_object_id 一致、仅接受 `json|csv` 格式（`table` 计划
  `semantic_export_job` fail-closed）、rows canonical digest 绑定；checkpoint 原子
  持久化为单原子导出批次，执行复用 `execute_file_export`（策略过滤/脱敏/snapshot
  markers/原子 artifact+meta+audit/幂等 replay）；失败按 failure_policy pause（保留
  failed checkpoint 可 resume）或 rollback（移除 checkpoint + failed/rollback 审计）；
  显式 `rollback_export` 在 completed 状态调用 `rollback_file_export(output,
  plan_hash)` 并记录 rolled_back 终态；`cancel_export` 仅允许未完成状态；completed
  replay 与 changed rows 拒绝语义同上。
- **Allium 与测试**：`spec/import-export-jobs.allium`（spec/state machine/import/
  export/boundaries）、`tests/spec_import_export_jobs.rs`、
  `dendro-ir/tests/import_export_job.rs`、`dendro-semantic/tests/import_export_job.rs`
  （分片暂停/resume/源变更/幂等 replay/显式 rollback、CSV/NDJSON/映射/约束/
  策略/重复 key 校验、Pause/Rollback 失败策略/取消/锁冲突/崩溃恢复、导出计划绑定/
  失败/resume/replay/rollback/CSV/cancel）；所有执行均显式调用，不触发隐式 DDL/
  业务表写入，不经过 gateway。

## 11. CLI

`dendro-semantic` binary 与独立 `dendro-cli` binary 共享同一无数据库驱动实现：

```sh
dendro-semantic check <dir> [--scope S] [--json]
dendro-semantic show <dir> [--scope S] [--entity ID] [--json]
dendro-semantic plan <dir> [--scope S] [--dialect pg|mysql|sqlite|duckdb]
                         [--activate] [--epoch N] [--activated-at TS] [--with-schema]
dendro-semantic diff <previous-dir> <next-dir> [--scope S] [--json]
dendro-semantic migrate-plan <previous-dir> <next-dir> [--scope S] [--json]
dendro-semantic migrate-execute <previous-dir> <next-dir> <actions.json> <records.json>
                               [--scope S] [--json]
dendro-semantic policy-audit <dir> [--scope S] [--dialect pg|mysql|sqlite|duckdb]
                               [--attest-policy ID]... [--attest-relation R]... [--json]
dendro-semantic materialize-plan <dir> <target> --relation <name>
                               [--fields a,b] [--roles a,b] [--refresh manual|snapshot]
                               [--scope S] [--dialect D] [--json]
dendro-semantic export-plan <dir> <target> [--format json|csv]
                               [--fields a,b] [--roles a,b] [--refresh manual|snapshot]
                               [--scope S] [--dialect D] [--json]
dendro-semantic api-projection <dir> [--scope S] [--locale L] [--route-prefix P]
                               [--openapi | --ui | --json]
dendro-semantic schema [--json] [--json-schema] [--snapshot]

dendro-cli sync <dir> --store <dir> [--scope S] [--activate]
                    [--activated-at TS] [--json]
dendro-cli active --store <dir> [--scope S] [--json]
dendro-cli load --store <dir> [--scope S] [--json]
dendro-cli activate <snapshot-id> --store <dir> [--scope S]
                    [--activated-at TS] [--json]
dendro-cli scopes --store <dir> [--json]
dendro-cli snapshots --store <dir> [--scope S] [--json]
dendro-cli audit --store <dir> [--scope S] [--json]
```

- `check`：编译/校验并输出摘要或完整 snapshot JSON；
- `show`：输出模型摘要/JSON，可按 entity 过滤；
- `plan`：输出 JSON（`snapshot_id`/`content_hash`/`dialect`/`statements`），
  `--with-schema` 前置 DDL；不连接数据库；
- `diff`：编译前后两个目录并输出 `CompatibilityReport`（`--json` 为 JSON）；
  存在 breaking change 时仍打印报告但进程以非零退出，便于 CI 门禁；不连接数据库；
- `migrate-plan`：输出 `MigrationPlan`（兼容变更无步骤；breaking 生成显式
  migration/upcast 步骤）；不执行任何 DDL/DML；
- `migrate-execute`：读取结构化 `MigrationAction[]` 与 `MigrationRecord[]` JSON，
  显式执行 upcast/backfill/baseline 等步骤并输出 `MigrationOutcome`（含执行 receipt
  与规范化迁移后记录）；缺失/非法 action 或输出校验失败不产生成功 receipt；
- `policy-audit`：编译目录并输出 `PolicyAuditMatrix`（§10.12）；可用
  `--attest-policy`/`--attest-relation` 提供 native RLS 显式 attestation；存在
  fail-closed 条目时仍打印结果但进程非零退出；不连接数据库；
- `materialize-plan`/`export-plan`：编译目录并按目标/字段/roles/刷新策略构建
  `SemanticMaterializationPlan` 仅输出计划摘要或 JSON（§10.21）；`materialize-plan`
  必须提供 `--relation <physical target>` 且 format 固定 `table`，`export-plan` 支持
  `json|csv`（默认 json）；不执行 SQL/不写导出文件；
- `api-projection`：编译目录并显式生成中立 API/UI 元数据投影（§10.25），
  `--openapi` 输出 OpenAPI 3.1 文档，`--ui` 输出声明式 UI metadata，`--json`
  输出完整 `ApiProjection`，默认输出摘要；不连接数据库、不读取物理 Binding；
- `schema`：默认输出 meta schema DDL；`--json-schema` 输出声明 JSON Schema，
  `--json-schema --snapshot` 输出编译快照 JSON Schema（`--snapshot` 需配合
  `--json-schema`）；
- `sync`：编译目录并经 `SemanticStorageAdapter` 事务化发布，`--activate` 时同时激活
  （幂等/兼容性门禁/epoch 规则见 §10.5）；`--store` 可用 `DENDRO_SEMANTIC_STORE`；
- `active`：输出指定 scope 的 active 记录（无 active 时非零退出）；
- `load`：输出指定 scope active 快照的完整 JSON（不可变文档）；
- `activate`：激活已发布的指定快照 id（校验 scope 与兼容性，推进 epoch）；
- `scopes`/`snapshots`/`audit`：列出 active scope、不可变快照摘要与审计事件；支持
  `--scope` 过滤（`--json` 输出机器可读列表）；
- 默认 scope 为 `default`；`--activated-at` 默认 `cli`。
- 数据库 `sync`（应用自有数据库元数据表）仍由应用通过 `SqlMetaStore +
  SemanticSqlExecutor` 实现；文件存储适配与这些 CLI 不放进 `dendro-gateway`。

## 12. 后续规范扩展项

- 数据库元数据表适配层（由应用通过 `SemanticSqlExecutor` 对接具体连接/事务；当前
  仓库提供无 driver 的文件存储适配与共享 `dendro-cli`）；
