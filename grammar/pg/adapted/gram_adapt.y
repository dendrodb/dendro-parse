

%expect 0
%locations


%define api.value.type {core_YYSType}
%code top {
// core_YYSType = 上游 %union 的 Rust 镜像（字段见 ast::CoreYySType）。
// 首片只补 node/list/target/ival；后续规则族按需加字段（保持上游名字）。
#[allow(non_camel_case_types)]
pub type core_YYSType = crate::dialect::pg::ast::CoreYySType;
use crate::dialect::pg::ast;
}
// %parse-param 对应 pg_yyget_extra(yyscanner)->parsetree 的输出通道。
// PA9 起 fork skeleton 已修复首参逗号缺陷（b4_parse_param_decl 改 m4_map 直连），
// 前导逗号规避写法不再支持（会双逗号），不要再加回。
%parse-param {out: &mut ast::ParseTree }


%type <node>	stmt toplevel_stmt schema_stmt routine_body_stmt
		AlterEventTrigStmt AlterCollationStmt
		AlterDatabaseStmt AlterDatabaseSetStmt AlterDomainStmt AlterEnumStmt
		AlterFdwStmt AlterForeignServerStmt AlterGroupStmt
		AlterObjectDependsStmt AlterObjectSchemaStmt AlterOwnerStmt
		AlterOperatorStmt AlterTypeStmt AlterSeqStmt AlterSystemStmt AlterTableStmt
		AlterTblSpcStmt AlterExtensionStmt AlterExtensionContentsStmt
		AlterCompositeTypeStmt AlterUserMappingStmt
		AlterRoleStmt AlterRoleSetStmt AlterPolicyStmt AlterStatsStmt
		AlterDefaultPrivilegesStmt DefACLAction
		AnalyzeStmt CallStmt ClosePortalStmt ClusterStmt CommentStmt
		ConstraintsSetStmt CopyStmt CreateAsStmt CreateCastStmt
		CreateDomainStmt CreateExtensionStmt CreateGroupStmt CreateOpClassStmt
		CreateOpFamilyStmt AlterOpFamilyStmt CreatePLangStmt
		CreateSchemaStmt CreateSeqStmt CreateStmt CreateStatsStmt CreateTableSpaceStmt
		CreateFdwStmt CreateForeignServerStmt CreateForeignTableStmt
		CreateAssertionStmt CreateTransformStmt CreateTrigStmt CreateEventTrigStmt
		CreateUserStmt CreateUserMappingStmt CreateRoleStmt CreatePolicyStmt
		CreatedbStmt DeclareCursorStmt DefineStmt DeleteStmt DiscardStmt DoStmt
		DropOpClassStmt DropOpFamilyStmt DropStmt
		DropCastStmt DropRoleStmt
		DropdbStmt DropTableSpaceStmt
		DropTransformStmt
		DropUserMappingStmt ExplainStmt FetchStmt
		GrantStmt GrantRoleStmt ImportForeignSchemaStmt IndexStmt InsertStmt
		ListenStmt LoadStmt LockStmt MergeStmt NotifyStmt ExplainableStmt PreparableStmt
		CreateFunctionStmt AlterFunctionStmt ReindexStmt RemoveAggrStmt
		RemoveFuncStmt RemoveOperStmt RenameStmt ReturnStmt RevokeStmt RevokeRoleStmt
		RuleActionStmt RuleActionStmtOrEmpty RuleStmt
		SecLabelStmt SelectStmt TransactionStmt TransactionStmtLegacy TruncateStmt
		UnlistenStmt UpdateStmt VacuumStmt
		VariableResetStmt VariableSetStmt VariableShowStmt
		ViewStmt CheckPointStmt CreateConversionStmt
		DeallocateStmt PrepareStmt ExecuteStmt
		DropOwnedStmt ReassignOwnedStmt
		AlterTSConfigurationStmt AlterTSDictionaryStmt
		CreateMatViewStmt RefreshMatViewStmt CreateAmStmt
		CreatePublicationStmt AlterPublicationStmt
		CreateSubscriptionStmt AlterSubscriptionStmt DropSubscriptionStmt

%type <node>	select_no_parens select_with_parens select_clause
				simple_select values_clause
				PLpgSQL_Expr PLAssignStmt

%type <str>			opt_single_name
%type <list>		opt_qualified_name
%type <boolean>		opt_concurrently
%type <dbehavior>	opt_drop_behavior

%type <node>	alter_column_default opclass_item opclass_drop alter_using
%type <ival>	add_drop opt_asc_desc opt_nulls_order

%type <node>	alter_table_cmd alter_type_cmd opt_collate_clause
	   replica_identity partition_cmd index_partition_cmd
%type <list>	alter_table_cmds alter_type_cmds
%type <list>    alter_identity_column_option_list
/* 第二十五片：alter_identity_column_option 恒产出 DefElem 节点，走既有
 * <node> 通道（上游 <defelt> 不加 union 成员——D-42 口径）。 */
%type <node>    alter_identity_column_option

%type <list>	createdb_opt_list createdb_opt_items copy_opt_list
%type <node>	transaction_mode_item
%type <list>	transaction_mode_list
				create_extension_opt_list alter_extension_opt_list
/* 第二十八片：createdb_opt_item 恒产出 DefElem 节点，走既有 <node> 通道
 * （上游 <defelt> 不加 union 成员——D-42 口径）。 */
%type <node>	createdb_opt_item
/* 第三十一片：create_extension_opt_item 恒产出 DefElem 节点，走既有
 * <node> 通道（上游 <defelt> 不加 union 成员——D-42 口径）。 */
%type <node>	create_extension_opt_item
/* 第二十九片：alter_extension_opt_item 恒产出 DefElem 节点，走既有 <node> 通道
 * （上游 <defelt> 不加 union 成员——D-42 口径）。 */
%type <node>	alter_extension_opt_item
/* 第二十三片：copy_opt_item 恒产出 DefElem 节点，走既有 <node> 通道。 */
%type <node>	copy_opt_item

%type <ival>	opt_lock lock_type cast_context
%type <str>		utility_option_name
%type <node>	utility_option_elem
%type <list>	utility_option_list
%type <node>	utility_option_arg
/* 第二十八片：drop_option 恒产出 DefElem 节点，走既有 <node> 通道
 * （上游 <defelt> 不加 union 成员——D-42 口径）。 */
%type <node>	drop_option
%type <boolean>	opt_or_replace opt_no
				opt_grant_grant_option
				opt_nowait opt_if_exists opt_with_data
				opt_transaction_chain
%type <list>	grant_role_opt_list
/* 第二十七片：grant_role_opt 恒产出 DefElem 节点，走既有 <node> 通道
 * （D-42 口径）。 */
%type <node>	grant_role_opt
%type <node>	grant_role_opt_value
%type <ival>	opt_nowait_or_skip

%type <list>	OptRoleList AlterOptRoleList
/* 第二十七片：CreateOptRoleElem/AlterOptRoleElem 恒产出 DefElem 节点，
 * 走既有 <node> 通道（D-42 口径）。 */
%type <node>	CreateOptRoleElem AlterOptRoleElem

%type <str>		opt_type
%type <str>		foreign_server_version opt_foreign_server_version
%type <str>		opt_in_database

%type <str>		parameter_name
%type <list>	OptSchemaEltList parameter_name_list

/* 第二十五片：am_type 恒产出 AMTYPE_INDEX/'i' 与 AMTYPE_TABLE/'t' 字符码，
 * 走既有 <ival> 通道（上游 <chr> 不加 union 成员——D-42 口径）。 */
%type <ival>	am_type

%type <boolean> TriggerForSpec TriggerForType
%type <ival>	TriggerActionTime
%type <list>	TriggerEvents TriggerOneEvent
%type <node>	TriggerFuncArg
%type <node>	TriggerWhen
%type <str>		TransitionRelName
%type <boolean>	TransitionRowOrTable TransitionOldOrNew
%type <node>	TriggerTransition

%type <list>	event_trigger_when_list event_trigger_value_list
/* 第二十六片：event_trigger_when_item 恒产出 DefElem 节点，走既有
 * <node> 通道（上游 <defelt> 不加 union 成员——D-42 口径）。 */
%type <node>	event_trigger_when_item
/* 第二十六片：enable_trigger 恒产出 TRIGGER_FIRES_* / TRIGGER_DISABLED
 * 字符码（'O'/'R'/'D'/'A'），走既有 <ival> 通道（上游 <chr> 不加 union
 * 成员——D-42 口径）。 */
%type <ival>	enable_trigger

%type <str>		copy_file_name
				access_method_clause attr_name
				table_access_method_clause name cursor_name file_name
				cluster_index_specification

%type <list>	func_name handler_name qual_Op qual_all_Op subquery_Op
				opt_inline_handler opt_validator validator_clause
				opt_collate

%type <range>	qualified_name insert_target OptConstrFromTable

%type <str>		all_Op MathOp

%type <str>		row_security_cmd RowSecurityDefaultForCmd
%type <boolean> RowSecurityDefaultPermissive
%type <node>	RowSecurityOptionalWithCheck RowSecurityOptionalExpr
%type <list>	RowSecurityDefaultToRole RowSecurityOptionalToRole

%type <str>		iso_level opt_encoding
/* 第二十七片：grantee 恒产出 RoleSpec 节点，走既有 <node> 通道
 * （上游 <rolespec> 不加 union 成员——D-42 口径）。 */
%type <node> grantee
%type <list>	grantee_list
/* 第二十七片：privilege 恒产出 AccessPriv 节点，走既有 <node> 通道
 * （上游 <accesspriv> 不加 union 成员——D-42 口径）。 */
%type <node> privilege
%type <list>	privileges privilege_list
/* 第二十七片：privilege_target 恒产出 PrivTarget 节点，走既有 <node>
 * 通道（上游 <privtarget> 不加 union 成员——D-42 口径）。 */
%type <node> privilege_target
/* 第二十四片：function_with_argtypes / aggregate_with_argtypes /
 * operator_with_argtypes 恒产出 ObjectWithArgs 节点，走既有 <node> 通道
 * （上游 <objwithargs> 不加 union 成员——D-42 口径）。 */
%type <node>	function_with_argtypes aggregate_with_argtypes operator_with_argtypes
%type <list>	function_with_argtypes_list aggregate_with_argtypes_list operator_with_argtypes_list
/* 第二十七片：defacl_privilege_target 恒产出 ObjectType 枚举，改指既有
 * <objtype> 通道（上游 <ival> 承载枚举判别值，D-42 口径）。 */
%type <objtype>	defacl_privilege_target
/* 第二十七片：DefACLOption 恒产出 DefElem 节点，走既有 <node> 通道
 * （D-42 口径）。 */
%type <node>	DefACLOption
%type <list>	DefACLOptionList
%type <ival>	import_qualification_type
/* 第二十九片：import_qualification 产出 ImportQual 容器节点，走既有
 * <node> 通道（上游 <importqual> 不加 union 成员——D-42 口径）。 */
%type <node> import_qualification
%type <node>	vacuum_relation
%type <selectlimit> opt_select_limit select_limit limit_clause

%type <list>	parse_toplevel stmtmulti routine_body_stmt_list
				OptTableElementList TableElementList OptInherit definition
				OptTypedTableElementList TypedTableElementList
				reloptions opt_reloptions
				OptWith opt_definition func_args func_args_list
				func_args_with_defaults func_args_with_defaults_list
				aggr_args aggr_args_list
				func_as createfunc_opt_list opt_createfunc_opt_list alterfunc_opt_list
				old_aggr_definition old_aggr_list
				oper_argtypes RuleActionList RuleActionMulti
				opt_column_list columnList opt_name_list
				sort_clause opt_sort_clause sortby_list index_params
				stats_params
				opt_include opt_c_include index_including_params
				name_list role_list from_clause from_list opt_array_bounds
				qualified_name_list any_name any_name_list type_name_list
				any_operator expr_list attrs
				distinct_clause opt_distinct_clause
				target_list opt_target_list insert_column_list set_target_list
				merge_values_clause
				set_clause_list set_clause
				def_list operator_def_list indirection opt_indirection
				reloption_list TriggerFuncArgs opclass_item_list opclass_drop_list
				opclass_purpose opt_opfamily transaction_mode_list_or_empty
				OptTableFuncElementList TableFuncElementList opt_type_modifiers
				prep_type_clause
				execute_param_clause using_clause returning_clause
				opt_enum_val_list enum_val_list table_func_column_list
				create_generic_options alter_generic_options
				relation_expr_list dostmt_opt_list
				transform_element_list transform_type_list
				TriggerTransitions TriggerReferencing
				vacuum_relation_list opt_vacuum_relation_list
				drop_option_list pub_obj_list

%type <node>	opt_routine_body
%type <groupclause> group_clause
%type <list>	group_by_list
%type <node>	group_by_item empty_grouping_set rollup_clause cube_clause
%type <node>	grouping_sets_clause

%type <list>	opt_fdw_options fdw_options
/* 第二十九片：fdw_option 恒产出 DefElem 节点，走既有 <node> 通道
 * （上游 <defelt> 不加 union 成员——D-42 口径）。 */
%type <node>	fdw_option

%type <range>	OptTempTableName
%type <into>	into_clause create_as_target create_mv_target

/* 第二十四片：createfunc_opt_item / common_func_opt_item 恒产出 DefElem 节点、
 * func_arg 族恒产出 FunctionParameter 节点，走既有 <node> 通道；arg_class 走
 * 既有 <ival> 通道（上游 <defelt>/<fun_param>/<fun_param_mode> 不加 union
 * 成员——D-42 口径）。 */
%type <node>	createfunc_opt_item common_func_opt_item
/* 第二十三片：dostmt_opt_item 恒产出 DefElem 节点，走既有 <node> 通道。 */
%type <node>	dostmt_opt_item
%type <node>	func_arg func_arg_with_default table_func_column aggr_arg
%type <ival>	arg_class
%type <typnam>	func_return func_type

%type <boolean>  opt_trusted opt_restart_seqs
%type <ival>	 OptTemp
%type <ival>	 OptNoLog
%type <oncommit> OnCommitOption

%type <ival>	for_locking_strength
%type <node>	for_locking_item
%type <list>	for_locking_clause opt_for_locking_clause for_locking_items
%type <list>	locked_rels_list
%type <setquantifier> set_quantifier

%type <jqual>	join_qual
%type <jtype>	join_type

%type <list>	extract_list overlay_list position_list
%type <list>	substr_list trim_list
%type <list>	opt_interval interval_second
%type <str>		unicode_normal_form

%type <boolean> opt_instead
%type <boolean> opt_unique opt_verbose opt_full
%type <boolean> opt_freeze opt_analyze opt_default opt_recheck
/* 第二十三片：opt_binary / copy_delimiter 恒产出 DefElem 节点（NULL 形态 =
 * Node::Empty），走既有 <node> 通道。 */
%type <node>	opt_binary copy_delimiter

%type <boolean> copy_from opt_program

%type <ival>	event cursor_options opt_hold opt_set_data
%type <objtype>	object_type_any_name object_type_name object_type_name_on_any_name
				drop_type_name

%type <node>	fetch_args select_limit_value
				offset_clause select_offset_value
				select_fetch_first_value I_or_F_const
%type <ival>	row_or_rows first_or_next

%type <list>	OptSeqOptList SeqOptList OptParenthesizedSeqOptList
%type <node>	SeqOptElem

%type <istmt>	insert_rest
%type <infer>	opt_conf_expr
%type <onconflict> opt_on_conflict
/* 第二十三片：merge_insert/merge_update/merge_delete 恒产出 MergeWhenClause
 * 节点，走既有 <node> 通道（上游 <mergewhen> 不加 union 成员——D-42 同款
 * 口径）。 */
%type <node>	merge_insert merge_update merge_delete

%type <node>	merge_when_clause opt_merge_when_condition
%type <list>	merge_when_list

%type <node>	generic_set set_rest set_rest_more generic_reset reset_rest
				 SetResetClause FunctionSetResetClause

%type <node>	TableElement TypedTableElement ConstraintElem TableFuncElement
%type <node>	columnDef columnOptions
/* 第二十一/二十四片：reloption_elem / def_elem / old_aggr_elem /
 * operator_def_elem 恒产出 DefElem 节点，走既有 <node> 通道
 * （上游 <defelt> 不加 union 成员——见 DEVIATIONS D-42）。 */
%type <node>	def_elem old_aggr_elem operator_def_elem
%type <node>	reloption_elem
%type <node>	def_arg columnElem where_clause where_or_current_clause
				a_expr b_expr c_expr AexprConst indirection_el opt_slice_bound
				columnref in_expr having_clause func_table xmltable array_expr
				OptWhereClause operator_def_arg
%type <list>	rowsfrom_item rowsfrom_list opt_col_def_list
%type <boolean> opt_ordinality
%type <list>	ExclusionConstraintList ExclusionConstraintElem
%type <list>	func_arg_list func_arg_list_opt
%type <node>	func_arg_expr
%type <list>	row explicit_row implicit_row type_list array_expr_list
%type <node>	case_expr case_arg when_clause case_default
%type <list>	when_clause_list
%type <node>	opt_search_clause opt_cycle_clause
%type <ival>	sub_type opt_materialized
%type <node>	NumericOnly
%type <list>	NumericOnly_list
%type <alias>	alias_clause opt_alias_clause opt_alias_clause_for_join_using
%type <list>	func_alias_clause
%type <sortby>	sortby
%type <ielem>	index_elem index_elem_options
/* 第二十八片：stats_param 恒产出 StatsElem 节点，走既有 <node> 通道
 * （上游 <selem> 不加 union 成员——D-42 口径）。 */
%type <node>	stats_param
%type <node>	table_ref
%type <jexpr>	joined_table
%type <range>	relation_expr
%type <range>	extended_relation_expr
%type <range>	relation_expr_opt_alias
%type <node>	tablesample_clause opt_repeatable_clause
%type <target>	target_el set_target insert_column_item

%type <str>		generic_option_name
%type <node>	generic_option_arg
/* 第二十九片：generic_option_elem / alter_generic_option_elem 恒产出
 * DefElem 节点，走既有 <node> 通道（上游 <defelt> 不加 union 成员——
 * D-42 口径）。 */
%type <node>	generic_option_elem alter_generic_option_elem
%type <list>	generic_option_list alter_generic_option_list

%type <ival>	reindex_target_relation reindex_target_all
%type <list>	opt_reindex_option_list

%type <node>	copy_generic_opt_arg copy_generic_opt_arg_list_item
/* 第二十三片：copy_generic_opt_elem 恒产出 DefElem 节点，走既有 <node> 通道。 */
%type <node>	copy_generic_opt_elem
%type <list>	copy_generic_opt_list copy_generic_opt_arg_list
%type <list>	copy_options

%type <typnam>	Typename SimpleTypename ConstTypename
				GenericType Numeric opt_float
				Character ConstCharacter
				CharacterWithLength CharacterWithoutLength
				ConstDatetime ConstInterval
				Bit ConstBit BitWithLength BitWithoutLength
%type <str>		character
%type <str>		extract_arg
%type <boolean> opt_varying opt_timezone opt_no_inherit

%type <ival>	Iconst SignedIconst
/* 第三十一片：comment_text 改走 <node> 通道（Node::String 承载 Sconst、
 * Node::Empty 承载 NULL——<str> 无法区分空串与 NULL，D-42 口径）。 */
%type <node>	comment_text
%type <str>		Sconst notify_payload
%type <str>		RoleId opt_boolean_or_string
%type <list>	var_list
%type <str>		ColId ColLabel BareColLabel
%type <str>		NonReservedWord NonReservedWord_or_Sconst
%type <str>		var_name type_function_name param_name
%type <str>		createdb_opt_name plassign_target
%type <node>	var_value zone_value
%type <node>		auth_ident RoleSpec
/* 第二十七片：opt_granted_by 产出 RoleSpec 节点 / NULL（Node::Empty），
 * 走既有 <node> 通道（D-42 口径）。 */
%type <node> opt_granted_by
/* 第二十九片：PublicationObjSpec 产出 PublicationObjSpec 节点，走既有
 * <node> 通道（上游 <publicationobjectspec> 不加 union 成员——D-42 口径）。 */
%type <node> PublicationObjSpec

%type <keyword> unreserved_keyword type_func_name_keyword
%type <keyword> col_name_keyword reserved_keyword
%type <keyword> bare_label_keyword

%type <node>	TableConstraint TableLikeClause
%type <ival>	TableLikeOptionList TableLikeOption
%type <str>		column_compression opt_column_compression column_storage opt_column_storage
%type <list>	ColQualList
%type <node>	ColConstraint ColConstraintElem ConstraintAttr
%type <ival>	key_match
%type <keyaction> key_delete key_update key_action
%type <keyactions> key_actions
%type <ival>	ConstraintAttributeSpec ConstraintAttributeElem
%type <str>		ExistingIndex

%type <list>	constraints_set_list
%type <boolean> constraints_set_mode
%type <str>		OptTableSpace OptConsTableSpace
/* 第二十八片：OptTableSpaceOwner 产出 RoleSpec 节点 / NULL（Node::Empty），
 * 走既有 <node> 通道（上游 <rolespec> 不加 union 成员——D-42 口径）。 */
%type <node> OptTableSpaceOwner
%type <ival>	opt_check_option

/* 第二十七片：opt_provider/security_label 以 Node::String 承载、
 * Node::Empty 承载上游 NULL（<str> 通道无法区分空串与 NULL），走既有
 * <node> 通道（D-42 口径）。 */
%type <node>		opt_provider security_label

%type <target>	xml_attribute_el
%type <list>	xml_attribute_list xml_attributes
%type <node>	xml_root_version opt_xml_root_standalone
%type <node>	xmlexists_argument
%type <ival>	document_or_content
%type <boolean>	xml_indent_option xml_whitespace_option
%type <list>	xmltable_column_list xmltable_column_option_list
%type <node>	xmltable_column_el
/* 第三十二片：xmltable_column_option_el 恒产出 DefElem 节点，走既有
 * <node> 通道（上游 <defelt> 不加 union 成员——D-42 口径）。 */
%type <node>	xmltable_column_option_el
%type <list>	xml_namespace_list
%type <target>	xml_namespace_el

%type <node>	func_application func_expr_common_subexpr
%type <node>	func_expr func_expr_windowless
%type <node>	common_table_expr
%type <with>	with_clause opt_with_clause
%type <list>	cte_list

%type <list>	within_group_clause
%type <node>	filter_clause
%type <list>	window_clause window_definition_list opt_partition_clause
%type <windef>	window_definition over_clause window_specification
				opt_frame_clause frame_extent frame_bound
%type <ival>	opt_window_exclusion_clause
%type <str>		opt_existing_window_name
%type <boolean> opt_if_not_exists
%type <boolean> opt_unique_null_treatment
%type <ival>	generated_when override_kind
%type <partspec>	PartitionSpec OptPartitionSpec
/* 第二十一片：part_elem / PartitionBoundSpec / hash_partbound_elem 恒产出
 * 节点，走既有 <node> 通道（上游 <partelem>/<partboundspec>/<defelt> 不加
 * union 成员——见 DEVIATIONS D-42）。 */
%type <node>	part_elem
%type <list>		part_params
%type <node> PartitionBoundSpec
%type <list>		hash_partbound
%type <node>		hash_partbound_elem

%type <node>	json_format_clause_opt
				json_value_expr
				json_output_clause_opt
				json_name_and_value
				json_aggregate_func
%type <list>	json_name_and_value_list
				json_value_expr_list
				json_array_aggregate_order_by_clause_opt
%type <ival>	json_encoding_clause_opt
				json_predicate_type_constraint
%type <boolean>	json_key_uniqueness_constraint_opt
				json_object_constructor_null_clause_opt
				json_array_constructor_null_clause_opt


/*
 * Non-keyword token types.  These are hard-wired into the "flex" lexer.
 * They must be listed first so that their numeric codes do not depend on
 * the set of keywords.  PL/pgSQL depends on this so that it can share the
 * same lexer.  If you add/change tokens here, fix PL/pgSQL to match!
 *
 * UIDENT and USCONST are reduced to IDENT and SCONST in parser.c, so that
 * they need no productions here; but we must assign token codes to them.
 *
 * DOT_DOT is unused in the core SQL grammar, and so will always provoke
 * parse errors.  It is needed by PL/pgSQL.
 */
%token <str>	IDENT UIDENT FCONST SCONST USCONST BCONST XCONST Op
%token <ival>	ICONST PARAM
%token			TYPECAST DOT_DOT COLON_EQUALS EQUALS_GREATER
%token			LESS_EQUALS GREATER_EQUALS NOT_EQUALS

/*
 * If you want to make any keyword changes, update the keyword table in
 * src/include/parser/kwlist.h and add new keywords to the appropriate one
 * of the reserved-or-not-so-reserved keyword lists, below; search
 * this file for "Keyword category lists".
 */

/* ordinary key words in alphabetical order */
%token <keyword> ABORT_P ABSENT ABSOLUTE_P ACCESS ACTION ADD_P ADMIN AFTER
	AGGREGATE ALL ALSO ALTER ALWAYS ANALYSE ANALYZE AND ANY ARRAY AS ASC
	ASENSITIVE ASSERTION ASSIGNMENT ASYMMETRIC ATOMIC AT ATTACH ATTRIBUTE AUTHORIZATION

	BACKWARD BEFORE BEGIN_P BETWEEN BIGINT BINARY BIT
	BOOLEAN_P BOTH BREADTH BY

	CACHE CALL CALLED CASCADE CASCADED CASE CAST CATALOG_P CHAIN CHAR_P
	CHARACTER CHARACTERISTICS CHECK CHECKPOINT CLASS CLOSE
	CLUSTER COALESCE COLLATE COLLATION COLUMN COLUMNS COMMENT COMMENTS COMMIT
	COMMITTED COMPRESSION CONCURRENTLY CONFIGURATION CONFLICT
	CONNECTION CONSTRAINT CONSTRAINTS CONTENT_P CONTINUE_P CONVERSION_P COPY
	COST CREATE CROSS CSV CUBE CURRENT_P
	CURRENT_CATALOG CURRENT_DATE CURRENT_ROLE CURRENT_SCHEMA
	CURRENT_TIME CURRENT_TIMESTAMP CURRENT_USER CURSOR CYCLE

	DATA_P DATABASE DAY_P DEALLOCATE DEC DECIMAL_P DECLARE DEFAULT DEFAULTS
	DEFERRABLE DEFERRED DEFINER DELETE_P DELIMITER DELIMITERS DEPENDS DEPTH DESC
	DETACH DICTIONARY DISABLE_P DISCARD DISTINCT DO DOCUMENT_P DOMAIN_P
	DOUBLE_P DROP

	EACH ELSE ENABLE_P ENCODING ENCRYPTED END_P ENUM_P ESCAPE EVENT EXCEPT
	EXCLUDE EXCLUDING EXCLUSIVE EXECUTE EXISTS EXPLAIN EXPRESSION
	EXTENSION EXTERNAL EXTRACT

	FALSE_P FAMILY FETCH FILTER FINALIZE FIRST_P FLOAT_P FOLLOWING FOR
	FORCE FOREIGN FORMAT FORWARD FREEZE FROM FULL FUNCTION FUNCTIONS

	GENERATED GLOBAL GRANT GRANTED GREATEST GROUP_P GROUPING GROUPS

	HANDLER HAVING HEADER_P HOLD HOUR_P

	IDENTITY_P IF_P ILIKE IMMEDIATE IMMUTABLE IMPLICIT_P IMPORT_P IN_P INCLUDE
	INCLUDING INCREMENT INDENT INDEX INDEXES INHERIT INHERITS INITIALLY INLINE_P
	INNER_P INOUT INPUT_P INSENSITIVE INSERT INSTEAD INT_P INTEGER
	INTERSECT INTERVAL INTO INVOKER IS ISNULL ISOLATION

	JOIN JSON JSON_ARRAY JSON_ARRAYAGG JSON_OBJECT JSON_OBJECTAGG

	KEY KEYS

	LABEL LANGUAGE LARGE_P LAST_P LATERAL_P
	LEADING LEAKPROOF LEAST LEFT LEVEL LIKE LIMIT LISTEN LOAD LOCAL
	LOCALTIME LOCALTIMESTAMP LOCATION LOCK_P LOCKED LOGGED

	MAPPING MATCH MATCHED MATERIALIZED MAXVALUE MERGE METHOD
	MINUTE_P MINVALUE MODE MONTH_P MOVE

	NAME_P NAMES NATIONAL NATURAL NCHAR NEW NEXT NFC NFD NFKC NFKD NO NONE
	NORMALIZE NORMALIZED
	NOT NOTHING NOTIFY NOTNULL NOWAIT NULL_P NULLIF
	NULLS_P NUMERIC

	OBJECT_P OF OFF OFFSET OIDS OLD ON ONLY OPERATOR OPTION OPTIONS OR
	ORDER ORDINALITY OTHERS OUT_P OUTER_P
	OVER OVERLAPS OVERLAY OVERRIDING OWNED OWNER

	PARALLEL PARAMETER PARSER PARTIAL PARTITION PASSING PASSWORD
	PLACING PLANS POLICY
	POSITION PRECEDING PRECISION PRESERVE PREPARE PREPARED PRIMARY
	PRIOR PRIVILEGES PROCEDURAL PROCEDURE PROCEDURES PROGRAM PUBLICATION

	QUOTE

	RANGE READ REAL REASSIGN RECHECK RECURSIVE REF_P REFERENCES REFERENCING
	REFRESH REINDEX RELATIVE_P RELEASE RENAME REPEATABLE REPLACE REPLICA
	RESET RESTART RESTRICT RETURN RETURNING RETURNS REVOKE RIGHT ROLE ROLLBACK ROLLUP
	ROUTINE ROUTINES ROW ROWS RULE

	SAVEPOINT SCALAR SCHEMA SCHEMAS SCROLL SEARCH SECOND_P SECURITY SELECT
	SEQUENCE SEQUENCES
	SERIALIZABLE SERVER SESSION SESSION_USER SET SETS SETOF SHARE SHOW
	SIMILAR SIMPLE SKIP SMALLINT SNAPSHOT SOME SQL_P STABLE STANDALONE_P
	START STATEMENT STATISTICS STDIN STDOUT STORAGE STORED STRICT_P STRIP_P
	SUBSCRIPTION SUBSTRING SUPPORT SYMMETRIC SYSID SYSTEM_P SYSTEM_USER

	TABLE TABLES TABLESAMPLE TABLESPACE TEMP TEMPLATE TEMPORARY TEXT_P THEN
	TIES TIME TIMESTAMP TO TRAILING TRANSACTION TRANSFORM
	TREAT TRIGGER TRIM TRUE_P
	TRUNCATE TRUSTED TYPE_P TYPES_P

	UESCAPE UNBOUNDED UNCOMMITTED UNENCRYPTED UNION UNIQUE UNKNOWN
	UNLISTEN UNLOGGED UNTIL UPDATE USER USING

	VACUUM VALID VALIDATE VALIDATOR VALUE_P VALUES VARCHAR VARIADIC VARYING
	VERBOSE VERSION_P VIEW VIEWS VOLATILE

	WHEN WHERE WHITESPACE_P WINDOW WITH WITHIN WITHOUT WORK WRAPPER WRITE

	XML_P XMLATTRIBUTES XMLCONCAT XMLELEMENT XMLEXISTS XMLFOREST XMLNAMESPACES
	XMLPARSE XMLPI XMLROOT XMLSERIALIZE XMLTABLE

	YEAR_P YES_P

	ZONE

/*
 * The grammar thinks these are keywords, but they are not in the kwlist.h
 * list and so can never be entered directly.  The filter in parser.c
 * creates these tokens when required (based on looking one token ahead).
 *
 * NOT_LA exists so that productions such as NOT LIKE can be given the same
 * precedence as LIKE; otherwise they'd effectively have the same precedence
 * as NOT, at least with respect to their left-hand subexpression.
 * FORMAT_LA, NULLS_LA, WITH_LA, and WITHOUT_LA are needed to make the grammar
 * LALR(1).
 */
%token		FORMAT_LA NOT_LA NULLS_LA WITH_LA WITHOUT_LA

/*
 * The grammar likewise thinks these tokens are keywords, but they are never
 * generated by the scanner.  Rather, they can be injected by parser.c as
 * the initial token of the string (using the lookahead-token mechanism
 * implemented there).  This provides a way to tell the grammar to parse
 * something other than the usual list of SQL commands.
 */
%token		MODE_TYPE_NAME
%token		MODE_PLPGSQL_EXPR
%token		MODE_PLPGSQL_ASSIGN1
%token		MODE_PLPGSQL_ASSIGN2
%token		MODE_PLPGSQL_ASSIGN3


/* Precedence: lowest to highest */
%nonassoc	SET				/* see relation_expr_opt_alias */
%left		UNION EXCEPT
%left		INTERSECT
%left		OR
%left		AND
%right		NOT
%nonassoc	IS ISNULL NOTNULL	/* IS sets precedence for IS NULL, etc */
%nonassoc	'<' '>' '=' LESS_EQUALS GREATER_EQUALS NOT_EQUALS
%nonassoc	BETWEEN IN_P LIKE ILIKE SIMILAR NOT_LA
%nonassoc	ESCAPE			/* ESCAPE must be just above LIKE/ILIKE/SIMILAR */

/* SQL/JSON related keywords */
%nonassoc	UNIQUE JSON
%nonassoc	KEYS OBJECT_P SCALAR VALUE_P
%nonassoc	WITH WITHOUT

/*
 * To support target_el without AS, it used to be necessary to assign IDENT an
 * explicit precedence just less than Op.  While that's not really necessary
 * since we removed postfix operators, it's still helpful to do so because
 * there are some other unreserved keywords that need precedence assignments.
 * If those keywords have the same precedence as IDENT then they clearly act
 * the same as non-keywords, reducing the risk of unwanted precedence effects.
 *
 * We need to do this for PARTITION, RANGE, ROWS, and GROUPS to support
 * opt_existing_window_name (see comment there).
 *
 * The frame_bound productions UNBOUNDED PRECEDING and UNBOUNDED FOLLOWING
 * are even messier: since UNBOUNDED is an unreserved keyword (per spec!),
 * there is no principled way to distinguish these from the productions
 * a_expr PRECEDING/FOLLOWING.  We hack this up by giving UNBOUNDED slightly
 * lower precedence than PRECEDING and FOLLOWING.  At present this doesn't
 * appear to cause UNBOUNDED to be treated differently from other unreserved
 * keywords anywhere else in the grammar, but it's definitely risky.  We can
 * blame any funny behavior of UNBOUNDED on the SQL standard, though.
 *
 * To support CUBE and ROLLUP in GROUP BY without reserving them, we give them
 * an explicit priority lower than '(', so that a rule with CUBE '(' will shift
 * rather than reducing a conflicting rule that takes CUBE as a function name.
 * Using the same precedence as IDENT seems right for the reasons given above.
 */
%nonassoc	UNBOUNDED		/* ideally would have same precedence as IDENT */
%nonassoc	IDENT PARTITION RANGE ROWS GROUPS PRECEDING FOLLOWING CUBE ROLLUP
%left		Op OPERATOR		/* multi-character ops and user-defined operators */
%left		'+' '-'
%left		'*' '/' '%'
%left		'^'
/* Unary Operators */
%left		AT				/* sets precedence for AT TIME ZONE */
%left		COLLATE
%right		UMINUS
%left		'[' ']'
%left		'(' ')'
%left		TYPECAST
%left		'.'
/*
 * These might seem to be low-precedence, but actually they are not part
 * of the arithmetic hierarchy at all in their use as JOIN operators.
 * We make them high-precedence to support their use as function names.
 * They wouldn't be given a precedence at all, were it not that we need
 * left-associativity among the JOIN rules themselves.
 */
%left		JOIN CROSS LEFT FULL RIGHT INNER_P NATURAL

%%

/*
 *	The target production for the whole parse.
 *
 * Ordinarily we parse a list of statements, but if we see one of the
 * special MODE_XXX symbols as first token, we parse something else.
 * The options here correspond to enum RawParseMode, which see for details.
 */
parse_toplevel:
			stmtmulti
			{
// C: 				pg_yyget_extra(yyscanner)->parsetree = $1;
// C: 				(void) yynerrs;		/* suppress compiler warning */
out.stmts = $1;
}
			| MODE_TYPE_NAME Typename
			{

// C: 				pg_yyget_extra(yyscanner)->parsetree = list_make1($2);


yyerror(&yyflocs[(1) - 1], "type name parser mode is not supported");
YYERROR();
}
			| MODE_PLPGSQL_EXPR PLpgSQL_Expr
			{

// C: 				pg_yyget_extra(yyscanner)->parsetree =
// C: 					list_make1(makeRawStmt($2, 0));


yyerror(&yyflocs[(1) - 1], "PL/pgSQL expression parser mode is not supported");
YYERROR();
}
			| MODE_PLPGSQL_ASSIGN1 PLAssignStmt
			{

// C: 				PLAssignStmt *n = (PLAssignStmt *) $2;

// C: 				n->nnames = 1;
// C: 				pg_yyget_extra(yyscanner)->parsetree =
// C: 					list_make1(makeRawStmt((Node *) n, 0));


yyerror(&yyflocs[(1) - 1], "PL/pgSQL assignment parser mode is not supported");
YYERROR();
}
			| MODE_PLPGSQL_ASSIGN2 PLAssignStmt
			{

// C: 				PLAssignStmt *n = (PLAssignStmt *) $2;

// C: 				n->nnames = 2;
// C: 				pg_yyget_extra(yyscanner)->parsetree =
// C: 					list_make1(makeRawStmt((Node *) n, 0));


yyerror(&yyflocs[(1) - 1], "PL/pgSQL assignment parser mode is not supported");
YYERROR();
}
			| MODE_PLPGSQL_ASSIGN3 PLAssignStmt
			{

// C: 				PLAssignStmt *n = (PLAssignStmt *) $2;

// C: 				n->nnames = 3;
// C: 				pg_yyget_extra(yyscanner)->parsetree =
// C: 					list_make1(makeRawStmt((Node *) n, 0));


yyerror(&yyflocs[(1) - 1], "PL/pgSQL assignment parser mode is not supported");
YYERROR();
}
		;

/*
 * At top level, we wrap each stmt with a RawStmt node carrying start location
 * and length of the stmt's text.  Notice that the start loc/len are driven
 * entirely from semicolon locations (@2).  It would seem natural to use
 * @1 or @3 to get the true start location of a stmt, but that doesn't work
 * for statements that can start with empty nonterminals (opt_with_clause is
 * the main offender here); as noted in the comments for YYLLOC_DEFAULT,
 * we'd get -1 for the location in such cases.
 * We also take care to discard empty statements entirely.
 */
stmtmulti:	stmtmulti ';' toplevel_stmt
				{
// C: 					if ($1 != NIL)
// C: 					{
// C: 						/* update length of previous stmt */
// C: 						updateRawStmtEnd(llast_node(RawStmt, $1), @2);
// C: 					}
// C: 					if ($3 != NULL)
// C: 						$$ = lappend($1, makeRawStmt($3, @2 + 1));
// C: 					else
// C: 						$$ = $1;
let mut list: Vec<ast::Node> = $1;
let stmt: ast::Node = $3;
let semi = @2.first as i32;
if let Some(ast::Node::RawStmt(raw)) = list.last_mut() {
    raw.stmt_len = semi - raw.stmt_location;
}
if !stmt.is_empty() {
    list.push(ast::Node::RawStmt(ast::RawStmt::new(stmt, semi + 1)));
}
$$ = list;
}
			| toplevel_stmt
				{
// C: 					if ($1 != NULL)
// C: 						$$ = list_make1(makeRawStmt($1, 0));
// C: 					else
// C: 						$$ = NIL;
let stmt: ast::Node = $1;
if stmt.is_empty() {
    $$ = Vec::new();
} else {
    $$ = vec![ast::Node::RawStmt(ast::RawStmt::new(stmt, 0))];
}
}
		;

/*
 * toplevel_stmt includes BEGIN and END.  stmt does not include them, because
 * those words have different meanings in function bodies.
 */
toplevel_stmt:
			stmt
			| TransactionStmtLegacy
		;

stmt:
			AlterEventTrigStmt {
// 第二十六片起直译（ALTER EVENT TRIGGER ENABLE|DISABLE|ENABLE ALWAYS|REPLICA）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterEventTrigStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER EVENT TRIGGER is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterCollationStmt {
// 第二十五片起直译（ALTER COLLATION … REFRESH VERSION）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterCollationStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER COLLATION is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterDatabaseStmt {
// 第二十八片起直译（[WITH] createdb_opt_list / SET TABLESPACE 全形）；
// REFRESH COLLATION VERSION 形态产出独立节点（上游同），一并放行。
let node: ast::Node = $1;
if !matches!(
    node,
    ast::Node::AlterDatabaseStmt(_) | ast::Node::AlterDatabaseRefreshCollStmt(_)
) {
    yyerror(&yyflocs[(1) - 1], "ALTER DATABASE is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterDatabaseSetStmt {
// 第二十八片起直译（复用第二十片 SetResetClause 的 VariableSetStmt 面）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterDatabaseSetStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER DATABASE SET is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterDefaultPrivilegesStmt {
// 第二十七片起直译（IN SCHEMA/FOR ROLE 选项 + DefACLAction →
// GrantStmt{ACL_TARGET_DEFAULTS}）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterDefaultPrivilegesStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER DEFAULT PRIVILEGES is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterDomainStmt {
// 第三十一片起直译（ALTER DOMAIN 七形态：SET/DROP DEFAULT、SET/DROP
// NOT NULL、ADD/DROP/VALIDATE CONSTRAINT）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterDomainStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER DOMAIN is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterEnumStmt {
// 第二十五片起直译（ALTER TYPE … ADD VALUE|RENAME VALUE 全族）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterEnumStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER TYPE enum form is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterExtensionStmt {
// 第二十九片起直译（ALTER EXTENSION UPDATE（TO 'v' 全选项族））。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterExtensionStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER EXTENSION is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterExtensionContentsStmt {
// 第二十九片起直译（ALTER EXTENSION ADD/DROP 全对象族（object_type_name/any_name/AGGREGATE/CAST/DOMAIN/FUNCTION/OPERATOR/OPERATOR CLASS|FAMILY/PROCEDURE/ROUTINE/TRANSFORM/TYPE））。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterExtensionContentsStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER EXTENSION ADD/DROP is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterFdwStmt {
// 第二十九片起直译（ALTER FOREIGN DATA WRAPPER（fdw_options/alter_generic_options 两形态））。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterFdwStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER FOREIGN DATA WRAPPER is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterForeignServerStmt {
// 第二十九片起直译（ALTER SERVER（VERSION/OPTIONS 三形态））。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterForeignServerStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER SERVER is not supported");
    YYERROR();
}
$$ = node;
}
				| AlterFunctionStmt
				| AlterGroupStmt {
// 第三十一片起直译（ALTER GROUP ADD|DROP USER → 上游同形 AlterRoleStmt）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterRoleStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER GROUP is not supported");
    YYERROR();
}
$$ = node;
}
				| AlterObjectDependsStmt {
// 第二十六片起支持 ALTER TRIGGER … [NO] DEPENDS ON EXTENSION；第三十一
// 片补 FUNCTION/PROCEDURE/ROUTINE/MATERIALIZED VIEW/INDEX 全族。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterObjectDependsStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER ... DEPENDS ON is not supported");
    YYERROR();
}
$$ = node;
}
				| AlterObjectSchemaStmt
			// 第三十片起直译（SET SCHEMA 全对象族 27 臂全译——规则内不再
			// 有桩形态，门退役为直通成员）。
				| AlterOwnerStmt
			// 第三十片起直译（OWNER TO 全对象族 24 臂全译——同上）。
				| AlterOperatorStmt
			| AlterTypeStmt {
// 第三十一片起直译（ALTER TYPE name SET (operator_def_list)）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterTypeStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER TYPE form is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterPolicyStmt {
// 第二十七片起直译（TO roles/USING/WITH CHECK 全形）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterPolicyStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER POLICY is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterSeqStmt
			| AlterSystemStmt {
// 第二十八片起直译（generic_set/generic_reset 的 VariableSetStmt 产物）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterSystemStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER SYSTEM is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterTableStmt {
// 第三十二片起全部宿主（TABLE/INDEX/SEQUENCE/VIEW/MATERIALIZED VIEW/
// FOREIGN TABLE 的 alter_table_cmds 与 ALL IN TABLESPACE 的
// AlterTableMoveAllStmt）均直译；门保留为纯节点兜底。
let node: ast::Node = $1;
if !matches!(
    node,
    ast::Node::AlterTableStmt(_) | ast::Node::AlterTableMoveAllStmt(_)
) {
    yyerror(&yyflocs[(1) - 1], "only ALTER TABLE/INDEX subcommands are supported");
    YYERROR();
}
$$ = node;
}
			| AlterTblSpcStmt {
// 第二十八片起直译（SET|RESET reloptions → AlterTableSpaceOptionsStmt）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterTableSpaceOptionsStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER TABLESPACE is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterCompositeTypeStmt {
// 第二十五片起直译（ALTER TYPE … ADD|DROP|ALTER ATTRIBUTE →
// AlterTableStmt { objtype = OBJECT_TYPE }； AlterTableStmt 门继续兜底）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterTableStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER TYPE ADD/DROP ATTRIBUTE is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterPublicationStmt {
// 第二十九片起直译（ALTER PUBLICATION（SET definition + ADD/SET/DROP 对象族））。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterPublicationStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER PUBLICATION is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterRoleSetStmt {
// 第二十七片起直译（ALTER ROLE|USER RoleSpec|ALL [IN DATABASE db]
// SET|RESET …）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterRoleSetStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER ROLE SET is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterRoleStmt {
// 第二十七片起直译（ALTER ROLE|USER opt_with AlterOptRoleList 全选项
// 族）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterRoleStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER ROLE is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterSubscriptionStmt {
// 第二十九片起直译（ALTER SUBSCRIPTION 九形态（SET/CONNECTION/REFRESH/ADD|DROP|SET PUBLICATION/ENABLE/DISABLE/SKIP））。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterSubscriptionStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER SUBSCRIPTION is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterStatsStmt {
// 第二十八片起直译（[IF EXISTS] … SET STATISTICS <n>）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterStatsStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER STATISTICS is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterTSConfigurationStmt {
// 第二十五片起直译（ADD|ALTER|DROP MAPPING 六形态）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterTSConfigurationStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER TEXT SEARCH CONFIGURATION is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterTSDictionaryStmt {
// 第二十五片起直译（ALTER TEXT SEARCH DICTIONARY … (…)）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterTSDictionaryStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER TEXT SEARCH DICTIONARY is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterUserMappingStmt {
// 第二十九片起直译（ALTER USER MAPPING（OPTIONS））。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterUserMappingStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER USER MAPPING is not supported");
    YYERROR();
}
$$ = node;
}
			| AnalyzeStmt
			| CallStmt
			| CheckPointStmt {
// 第二十八片起直译（叶节点，无字段）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CheckPointStmt) {
    yyerror(&yyflocs[(1) - 1], "CHECKPOINT is not supported");
    YYERROR();
}
$$ = node;
}
			| ClosePortalStmt
			| ClusterStmt {
// 第二十八片起直译（四形态：verbose/'(opts)'/pre-8.3 ON 形/全库）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::ClusterStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CLUSTER is not supported");
    YYERROR();
}
$$ = node;
}
			| CommentStmt {
// 第三十一片起直译（COMMENT ON 全对象族 + comment_text）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CommentStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "COMMENT ON is not supported");
    YYERROR();
}
$$ = node;
}
			| ConstraintsSetStmt
			| CopyStmt
			| CreateAmStmt {
// 第二十五片起直译（CREATE ACCESS METHOD name TYPE … HANDLER …）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateAmStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE ACCESS METHOD is not supported");
    YYERROR();
}
$$ = node;
}
			| CreateAsStmt {
// CREATE TABLE … AS SELECT（CTAS）与 CREATE MATERIALIZED VIEW（第二十三片）
// 都产出 CreateTableAsStmt（objtype 区分）；SELECT INTO 等非 CreateTableAsStmt
// 产物仍在此显式拒绝。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateTableAsStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE TABLE AS form is not supported");
    YYERROR();
}
$$ = node;
}
			| CreateAssertionStmt {
// 第三十一片起按 PA8 AST 镜像口径直译（CreateAssertionStmt + Assertion）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateAssertionStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE ASSERTION is not yet implemented");
    YYERROR();
}
$$ = node;
}
				| CreateCastStmt
				| CreateConversionStmt {
// 第三十二片起直译（CreateConversionStmt）；门保留为纯节点兜底。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateConversionStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE CONVERSION is not supported");
    YYERROR();
}
$$ = node;
}
				| CreateDomainStmt {
// 第三十一片起直译（CREATE DOMAIN any_name opt_as Typename ColQualList）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateDomainStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE DOMAIN is not supported");
    YYERROR();
}
$$ = node;
}
				| CreateExtensionStmt {
// 第三十一片起直译（CREATE EXTENSION + schema/new_version/cascade 选项）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateExtensionStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE EXTENSION is not supported");
    YYERROR();
}
$$ = node;
}
				| CreateFdwStmt {
// 第二十九片起直译（CREATE FOREIGN DATA WRAPPER（opt_fdw_options + OPTIONS 全族））。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateFdwStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE FOREIGN DATA WRAPPER is not supported");
    YYERROR();
}
$$ = node;
}
				| CreateForeignServerStmt {
// 第二十九片起直译（CREATE SERVER（TYPE/VERSION/OPTIONS/IF NOT EXISTS 全族））。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateForeignServerStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE SERVER is not supported");
    YYERROR();
}
$$ = node;
}
				| CreateForeignTableStmt {
// 第三十一片起直译（CREATE FOREIGN TABLE 四形态，base.relkind = 'f'）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateForeignTableStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE FOREIGN TABLE is not supported");
    YYERROR();
}
$$ = node;
}
				| CreateFunctionStmt
			| CreateGroupStmt {
// 第二十七片起直译（CREATE GROUP 与 CREATE ROLE/USER 同产出
// CreateRoleStmt，stmt_type 区分）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateRoleStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE GROUP is not supported");
    YYERROR();
}
$$ = node;
}
			| CreateMatViewStmt
			| CreateOpClassStmt {
// 第二十五片起直译（CREATE OPERATOR CLASS … AS opclass_item_list）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateOpClassStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE OPERATOR CLASS is not supported");
    YYERROR();
}
$$ = node;
}
			| CreateOpFamilyStmt {
// 第二十五片起直译（CREATE OPERATOR FAMILY … USING …）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateOpFamilyStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE OPERATOR FAMILY is not supported");
    YYERROR();
}
$$ = node;
}
			| CreatePublicationStmt {
// 第二十九片起直译（CREATE PUBLICATION（FOR ALL TABLES/pub_obj_list + WITH (opts) 全族））。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreatePublicationStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE PUBLICATION is not supported");
    YYERROR();
}
$$ = node;
}
			| AlterOpFamilyStmt {
// 第二十五片起直译（ALTER OPERATOR FAMILY … ADD|DROP …）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::AlterOpFamilyStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER OPERATOR FAMILY is not supported");
    YYERROR();
}
$$ = node;
}
			| CreatePolicyStmt {
// 第二十七片起直译（AS PERMISSIVE|RESTRICTIVE/FOR cmd/TO roles/
// USING/WITH CHECK 全形）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreatePolicyStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE POLICY is not supported");
    YYERROR();
}
$$ = node;
}
			| CreatePLangStmt {
// 第三十一片起直译（参数缺失形态产出 CreateExtensionStmt——上游同；
// HANDLER 形态产出 CreatePLangStmt）。
let node: ast::Node = $1;
if !matches!(
    node,
    ast::Node::CreatePLangStmt(_) | ast::Node::CreateExtensionStmt(_)
) {
    yyerror(&yyflocs[(1) - 1], "CREATE LANGUAGE is not supported");
    YYERROR();
}
$$ = node;
}
			| CreateSchemaStmt
			| CreateSeqStmt
			| CreateStmt {
// 非基础形态（OF type / PARTITION OF）的动作桩返回 Node::Empty：显式拒绝。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE TABLE form is not supported");
    YYERROR();
}
$$ = node;
}
			| CreateSubscriptionStmt {
// 第二十九片起直译（CREATE SUBSCRIPTION（CONNECTION/PUBLICATION/WITH (opts) 全族））。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateSubscriptionStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE SUBSCRIPTION is not supported");
    YYERROR();
}
$$ = node;
}
			| CreateStatsStmt {
// 第二十八片起直译（[IF NOT EXISTS] name [(types)] ON params FROM rels）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateStatsStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE STATISTICS is not supported");
    YYERROR();
}
$$ = node;
}
			| CreateTableSpaceStmt {
// 第二十八片起直译（OWNER/LOCATION 全形；WITH (reloptions) 维持
// opt_reloptions 门既有拒绝）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateTableSpaceStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE TABLESPACE is not supported");
    YYERROR();
}
$$ = node;
}
				| CreateTransformStmt
				| CreateTrigStmt {
// 第二十六片起直译（CREATE [OR REPLACE] [CONSTRAINT] TRIGGER 全族）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateTrigStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE TRIGGER is not supported");
    YYERROR();
}
$$ = node;
}
			| CreateEventTrigStmt {
// 第二十六片起直译（CREATE EVENT TRIGGER 全族）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateEventTrigStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE EVENT TRIGGER is not supported");
    YYERROR();
}
$$ = node;
}
			| CreateRoleStmt {
// 第二十七片起直译（CREATE ROLE/USER/GROUP 三形态同产出
// CreateRoleStmt，stmt_type 区分）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateRoleStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE ROLE is not supported");
    YYERROR();
}
$$ = node;
}
			| CreateUserStmt {
// 第二十七片起直译（CREATE USER 与 CREATE ROLE/USER 同产出
// CreateRoleStmt，stmt_type 区分）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateRoleStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE USER is not supported");
    YYERROR();
}
$$ = node;
}
			| CreateUserMappingStmt {
// 第二十九片起直译（CREATE USER MAPPING（auth_ident/OPTIONS/IF NOT EXISTS 全族））。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreateUserMappingStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE USER MAPPING is not supported");
    YYERROR();
}
$$ = node;
}
			| CreatedbStmt {
// 第二十八片起直译（createdb_opt_list 全选项族）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::CreatedbStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE DATABASE is not supported");
    YYERROR();
}
$$ = node;
}
			| DeallocateStmt
			| DeclareCursorStmt
				| DefineStmt {
// 第二十四片起支持 CREATE [OR REPLACE] AGGREGATE（新旧语法）与 CREATE OPERATOR；
// 第二十五片起 CREATE TYPE（壳/属性形态 DefineStmt + Composite/Enum/Range
// 专用节点）与 TEXT SEARCH / COLLATION 全部转直译——本门成为纯节点门
// （四类产物之外即为语法不可能形态）。
let node = crate::dialect::pg::actions::take_node(&mut yyframe, 1);
if !matches!(
    node,
    ast::Node::DefineStmt(_)
        | ast::Node::CompositeTypeStmt(_)
        | ast::Node::CreateEnumStmt(_)
        | ast::Node::CreateRangeStmt(_)
) {
    yyerror(&yyflocs[(1) - 1], "CREATE TYPE/COLLATION/TEXT SEARCH is not supported");
    YYERROR();
}
$$ = node;
}
				| DeleteStmt
				| DiscardStmt
				| DoStmt
				| DropCastStmt
				| DropOpClassStmt {
// 第二十五片起直译（DROP OPERATOR CLASS … USING …）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::DropStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "DROP OPERATOR CLASS is not supported");
    YYERROR();
}
$$ = node;
}
			| DropOpFamilyStmt {
// 第二十五片起直译（DROP OPERATOR FAMILY … USING …）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::DropStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "DROP OPERATOR FAMILY is not supported");
    YYERROR();
}
$$ = node;
}
			| DropOwnedStmt {
// 第二十九片起直译（DROP OWNED BY role_list [CASCADE|RESTRICT]）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::DropOwnedStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "DROP OWNED is not supported");
    YYERROR();
}
$$ = node;
}
			| DropStmt
			| DropSubscriptionStmt {
// 第二十九片起直译（DROP SUBSCRIPTION（[IF EXISTS] + drop behavior））。
let node: ast::Node = $1;
if !matches!(node, ast::Node::DropSubscriptionStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "DROP SUBSCRIPTION is not supported");
    YYERROR();
}
$$ = node;
}
			| DropTableSpaceStmt {
// 第二十八片起直译（[IF EXISTS] 两形态）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::DropTableSpaceStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "DROP TABLESPACE is not supported");
    YYERROR();
}
$$ = node;
}
				| DropTransformStmt
				| DropRoleStmt {
// 第三十一片起直译（DROP ROLE|USER|GROUP [IF EXISTS] role_list）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::DropRoleStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "DROP ROLE/USER/GROUP is not supported");
    YYERROR();
}
$$ = node;
}
			| DropUserMappingStmt {
// 第二十九片起直译（DROP USER MAPPING（[IF EXISTS]））。
let node: ast::Node = $1;
if !matches!(node, ast::Node::DropUserMappingStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "DROP USER MAPPING is not supported");
    YYERROR();
}
$$ = node;
}
			| DropdbStmt {
// 第二十八片起直译（[IF EXISTS] + (FORCE) 两选项形态）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::DropdbStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "DROP DATABASE is not supported");
    YYERROR();
}
$$ = node;
}
			| ExecuteStmt
			| ExplainStmt
			| FetchStmt
			| GrantStmt {
// 第二十七片起直译（GRANT … ON … TO … 全族；DefACLAction 同产出
// GrantStmt，仅经 AlterDefaultPrivilegesStmt 到达顶层）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::GrantStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "GRANT is not supported");
    YYERROR();
}
$$ = node;
}
			| GrantRoleStmt {
// 第二十七片起直译（GRANT role[, …] TO role[, …] [WITH opts]）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::GrantRoleStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "GRANT role membership is not supported");
    YYERROR();
}
$$ = node;
}
			| ImportForeignSchemaStmt {
// 第二十九片起直译（IMPORT FOREIGN SCHEMA（LIMIT TO/EXCEPT/ALL 全族））。
let node: ast::Node = $1;
if !matches!(node, ast::Node::ImportForeignSchemaStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "IMPORT FOREIGN SCHEMA is not supported");
    YYERROR();
}
$$ = node;
}
			| IndexStmt
			| InsertStmt
			| ListenStmt
			| RefreshMatViewStmt
			| LoadStmt {
// 第二十八片起直译（LOAD 'file'）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::LoadStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "LOAD is not supported");
    YYERROR();
}
$$ = node;
}
			| LockStmt
			| MergeStmt
			| NotifyStmt
			| PrepareStmt
			| ReassignOwnedStmt {
// 第二十九片起直译（REASSIGN OWNED BY role_list TO RoleSpec）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::ReassignOwnedStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "REASSIGN OWNED is not supported");
    YYERROR();
}
$$ = node;
}
			| ReindexStmt {
// 第二十八片起直译（INDEX/TABLE/SCHEMA/DATABASE/SYSTEM 全形态 +
// '(opts)' + CONCURRENTLY）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::ReindexStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "REINDEX is not supported");
    YYERROR();
}
$$ = node;
}
				| RemoveAggrStmt
				| RemoveFuncStmt
				| RemoveOperStmt
			// 第三十片起 RenameStmt 全对象族 37 桩臂全译（+片 21/26/27 既有
			// 已译面）——规则内不再有桩形态，门退役为直通成员。
				| RenameStmt
				| RevokeStmt {
// 第二十七片起直译（REVOKE 两臂同产出 GrantStmt{is_grant=false}）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::GrantStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "REVOKE is not supported");
    YYERROR();
}
$$ = node;
}
			| RevokeRoleStmt {
// 第二十七片起直译（REVOKE role 两臂同产出 GrantRoleStmt）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::GrantRoleStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "REVOKE role membership is not supported");
    YYERROR();
}
$$ = node;
}
			| RuleStmt {
// 第二十六片起直译（CREATE [OR REPLACE] RULE 全族）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::RuleStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE RULE is not supported");
    YYERROR();
}
$$ = node;
}
			| SecLabelStmt {
// 第二十七片起直译（对象类型白名单内的 10 形态；FOREIGN TABLE/
// CONVERSION/STATISTICS/EXTENSION/PUBLICATION/SUBSCRIPTION 冷对象
// 在动作臂精确拒绝）。
let node: ast::Node = $1;
if !matches!(node, ast::Node::SecLabelStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "SECURITY LABEL is not supported");
    YYERROR();
}
$$ = node;
}
			| SelectStmt
			| TransactionStmt
			| TruncateStmt
			| UnlistenStmt
			| UpdateStmt
			| VacuumStmt
			| VariableResetStmt
			| VariableSetStmt
			| VariableShowStmt
			| ViewStmt {
// CREATE [OR REPLACE] [RECURSIVE] VIEW … AS SELECT 本片支持（RECURSIVE 为
// 第二十三片转正）；其余形态的桩仍返回 Node::Empty，在此显式拒绝。
let node: ast::Node = $1;
if !matches!(node, ast::Node::ViewStmt(_)) {
    yyerror(&yyflocs[(1) - 1], "CREATE VIEW form is not supported");
    YYERROR();
}
$$ = node;
}
			| /*EMPTY*/
				{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

/*
 * Generic supporting productions for DDL
 */
opt_single_name:
			ColId							{
// C:  $$ = $1;
// 上游 NULL 用空串占位（合法标识符不可能为空）；IndexStmt 再还原 None。
$$ = $1;
}
			| /* EMPTY */					{
// C:  $$ = NULL;
$$ = String::new();
}
		;

opt_qualified_name:
			any_name						{
// C:  $$ = $1;
$$ = $1;
}
			| /*EMPTY*/						{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

opt_concurrently:
			CONCURRENTLY					{
// C:  $$ = true;
$$ = true;
}
			| /*EMPTY*/						{
// C:  $$ = false;
$$ = false;
}
		;

opt_drop_behavior:
			CASCADE							{
// C:  $$ = DROP_CASCADE;
$$ = ast::DropBehavior::Cascade;
}
			| RESTRICT						{
// C:  $$ = DROP_RESTRICT;
$$ = ast::DropBehavior::Restrict;
}
			| /* EMPTY */					{
// C:  $$ = DROP_RESTRICT; /* default */
$$ = ast::DropBehavior::Restrict;
}
		;

/*****************************************************************************
 *
 * CALL statement
 *
 *****************************************************************************/

CallStmt:	CALL func_application
				{

// C: 					CallStmt   *n = makeNode(CallStmt);

// C: 					n->funccall = castNode(FuncCall, $2);
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::call_stmt(&mut yyframe, 2);
}

		;

/*****************************************************************************
 *
 * Create a new Postgres DBMS role
 *
 *****************************************************************************/

CreateRoleStmt:
			CREATE ROLE RoleId opt_with OptRoleList
				{
$$ = crate::dialect::pg::actions::create_role(&mut yyframe, ast::RoleStmtType::Role, 3, 5);
}
		;


opt_with:	WITH
			| WITH_LA
			| /*EMPTY*/
		;

/*
 * Options for CREATE ROLE and ALTER ROLE (also used by CREATE/ALTER USER
 * for backwards compatibility).  Note: the only option required by SQL99
 * is "WITH ADMIN name".
 */
OptRoleList:
			OptRoleList CreateOptRoleElem			{
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
			| /* EMPTY */							{
$$ = Vec::new();
}
		;

AlterOptRoleList:
			AlterOptRoleList AlterOptRoleElem		{
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
			| /* EMPTY */							{
$$ = Vec::new();
}
		;

AlterOptRoleElem:
			PASSWORD Sconst
				{
$$ = crate::dialect::pg::actions::def_elem_str(&mut yyframe, "password", 2, yyflocs[(1) - 1].first as i32);
}
			| PASSWORD NULL_P
				{
$$ = crate::dialect::pg::actions::def_elem_null("password", yyflocs[(1) - 1].first as i32);
}
			| ENCRYPTED PASSWORD Sconst
				{
$$ = crate::dialect::pg::actions::def_elem_str(&mut yyframe, "password", 3, yyflocs[(1) - 1].first as i32);
}
			| UNENCRYPTED PASSWORD Sconst
				{
yyerror(&yyflocs[(1) - 1], "UNENCRYPTED PASSWORD is no longer supported");
YYERROR();
$$ = crate::dialect::pg::actions::def_elem_str(&mut yyframe, "password", 3, yyflocs[(1) - 1].first as i32);
}
			| INHERIT
				{
$$ = crate::dialect::pg::actions::def_elem_bool("inherit", true, yyflocs[(1) - 1].first as i32);
}
			| CONNECTION LIMIT SignedIconst
				{
$$ = crate::dialect::pg::actions::def_elem_int(&mut yyframe, "connectionlimit", 3, yyflocs[(1) - 1].first as i32);
}
			| VALID UNTIL Sconst
				{
$$ = crate::dialect::pg::actions::def_elem_str(&mut yyframe, "validUntil", 3, yyflocs[(1) - 1].first as i32);
}
		/*	Supported but not documented for roles, for use by ALTER GROUP. */
			| USER role_list
				{
$$ = crate::dialect::pg::actions::def_elem_list(&mut yyframe, "rolemembers", 2, yyflocs[(1) - 1].first as i32);
}
			| IDENT
				{
$$ = match crate::dialect::pg::actions::role_option_ident(&mut yyframe, 1, yyflocs[(1) - 1].first as i32) {
    Ok(n) => n,
    Err(msg) => {
        // unrecognized role option：上游同文案（errmsg，parser_errposition）。
        yyerror(&yyflocs[(1) - 1], &msg);
        YYERROR();
        ast::Node::Empty
    }
};
}
		;

CreateOptRoleElem:
			AlterOptRoleElem			{
$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 1);
}
			/* The following are not supported by ALTER ROLE/USER/GROUP */
			| SYSID Iconst
				{
$$ = crate::dialect::pg::actions::def_elem_int(&mut yyframe, "sysid", 2, yyflocs[(1) - 1].first as i32);
}
			| ADMIN role_list
				{
$$ = crate::dialect::pg::actions::def_elem_list(&mut yyframe, "adminmembers", 2, yyflocs[(1) - 1].first as i32);
}
			| ROLE role_list
				{
$$ = crate::dialect::pg::actions::def_elem_list(&mut yyframe, "rolemembers", 2, yyflocs[(1) - 1].first as i32);
}
			| IN_P ROLE role_list
				{
$$ = crate::dialect::pg::actions::def_elem_list(&mut yyframe, "addroleto", 3, yyflocs[(1) - 1].first as i32);
}
			| IN_P GROUP_P role_list
				{
$$ = crate::dialect::pg::actions::def_elem_list(&mut yyframe, "addroleto", 3, yyflocs[(1) - 1].first as i32);
}
		;


/*****************************************************************************
 *
 * Create a new Postgres DBMS user (role with implied login ability)
 *
 *****************************************************************************/

CreateUserStmt:
			CREATE USER RoleId opt_with OptRoleList
				{
$$ = crate::dialect::pg::actions::create_role(&mut yyframe, ast::RoleStmtType::User, 3, 5);
}
		;


/*****************************************************************************
 *
 * Alter a postgresql DBMS role
 *
 *****************************************************************************/

AlterRoleStmt:
			ALTER ROLE RoleSpec opt_with AlterOptRoleList
				 {
$$ = crate::dialect::pg::actions::alter_role(&mut yyframe, 3, 5);
}
			| ALTER USER RoleSpec opt_with AlterOptRoleList
				 {
$$ = crate::dialect::pg::actions::alter_role(&mut yyframe, 3, 5);
}
		;

opt_in_database:
			   /* EMPTY */					{
$$ = String::new();
}
			| IN_P DATABASE name	{
$$ = crate::dialect::pg::actions::take_str(&mut yyframe, 3);
}
		;

AlterRoleSetStmt:
			ALTER ROLE RoleSpec opt_in_database SetResetClause
				{
$$ = crate::dialect::pg::actions::alter_role_set(&mut yyframe, Some(3), 4, 5);
}
			| ALTER ROLE ALL opt_in_database SetResetClause
				{
$$ = crate::dialect::pg::actions::alter_role_set(&mut yyframe, None, 4, 5);
}
			| ALTER USER RoleSpec opt_in_database SetResetClause
				{
$$ = crate::dialect::pg::actions::alter_role_set(&mut yyframe, Some(3), 4, 5);
}
			| ALTER USER ALL opt_in_database SetResetClause
				{
$$ = crate::dialect::pg::actions::alter_role_set(&mut yyframe, None, 4, 5);
}
		;


/*****************************************************************************
 *
 * Drop a postgresql DBMS role
 *
 * XXX Ideally this would have CASCADE/RESTRICT options, but a role
 * might own objects in multiple databases, and there is presently no way to
 * implement cascading to other databases.  So we always behave as RESTRICT.
 *****************************************************************************/

DropRoleStmt:
			DROP ROLE role_list
				{

// C: 					DropRoleStmt *n = makeNode(DropRoleStmt);

// C: 					n->missing_ok = false;
// C: 					n->roles = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_role(&mut yyframe, 3, false);
}
			| DROP ROLE IF_P EXISTS role_list
				{

// C: 					DropRoleStmt *n = makeNode(DropRoleStmt);

// C: 					n->missing_ok = true;
// C: 					n->roles = $5;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_role(&mut yyframe, 5, true);
}
			| DROP USER role_list
				{

// C: 					DropRoleStmt *n = makeNode(DropRoleStmt);

// C: 					n->missing_ok = false;
// C: 					n->roles = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_role(&mut yyframe, 3, false);
}
			| DROP USER IF_P EXISTS role_list
				{

// C: 					DropRoleStmt *n = makeNode(DropRoleStmt);

// C: 					n->roles = $5;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_role(&mut yyframe, 5, true);
}
			| DROP GROUP_P role_list
				{

// C: 					DropRoleStmt *n = makeNode(DropRoleStmt);

// C: 					n->missing_ok = false;
// C: 					n->roles = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_role(&mut yyframe, 3, false);
}
			| DROP GROUP_P IF_P EXISTS role_list
				{

// C: 					DropRoleStmt *n = makeNode(DropRoleStmt);

// C: 					n->missing_ok = true;
// C: 					n->roles = $5;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_role(&mut yyframe, 5, true);
}
			;


/*****************************************************************************
 *
 * Create a postgresql group (role without login ability)
 *
 *****************************************************************************/

CreateGroupStmt:
			CREATE GROUP_P RoleId opt_with OptRoleList
				{
$$ = crate::dialect::pg::actions::create_role(&mut yyframe, ast::RoleStmtType::Group, 3, 5);
}
		;


/*****************************************************************************
 *
 * Alter a postgresql group
 *
 *****************************************************************************/

AlterGroupStmt:
			ALTER GROUP_P RoleSpec add_drop USER role_list
				{

// C: 					AlterRoleStmt *n = makeNode(AlterRoleStmt);

// C: 					n->role = $3;
// C: 					n->action = $4;
// C: 					n->options = list_make1(makeDefElem("rolemembers",
// C: 														(Node *) $6, @6));
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_group(&mut yyframe, 3, 4, 6, yyflocs[(6) - 1].first as i32);
}
		;

add_drop:	ADD_P									{
// C:  $$ = +1;
/* 第二十九片：上游 char +1/-1 经既有 <ival> 通道（D-42 口径）。 */
$$ = 1;
}
			| DROP									{
// C:  $$ = -1;
$$ = -1;
}
		;


/*****************************************************************************
 *
 * Manipulate a schema
 *
 *****************************************************************************/

CreateSchemaStmt:
			CREATE SCHEMA opt_single_name AUTHORIZATION RoleSpec OptSchemaEltList
				{

// C: 					CreateSchemaStmt *n = makeNode(CreateSchemaStmt);

// C: 					/* One can omit the schema name or the authorization id. */
// C: 					n->schemaname = $3;
// C: 					n->authrole = $5;
// C: 					n->schemaElts = $6;
// C: 					n->if_not_exists = false;
// C: 					$$ = (Node *) n;

$$ = match crate::dialect::pg::actions::create_schema(&mut yyframe, 3, Some(5), 6, false) {
    Some(n) => n,
    None => {
        // 内嵌子语句形态本片未译：显式拒绝，不静默丢。
        yyerror(&yyflocs[(6) - 1], "CREATE SCHEMA schema elements are not supported");
        YYERROR();
        ast::Node::Empty
    }
};
}
			| CREATE SCHEMA ColId OptSchemaEltList
				{

// C: 					CreateSchemaStmt *n = makeNode(CreateSchemaStmt);

// C: 					/* ...but not both */
// C: 					n->schemaname = $3;
// C: 					n->authrole = NULL;
// C: 					n->schemaElts = $4;
// C: 					n->if_not_exists = false;
// C: 					$$ = (Node *) n;

$$ = match crate::dialect::pg::actions::create_schema(&mut yyframe, 3, None, 4, false) {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(4) - 1], "CREATE SCHEMA schema elements are not supported");
        YYERROR();
        ast::Node::Empty
    }
};
}
			| CREATE SCHEMA IF_P NOT EXISTS opt_single_name AUTHORIZATION RoleSpec OptSchemaEltList
				{

// C: 					CreateSchemaStmt *n = makeNode(CreateSchemaStmt);

// C: 					/* schema name can be omitted here, too */
// C: 					n->schemaname = $6;
// C: 					n->authrole = $8;
// C: 					if ($9 != NIL)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_FEATURE_NOT_SUPPORTED),
// C: 								 errmsg("CREATE SCHEMA IF NOT EXISTS cannot include schema elements"),
// C: 								 parser_errposition(@9)));
// C: 					n->schemaElts = $9;
// C: 					n->if_not_exists = true;
// C: 					$$ = (Node *) n;

$$ = match crate::dialect::pg::actions::create_schema(&mut yyframe, 6, Some(8), 9, true) {
    Some(n) => n,
    None => {
        // 上游同文案：CREATE SCHEMA IF NOT EXISTS 不能带内嵌元素。
        yyerror(&yyflocs[(9) - 1], "CREATE SCHEMA IF NOT EXISTS cannot include schema elements");
        YYERROR();
        ast::Node::Empty
    }
};
}
			| CREATE SCHEMA IF_P NOT EXISTS ColId OptSchemaEltList
				{

// C: 					CreateSchemaStmt *n = makeNode(CreateSchemaStmt);

// C: 					/* ...but not here */
// C: 					n->schemaname = $6;
// C: 					n->authrole = NULL;
// C: 					if ($7 != NIL)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_FEATURE_NOT_SUPPORTED),
// C: 								 errmsg("CREATE SCHEMA IF NOT EXISTS cannot include schema elements"),
// C: 								 parser_errposition(@7)));
// C: 					n->schemaElts = $7;
// C: 					n->if_not_exists = true;
// C: 					$$ = (Node *) n;

$$ = match crate::dialect::pg::actions::create_schema(&mut yyframe, 6, None, 7, true) {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(7) - 1], "CREATE SCHEMA IF NOT EXISTS cannot include schema elements");
        YYERROR();
        ast::Node::Empty
    }
};
}
		;

OptSchemaEltList:
			OptSchemaEltList schema_stmt
				{

// C: 					if (@$ < 0)			/* see comments for YYLLOC_DEFAULT */
// C: 						@$ = @2;
// C: 					$$ = lappend($1, $2);

$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
			| /* EMPTY */
				{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

/*
 *	schema_stmt are the ones that can show up inside a CREATE SCHEMA
 *	statement (in addition to by themselves).
 */
schema_stmt:
			CreateStmt
			| IndexStmt
			| CreateSeqStmt
			| CreateTrigStmt
			| GrantStmt
			| ViewStmt
		;


/*****************************************************************************
 *
 * Set PG internal variable
 *	  SET name TO 'var_value'
 * Include SQL syntax (thomas 1997-10-22):
 *	  SET TIME ZONE 'var_value'
 *
 *****************************************************************************/

VariableSetStmt:
			SET set_rest
				{

// C: 					VariableSetStmt *n = $2;

// C: 					n->is_local = false;
// C: 					$$ = (Node *) n;

$$ = match crate::dialect::pg::actions::vset_with_local(&mut yyframe, false, 2) {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(2) - 1], "SET internal form is not supported");
        YYERROR();
        ast::Node::Empty
    }
};
}
			| SET LOCAL set_rest
				{

// C: 					VariableSetStmt *n = $3;

// C: 					n->is_local = true;
// C: 					$$ = (Node *) n;

$$ = match crate::dialect::pg::actions::vset_with_local(&mut yyframe, true, 3) {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(3) - 1], "SET internal form is not supported");
        YYERROR();
        ast::Node::Empty
    }
};
}
			| SET SESSION set_rest
				{

// C: 					VariableSetStmt *n = $3;

// C: 					n->is_local = false;
// C: 					$$ = (Node *) n;

$$ = match crate::dialect::pg::actions::vset_with_local(&mut yyframe, false, 3) {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(3) - 1], "SET internal form is not supported");
        YYERROR();
        ast::Node::Empty
    }
};
}
		;

set_rest:
			TRANSACTION transaction_mode_list
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_SET_MULTI;
// C: 					n->name = "TRANSACTION";
// C: 					n->args = $2;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::vset_multi(&mut yyframe, "TRANSACTION", 2);
}
			| SESSION CHARACTERISTICS AS TRANSACTION transaction_mode_list
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_SET_MULTI;
// C: 					n->name = "SESSION CHARACTERISTICS";
// C: 					n->args = $5;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::vset_multi(&mut yyframe, "SESSION CHARACTERISTICS", 5);
}
			| set_rest_more
			;

generic_set:
			var_name TO var_list
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_SET_VALUE;
// C: 					n->name = $1;
// C: 					n->args = $3;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::vset_value(&mut yyframe, 1, 3);
}
			| var_name '=' var_list
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_SET_VALUE;
// C: 					n->name = $1;
// C: 					n->args = $3;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::vset_value(&mut yyframe, 1, 3);
}
			| var_name TO DEFAULT
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_SET_DEFAULT;
// C: 					n->name = $1;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::vset_default(&mut yyframe, 1);
}
			| var_name '=' DEFAULT
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_SET_DEFAULT;
// C: 					n->name = $1;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::vset_default(&mut yyframe, 1);
}
		;

set_rest_more:	/* Generic SET syntaxes: */
			generic_set							{
// C: $$ = $1;
$$ = $1;
}
			| var_name FROM CURRENT_P
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_SET_CURRENT;
// C: 					n->name = $1;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::vset_current(&mut yyframe, 1);
}
			/* Special syntaxes mandated by SQL standard: */
			| TIME ZONE zone_value
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_SET_VALUE;
// C: 					n->name = "timezone";
// C: 					if ($3 != NULL)
// C: 						n->args = list_make1($3);
// C: 					else
// C: 						n->kind = VAR_SET_DEFAULT;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::vset_timezone(&mut yyframe, 3);
}
			| CATALOG_P Sconst
				{

// C: 					ereport(ERROR,
// C: 							(errcode(ERRCODE_FEATURE_NOT_SUPPORTED),
// C: 							 errmsg("current database cannot be changed"),
// C: 							 parser_errposition(@2)));
// C: 					$$ = NULL; /*not reached*/

yyerror(&yyflocs[(2) - 1], "current database cannot be changed");
YYERROR();
$$ = ast::Node::Empty;
}
			| SCHEMA Sconst
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_SET_VALUE;
// C: 					n->name = "search_path";
// C: 					n->args = list_make1(makeStringConst($2, @2));
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::vset_named_value(&mut yyframe, "search_path", 2, @2.first as i32);
}
			| NAMES opt_encoding
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_SET_VALUE;
// C: 					n->name = "client_encoding";
// C: 					if ($2 != NULL)
// C: 						n->args = list_make1(makeStringConst($2, @2));
// C: 					else
// C: 						n->kind = VAR_SET_DEFAULT;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::vset_named(&mut yyframe, "client_encoding", 2, @2.first as i32);
}
			| ROLE NonReservedWord_or_Sconst
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_SET_VALUE;
// C: 					n->name = "role";
// C: 					n->args = list_make1(makeStringConst($2, @2));
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::vset_named_value(&mut yyframe, "role", 2, @2.first as i32);
}
			| SESSION AUTHORIZATION NonReservedWord_or_Sconst
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_SET_VALUE;
// C: 					n->name = "session_authorization";
// C: 					n->args = list_make1(makeStringConst($3, @3));
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::vset_named_value(&mut yyframe, "session_authorization", 3, @3.first as i32);
}
			| SESSION AUTHORIZATION DEFAULT
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_SET_DEFAULT;
// C: 					n->name = "session_authorization";
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::vset_session_auth_default();
}
			| XML_P OPTION document_or_content
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_SET_VALUE;
// C: 					n->name = "xmloption";
// C: 					n->args = list_make1(makeStringConst($3 == XMLOPTION_DOCUMENT ? "DOCUMENT" : "CONTENT", @3));
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::vset_xmloption(&mut yyframe, 3, @3.first as i32);
}
			/* Special syntaxes invented by PostgreSQL: */
			| TRANSACTION SNAPSHOT Sconst
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_SET_MULTI;
// C: 					n->name = "TRANSACTION SNAPSHOT";
// C: 					n->args = list_make1(makeStringConst($3, @3));
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::vset_multi_snapshot(&mut yyframe, 3, @3.first as i32);
}
		;

var_name:	ColId								{
// C:  $$ = $1;
$$ = $1;
}
			| var_name '.' ColId
				{
// C:  $$ = psprintf("%s.%s", $1, $3);
$$ = crate::dialect::pg::actions::dotted_name(&mut yyframe, 1, 3);
}
		;

var_list:	var_value								{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| var_list ',' var_value				{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

var_value:	opt_boolean_or_string
				{
// C:  $$ = makeStringConst($1, @1);
$$ = crate::dialect::pg::actions::string_const(&mut yyframe, 1, @1.first as i32);
}
			| NumericOnly
				{
// C:  $$ = makeAConst($1, @1);
$$ = $1;
}
		;

iso_level:	READ UNCOMMITTED						{
// C:  $$ = "read uncommitted";
$$ = "read uncommitted".to_string();
}
			| READ COMMITTED						{
// C:  $$ = "read committed";
$$ = "read committed".to_string();
}
			| REPEATABLE READ						{
// C:  $$ = "repeatable read";
$$ = "repeatable read".to_string();
}
			| SERIALIZABLE							{
// C:  $$ = "serializable";
$$ = "serializable".to_string();
}
		;

opt_boolean_or_string:
			TRUE_P									{
// C:  $$ = "true";
$$ = "true".to_string();
}
			| FALSE_P								{
// C:  $$ = "false";
$$ = "false".to_string();
}
			| ON									{
// C:  $$ = "on";
$$ = "on".to_string();
}
			/*
			 * OFF is also accepted as a boolean value, but is handled by
			 * the NonReservedWord rule.  The action for booleans and strings
			 * is the same, so we don't need to distinguish them here.
			 */
			| NonReservedWord_or_Sconst				{
// C:  $$ = $1;
$$ = $1;
}
		;

/* Timezone values can be:
 * - a string such as 'pst8pdt'
 * - an identifier such as "pst8pdt"
 * - an integer or floating point number
 * - a time interval per SQL99
 * ColId gives reduce/reduce errors against ConstInterval and LOCAL,
 * so use IDENT (meaning we reject anything that is a key word).
 */
zone_value:
			Sconst
				{

// C: 					$$ = makeStringConst($1, @1);

$$ = crate::dialect::pg::actions::string_const(&mut yyframe, 1, @1.first as i32);
}
			| IDENT
				{

// C: 					$$ = makeStringConst($1, @1);

$$ = crate::dialect::pg::actions::string_const(&mut yyframe, 1, @1.first as i32);
}
			| ConstInterval Sconst opt_interval
				{

// C: 					TypeName   *t = $1;

// C: 					if ($3 != NIL)
// C: 					{
// C: 						A_Const	   *n = (A_Const *) linitial($3);

// C: 						if ((n->val.ival.ival & ~(INTERVAL_MASK(HOUR) | INTERVAL_MASK(MINUTE))) != 0)
// C: 							ereport(ERROR,
// C: 									(errcode(ERRCODE_SYNTAX_ERROR),
// C: 									 errmsg("time zone interval must be HOUR or HOUR TO MINUTE"),
// C: 									 parser_errposition(@3)));
// C: 					}
// C: 					t->typmods = $3;
// C: 					$$ = makeStringConstCast($2, @2, t);

$$ = crate::dialect::pg::actions::interval_string_const(&mut yyframe, 1, 2, 3, @2.first as i32);
}
			| ConstInterval '(' Iconst ')' Sconst
				{

// C: 					TypeName   *t = $1;

// C: 					t->typmods = list_make2(makeIntConst(INTERVAL_FULL_RANGE, -1),
// C: 											makeIntConst($3, @3));
// C: 					$$ = makeStringConstCast($5, @5, t);

yyerror(&yyflocs[(1) - 1], "SET TIME ZONE INTERVAL form is not supported");
YYERROR();
$$ = ast::Node::Empty;
}
			| NumericOnly							{
// C:  $$ = makeAConst($1, @1);
$$ = $1;
}
			| DEFAULT								{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
			| LOCAL									{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

opt_encoding:
			Sconst									{
// C:  $$ = $1;
$$ = $1;
}
			| DEFAULT								{
// C:  $$ = NULL;
$$ = String::new();
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = String::new();
}
		;

NonReservedWord_or_Sconst:
			NonReservedWord							{
// C:  $$ = $1;
$$ = $1;
}
			| Sconst								{
// C:  $$ = $1;
$$ = $1;
}
		;

VariableResetStmt:
			RESET reset_rest						{
// C:  $$ = (Node *) $2;
$$ = $2;
}
		;

reset_rest:
			generic_reset							{
// C:  $$ = $1;
$$ = $1;
}
			| TIME ZONE
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_RESET;
// C: 					n->name = "timezone";
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::reset_named("timezone");
}
			| TRANSACTION ISOLATION LEVEL
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_RESET;
// C: 					n->name = "transaction_isolation";
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::reset_named("transaction_isolation");
}
			| SESSION AUTHORIZATION
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_RESET;
// C: 					n->name = "session_authorization";
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::reset_named("session_authorization");
}
		;

generic_reset:
			var_name
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_RESET;
// C: 					n->name = $1;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::reset_var(&mut yyframe, 1);
}
			| ALL
				{

// C: 					VariableSetStmt *n = makeNode(VariableSetStmt);

// C: 					n->kind = VAR_RESET_ALL;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::reset_all();
}
		;

/* SetResetClause allows SET or RESET without LOCAL */
SetResetClause:
			SET set_rest					{
$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 2);
}
			| VariableResetStmt				{
$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 1);
}
		;

/* SetResetClause allows SET or RESET without LOCAL */
FunctionSetResetClause:
			SET set_rest_more				{
// C:  $$ = $2;
$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 2);
}
			| VariableResetStmt				{
// C:  $$ = (VariableSetStmt *) $1;
$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 1);
}
		;


VariableShowStmt:
			SHOW var_name
				{

// C: 					VariableShowStmt *n = makeNode(VariableShowStmt);

// C: 					n->name = $2;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::show_name(&mut yyframe, 2);
}
			| SHOW TIME ZONE
				{

// C: 					VariableShowStmt *n = makeNode(VariableShowStmt);

// C: 					n->name = "timezone";
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::show("timezone");
}
			| SHOW TRANSACTION ISOLATION LEVEL
				{

// C: 					VariableShowStmt *n = makeNode(VariableShowStmt);

// C: 					n->name = "transaction_isolation";
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::show("transaction_isolation");
}
			| SHOW SESSION AUTHORIZATION
				{

// C: 					VariableShowStmt *n = makeNode(VariableShowStmt);

// C: 					n->name = "session_authorization";
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::show("session_authorization");
}
			| SHOW ALL
				{

// C: 					VariableShowStmt *n = makeNode(VariableShowStmt);

// C: 					n->name = "all";
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::show("all");
}
		;


ConstraintsSetStmt:
			SET CONSTRAINTS constraints_set_list constraints_set_mode
				{

// C: 					ConstraintsSetStmt *n = makeNode(ConstraintsSetStmt);

// C: 					n->constraints = $3;
// C: 					n->deferred = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::constraints_set(&mut yyframe, 3, 4);
}
		;

constraints_set_list:
			ALL											{
// C:  $$ = NIL;
$$ = Vec::new();
}
			| qualified_name_list					{
// C:  $$ = $1;
$$ = $1;
}
		;

constraints_set_mode:
			DEFERRED								{
// C:  $$ = true;
$$ = true;
}
			| IMMEDIATE								{
// C:  $$ = false;
$$ = false;
}
		;



/*
 * Checkpoint statement
 */
CheckPointStmt:
			CHECKPOINT
				{

// C: 					CheckPointStmt *n = makeNode(CheckPointStmt);

// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::check_point();
}
		;


/*****************************************************************************
 *
 * DISCARD { ALL | TEMP | PLANS | SEQUENCES }
 *
 *****************************************************************************/

DiscardStmt:
			DISCARD ALL
				{

// C: 					DiscardStmt *n = makeNode(DiscardStmt);

// C: 					n->target = DISCARD_ALL;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::discard(ast::DiscardMode::All);
}
			| DISCARD TEMP
				{

// C: 					DiscardStmt *n = makeNode(DiscardStmt);

// C: 					n->target = DISCARD_TEMP;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::discard(ast::DiscardMode::Temp);
}
			| DISCARD TEMPORARY
				{

// C: 					DiscardStmt *n = makeNode(DiscardStmt);

// C: 					n->target = DISCARD_TEMP;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::discard(ast::DiscardMode::Temp);
}
			| DISCARD PLANS
				{

// C: 					DiscardStmt *n = makeNode(DiscardStmt);

// C: 					n->target = DISCARD_PLANS;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::discard(ast::DiscardMode::Plans);
}
			| DISCARD SEQUENCES
				{

// C: 					DiscardStmt *n = makeNode(DiscardStmt);

// C: 					n->target = DISCARD_SEQUENCES;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::discard(ast::DiscardMode::Sequences);
}

		;


/*****************************************************************************
 *
 *	ALTER [ TABLE | INDEX | SEQUENCE | VIEW | MATERIALIZED VIEW | FOREIGN TABLE ] variations
 *
 * Note: we accept all subcommands for each of the variants, and sort
 * out what's really legal at execution time.
 *****************************************************************************/

AlterTableStmt:
			ALTER TABLE relation_expr alter_table_cmds
				{

// C: 					AlterTableStmt *n = makeNode(AlterTableStmt);

// C: 					n->relation = $3;
// C: 					n->cmds = $4;
// C: 					n->objtype = OBJECT_TABLE;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableStmt::default();
n.relation = *$3;
n.cmds = $4;
n.objtype = ast::ObjectType::Table;
n.missing_ok = false;
$$ = ast::Node::AlterTableStmt(Box::new(n));
}
		|	ALTER TABLE IF_P EXISTS relation_expr alter_table_cmds
				{

// C: 					AlterTableStmt *n = makeNode(AlterTableStmt);

// C: 					n->relation = $5;
// C: 					n->cmds = $6;
// C: 					n->objtype = OBJECT_TABLE;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableStmt::default();
n.relation = *$5;
n.cmds = $6;
n.objtype = ast::ObjectType::Table;
n.missing_ok = true;
$$ = ast::Node::AlterTableStmt(Box::new(n));
}
		|	ALTER TABLE relation_expr partition_cmd
				{

// C: 					AlterTableStmt *n = makeNode(AlterTableStmt);

// C: 					n->relation = $3;
// C: 					n->cmds = list_make1($4);
// C: 					n->objtype = OBJECT_TABLE;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;
$$ = crate::dialect::pg::actions::alter_table_partition(&mut yyframe, 3, 4, ast::ObjectType::Table, false);
}
		|	ALTER TABLE IF_P EXISTS relation_expr partition_cmd
				{

// C: 					AlterTableStmt *n = makeNode(AlterTableStmt);

// C: 					n->relation = $5;
// C: 					n->cmds = list_make1($6);
// C: 					n->objtype = OBJECT_TABLE;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;
$$ = crate::dialect::pg::actions::alter_table_partition(&mut yyframe, 5, 6, ast::ObjectType::Table, true);
}
		|	ALTER TABLE ALL IN_P TABLESPACE name SET TABLESPACE name opt_nowait
				{

// C: 					AlterTableMoveAllStmt *n =
// C: 						makeNode(AlterTableMoveAllStmt);

// C: 					n->orig_tablespacename = $6;
// C: 					n->objtype = OBJECT_TABLE;
// C: 					n->roles = NIL;
// C: 					n->new_tablespacename = $9;
// C: 					n->nowait = $10;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_move_all(&mut yyframe, ast::ObjectType::Table, 6, None, 9, 10);
}
		|	ALTER TABLE ALL IN_P TABLESPACE name OWNED BY role_list SET TABLESPACE name opt_nowait
				{

// C: 					AlterTableMoveAllStmt *n =
// C: 						makeNode(AlterTableMoveAllStmt);

// C: 					n->orig_tablespacename = $6;
// C: 					n->objtype = OBJECT_TABLE;
// C: 					n->roles = $9;
// C: 					n->new_tablespacename = $12;
// C: 					n->nowait = $13;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_move_all(&mut yyframe, ast::ObjectType::Table, 6, Some(9), 12, 13);
}
		|	ALTER INDEX qualified_name alter_table_cmds
				{

// C: 					AlterTableStmt *n = makeNode(AlterTableStmt);

// C: 					n->relation = $3;
// C: 					n->cmds = $4;
// C: 					n->objtype = OBJECT_INDEX;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;
$$ = crate::dialect::pg::actions::alter_table(&mut yyframe, 3, 4, ast::ObjectType::Index, false);
}
		|	ALTER INDEX IF_P EXISTS qualified_name alter_table_cmds
				{

// C: 					AlterTableStmt *n = makeNode(AlterTableStmt);

// C: 					n->relation = $5;
// C: 					n->cmds = $6;
// C: 					n->objtype = OBJECT_INDEX;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;
$$ = crate::dialect::pg::actions::alter_table(&mut yyframe, 5, 6, ast::ObjectType::Index, true);
}
		|	ALTER INDEX qualified_name index_partition_cmd
				{

// C: 					AlterTableStmt *n = makeNode(AlterTableStmt);

// C: 					n->relation = $3;
// C: 					n->cmds = list_make1($4);
// C: 					n->objtype = OBJECT_INDEX;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;
let cmd: ast::Node = $4;
let mut n = ast::AlterTableStmt::default();
n.relation = *$3;
n.cmds = vec![cmd];
n.objtype = ast::ObjectType::Index;
n.missing_ok = false;
$$ = ast::Node::AlterTableStmt(Box::new(n));
}
		|	ALTER INDEX ALL IN_P TABLESPACE name SET TABLESPACE name opt_nowait
				{

// C: 					AlterTableMoveAllStmt *n =
// C: 						makeNode(AlterTableMoveAllStmt);

// C: 					n->orig_tablespacename = $6;
// C: 					n->objtype = OBJECT_INDEX;
// C: 					n->roles = NIL;
// C: 					n->new_tablespacename = $9;
// C: 					n->nowait = $10;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_move_all(&mut yyframe, ast::ObjectType::Index, 6, None, 9, 10);
}
		|	ALTER INDEX ALL IN_P TABLESPACE name OWNED BY role_list SET TABLESPACE name opt_nowait
				{

// C: 					AlterTableMoveAllStmt *n =
// C: 						makeNode(AlterTableMoveAllStmt);

// C: 					n->orig_tablespacename = $6;
// C: 					n->objtype = OBJECT_INDEX;
// C: 					n->roles = $9;
// C: 					n->new_tablespacename = $12;
// C: 					n->nowait = $13;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_move_all(&mut yyframe, ast::ObjectType::Index, 6, Some(9), 12, 13);
}
		|	ALTER SEQUENCE qualified_name alter_table_cmds
				{

// C: 					AlterTableStmt *n = makeNode(AlterTableStmt);

// C: 					n->relation = $3;
// C: 					n->cmds = $4;
// C: 					n->objtype = OBJECT_SEQUENCE;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table(&mut yyframe, 3, 4, ast::ObjectType::Sequence, false);
}
		|	ALTER SEQUENCE IF_P EXISTS qualified_name alter_table_cmds
				{

// C: 					AlterTableStmt *n = makeNode(AlterTableStmt);

// C: 					n->relation = $5;
// C: 					n->cmds = $6;
// C: 					n->objtype = OBJECT_SEQUENCE;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table(&mut yyframe, 5, 6, ast::ObjectType::Sequence, true);
}
		|	ALTER VIEW qualified_name alter_table_cmds
				{

// C: 					AlterTableStmt *n = makeNode(AlterTableStmt);

// C: 					n->relation = $3;
// C: 					n->cmds = $4;
// C: 					n->objtype = OBJECT_VIEW;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table(&mut yyframe, 3, 4, ast::ObjectType::View, false);
}
		|	ALTER VIEW IF_P EXISTS qualified_name alter_table_cmds
				{

// C: 					AlterTableStmt *n = makeNode(AlterTableStmt);

// C: 					n->relation = $5;
// C: 					n->cmds = $6;
// C: 					n->objtype = OBJECT_VIEW;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table(&mut yyframe, 5, 6, ast::ObjectType::View, true);
}
		|	ALTER MATERIALIZED VIEW qualified_name alter_table_cmds
				{

// C: 					AlterTableStmt *n = makeNode(AlterTableStmt);

// C: 					n->relation = $4;
// C: 					n->cmds = $5;
// C: 					n->objtype = OBJECT_MATVIEW;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table(&mut yyframe, 4, 5, ast::ObjectType::MatView, false);
}
		|	ALTER MATERIALIZED VIEW IF_P EXISTS qualified_name alter_table_cmds
				{

// C: 					AlterTableStmt *n = makeNode(AlterTableStmt);

// C: 					n->relation = $6;
// C: 					n->cmds = $7;
// C: 					n->objtype = OBJECT_MATVIEW;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table(&mut yyframe, 6, 7, ast::ObjectType::MatView, true);
}
		|	ALTER MATERIALIZED VIEW ALL IN_P TABLESPACE name SET TABLESPACE name opt_nowait
				{

// C: 					AlterTableMoveAllStmt *n =
// C: 						makeNode(AlterTableMoveAllStmt);

// C: 					n->orig_tablespacename = $7;
// C: 					n->objtype = OBJECT_MATVIEW;
// C: 					n->roles = NIL;
// C: 					n->new_tablespacename = $10;
// C: 					n->nowait = $11;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_move_all(&mut yyframe, ast::ObjectType::MatView, 7, None, 10, 11);
}
		|	ALTER MATERIALIZED VIEW ALL IN_P TABLESPACE name OWNED BY role_list SET TABLESPACE name opt_nowait
				{

// C: 					AlterTableMoveAllStmt *n =
// C: 						makeNode(AlterTableMoveAllStmt);

// C: 					n->orig_tablespacename = $7;
// C: 					n->objtype = OBJECT_MATVIEW;
// C: 					n->roles = $10;
// C: 					n->new_tablespacename = $13;
// C: 					n->nowait = $14;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_move_all(&mut yyframe, ast::ObjectType::MatView, 7, Some(10), 13, 14);
}
		|	ALTER FOREIGN TABLE relation_expr alter_table_cmds
				{

// C: 					AlterTableStmt *n = makeNode(AlterTableStmt);

// C: 					n->relation = $4;
// C: 					n->cmds = $5;
// C: 					n->objtype = OBJECT_FOREIGN_TABLE;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table(&mut yyframe, 4, 5, ast::ObjectType::ForeignTable, false);
}
		|	ALTER FOREIGN TABLE IF_P EXISTS relation_expr alter_table_cmds
				{

// C: 					AlterTableStmt *n = makeNode(AlterTableStmt);

// C: 					n->relation = $6;
// C: 					n->cmds = $7;
// C: 					n->objtype = OBJECT_FOREIGN_TABLE;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table(&mut yyframe, 6, 7, ast::ObjectType::ForeignTable, true);
}
		;

alter_table_cmds:
			alter_table_cmd							{
// C:  $$ = list_make1($1);
// 未翻译的 ALTER TABLE 子命令桩返回 Node::Empty；在此显式拒绝，绝不静默。
let cmd: ast::Node = $1;
if !matches!(cmd, ast::Node::AlterTableCmd(_)) {
    yyerror(&yyflocs[(1) - 1], "ALTER TABLE subcommand is not supported");
    YYERROR();
}
$$ = vec![cmd];
}
			| alter_table_cmds ',' alter_table_cmd	{
// C:  $$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
let cmd: ast::Node = $3;
if !matches!(cmd, ast::Node::AlterTableCmd(_)) {
    yyerror(&yyflocs[(3) - 1], "ALTER TABLE subcommand is not supported");
    YYERROR();
}
list.push(cmd);
$$ = list;
}
		;

partition_cmd:
			/* ALTER TABLE <name> ATTACH PARTITION <table_name> FOR VALUES */
			ATTACH PARTITION qualified_name PartitionBoundSpec
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);
// C: 					PartitionCmd *cmd = makeNode(PartitionCmd);

// C: 					n->subtype = AT_AttachPartition;
// C: 					cmd->name = $3;
// C: 					cmd->bound = $4;
// C: 					cmd->concurrent = false;
// C: 					n->def = (Node *) cmd;

// C: 					$$ = (Node *) n;
$$ = crate::dialect::pg::actions::partition_cmd(&mut yyframe, ast::AlterTableType::AttachPartition, 3, Some(4), false);
}
			/* ALTER TABLE <name> DETACH PARTITION <partition_name> [CONCURRENTLY] */
			| DETACH PARTITION qualified_name opt_concurrently
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);
// C: 					PartitionCmd *cmd = makeNode(PartitionCmd);

// C: 					n->subtype = AT_DetachPartition;
// C: 					cmd->name = $3;
// C: 					cmd->bound = NULL;
// C: 					cmd->concurrent = $4;
// C: 					n->def = (Node *) cmd;

// C: 					$$ = (Node *) n;
let concurrent: bool = $4;
$$ = crate::dialect::pg::actions::partition_cmd(&mut yyframe, ast::AlterTableType::DetachPartition, 3, None, concurrent);
}
			| DETACH PARTITION qualified_name FINALIZE
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);
// C: 					PartitionCmd *cmd = makeNode(PartitionCmd);

// C: 					n->subtype = AT_DetachPartitionFinalize;
// C: 					cmd->name = $3;
// C: 					cmd->bound = NULL;
// C: 					cmd->concurrent = false;
// C: 					n->def = (Node *) cmd;
// C: 					$$ = (Node *) n;
$$ = crate::dialect::pg::actions::partition_cmd(&mut yyframe, ast::AlterTableType::DetachPartitionFinalize, 3, None, false);
}
		;

index_partition_cmd:
			/* ALTER INDEX <name> ATTACH PARTITION <index_name> */
			ATTACH PARTITION qualified_name
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);
// C: 					PartitionCmd *cmd = makeNode(PartitionCmd);

// C: 					n->subtype = AT_AttachPartition;
// C: 					cmd->name = $3;
// C: 					cmd->bound = NULL;
// C: 					cmd->concurrent = false;
// C: 					n->def = (Node *) cmd;

// C: 					$$ = (Node *) n;
$$ = crate::dialect::pg::actions::partition_cmd(&mut yyframe, ast::AlterTableType::AttachPartition, 3, None, false);
}
		;

alter_table_cmd:
			/* ALTER TABLE <name> ADD <coldef> */
			ADD_P columnDef
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_AddColumn;
// C: 					n->def = $2;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::AddColumn;
n.def = Box::new($2);
n.missing_ok = false;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ADD IF NOT EXISTS <coldef> */
			| ADD_P IF_P NOT EXISTS columnDef
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_AddColumn;
// C: 					n->def = $5;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::AddColumn;
n.def = Box::new($5);
n.missing_ok = true;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ADD COLUMN <coldef> */
			| ADD_P COLUMN columnDef
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_AddColumn;
// C: 					n->def = $3;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::AddColumn;
n.def = Box::new($3);
n.missing_ok = false;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ADD COLUMN IF NOT EXISTS <coldef> */
			| ADD_P COLUMN IF_P NOT EXISTS columnDef
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_AddColumn;
// C: 					n->def = $6;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::AddColumn;
n.def = Box::new($6);
n.missing_ok = true;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ALTER [COLUMN] <colname> {SET DEFAULT <expr>|DROP DEFAULT} */
			| ALTER opt_column ColId alter_column_default
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_ColumnDefault;
// C: 					n->name = $3;
// C: 					n->def = $4;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::ColumnDefault;
n.name = Some($3);
n.def = Box::new($4);
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ALTER [COLUMN] <colname> DROP NOT NULL */
			| ALTER opt_column ColId DROP NOT NULL_P
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DropNotNull;
// C: 					n->name = $3;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::DropNotNull;
n.name = Some($3);
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ALTER [COLUMN] <colname> SET NOT NULL */
			| ALTER opt_column ColId SET NOT NULL_P
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_SetNotNull;
// C: 					n->name = $3;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::SetNotNull;
n.name = Some($3);
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ALTER [COLUMN] <colname> DROP EXPRESSION */
			| ALTER opt_column ColId DROP EXPRESSION
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DropExpression;
// C: 					n->name = $3;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::DropExpression;
n.name = Some($3);
n.missing_ok = false;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ALTER [COLUMN] <colname> DROP EXPRESSION IF EXISTS */
			| ALTER opt_column ColId DROP EXPRESSION IF_P EXISTS
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DropExpression;
// C: 					n->name = $3;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::DropExpression;
n.name = Some($3);
n.missing_ok = true;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ALTER [COLUMN] <colname> SET STATISTICS <SignedIconst> */
			| ALTER opt_column ColId SET STATISTICS SignedIconst
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_SetStatistics;
// C: 					n->name = $3;
// C: 					n->def = (Node *) makeInteger($6);
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_set_statistics(&mut yyframe, 3, 6);
}
			/* ALTER TABLE <name> ALTER [COLUMN] <colnum> SET STATISTICS <SignedIconst> */
			| ALTER opt_column Iconst SET STATISTICS SignedIconst
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					if ($3 <= 0 || $3 > PG_INT16_MAX)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_INVALID_PARAMETER_VALUE),
// C: 								 errmsg("column number must be in range from 1 to %d", PG_INT16_MAX),
// C: 								 parser_errposition(@3)));

// C: 					n->subtype = AT_SetStatistics;
// C: 					n->num = (int16) $3;
// C: 					n->def = (Node *) makeInteger($6);
// C: 					$$ = (Node *) n;


$$ = match crate::dialect::pg::actions::alter_table_cmd_set_statistics_num(&mut yyframe, 3, 6) {
    Ok(node) => node,
    Err(msg) => {
        yyerror(&yyflocs[(3) - 1], &msg);
        YYERROR();
        ast::Node::Empty
    }
};
}
			/* ALTER TABLE <name> ALTER [COLUMN] <colname> SET ( column_parameter = value [, ... ] ) */
			| ALTER opt_column ColId SET reloptions
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_SetOptions;
// C: 					n->name = $3;
// C: 					n->def = (Node *) $5;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_list(&mut yyframe, ast::AlterTableType::SetOptions, Some(3), 5);
}
			/* ALTER TABLE <name> ALTER [COLUMN] <colname> RESET ( column_parameter [, ... ] ) */
			| ALTER opt_column ColId RESET reloptions
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_ResetOptions;
// C: 					n->name = $3;
// C: 					n->def = (Node *) $5;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_list(&mut yyframe, ast::AlterTableType::ResetOptions, Some(3), 5);
}
			/* ALTER TABLE <name> ALTER [COLUMN] <colname> SET STORAGE <storagemode> */
			| ALTER opt_column ColId SET column_storage
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_SetStorage;
// C: 					n->name = $3;
// C: 					n->def = (Node *) makeString($5);
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::SetStorage;
n.name = Some($3);
n.def = Box::new(ast::Node::String($5));
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ALTER [COLUMN] <colname> SET COMPRESSION <cm> */
			| ALTER opt_column ColId SET column_compression
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_SetCompression;
// C: 					n->name = $3;
// C: 					n->def = (Node *) makeString($5);
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_string(&mut yyframe, ast::AlterTableType::SetCompression, 3, 5);
}
			/* ALTER TABLE <name> ALTER [COLUMN] <colname> ADD GENERATED ... AS IDENTITY ... */
			| ALTER opt_column ColId ADD_P GENERATED generated_when AS IDENTITY_P OptParenthesizedSeqOptList
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);
// C: 					Constraint *c = makeNode(Constraint);

// C: 					c->contype = CONSTR_IDENTITY;
// C: 					c->generated_when = $6;
// C: 					c->options = $9;
// C: 					c->location = @5;

// C: 					n->subtype = AT_AddIdentity;
// C: 					n->name = $3;
// C: 					n->def = (Node *) c;

// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_add_identity(&mut yyframe, 3, 6, 9, @5.first as i32);
}
			/* ALTER TABLE <name> ALTER [COLUMN] <colname> SET <sequence options>/RESET */
			| ALTER opt_column ColId alter_identity_column_option_list
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_SetIdentity;
// C: 					n->name = $3;
// C: 					n->def = (Node *) $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::set_identity(&mut yyframe, 3, 4);
}
			/* ALTER TABLE <name> ALTER [COLUMN] <colname> DROP IDENTITY */
			| ALTER opt_column ColId DROP IDENTITY_P
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DropIdentity;
// C: 					n->name = $3;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_drop_identity(&mut yyframe, 3, false);
}
			/* ALTER TABLE <name> ALTER [COLUMN] <colname> DROP IDENTITY IF EXISTS */
			| ALTER opt_column ColId DROP IDENTITY_P IF_P EXISTS
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DropIdentity;
// C: 					n->name = $3;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_drop_identity(&mut yyframe, 3, true);
}
			/* ALTER TABLE <name> DROP [COLUMN] IF EXISTS <colname> [RESTRICT|CASCADE] */
			| DROP opt_column IF_P EXISTS ColId opt_drop_behavior
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DropColumn;
// C: 					n->name = $5;
// C: 					n->behavior = $6;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::DropColumn;
n.name = Some($5);
n.behavior = $6;
n.missing_ok = true;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> DROP [COLUMN] <colname> [RESTRICT|CASCADE] */
			| DROP opt_column ColId opt_drop_behavior
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DropColumn;
// C: 					n->name = $3;
// C: 					n->behavior = $4;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::DropColumn;
n.name = Some($3);
n.behavior = $4;
n.missing_ok = false;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/*
			 * ALTER TABLE <name> ALTER [COLUMN] <colname> [SET DATA] TYPE <typename>
			 *		[ USING <expression> ]
			 */
			| ALTER opt_column ColId opt_set_data TYPE_P Typename opt_collate_clause alter_using
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);
// C: 					ColumnDef *def = makeNode(ColumnDef);

// C: 					n->subtype = AT_AlterColumnType;
// C: 					n->name = $3;
// C: 					n->def = (Node *) def;
// C: 					/* We only use these fields of the ColumnDef node */
// C: 					def->typeName = $6;
// C: 					def->collClause = (CollateClause *) $7;
// C: 					def->raw_default = $8;
// C: 					def->location = @3;
// C: 					$$ = (Node *) n;
let coll_clause: ast::Node = $7;
if !coll_clause.is_empty() {
    yyerror(&yyflocs[(7) - 1], "ALTER COLUMN TYPE COLLATE is not supported");
    YYERROR();
}
let using_expr: ast::Node = $8;
// $3 只可消费一次：先绑定（fork skeleton 的取值语义）。
let colname: String = $3;
let mut def = ast::ColumnDef::default();
def.colname = colname.clone();
def.type_name = Some(*$6);
def.coll_clause = Box::new(ast::Node::Empty);
def.raw_default = Box::new(using_expr);
def.location = @3.first as i32;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::AlterColumnType;
n.name = Some(colname);
n.def = Box::new(ast::Node::ColumnDef(Box::new(def)));
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER FOREIGN TABLE <name> ALTER [COLUMN] <colname> OPTIONS */
			| ALTER opt_column ColId alter_generic_options
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_AlterColumnGenericOptions;
// C: 					n->name = $3;
// C: 					n->def = (Node *) $4;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_list(&mut yyframe, ast::AlterTableType::AlterColumnGenericOptions, Some(3), 4);
}
			/* ALTER TABLE <name> ADD CONSTRAINT ... */
			| ADD_P TableConstraint
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_AddConstraint;
// C: 					n->def = $2;
// C: 					$$ = (Node *) n;
let constraint: ast::Node = $2;
if !matches!(constraint, ast::Node::Constraint(_)) {
    yyerror(&yyflocs[(2) - 1], "ALTER TABLE ADD CONSTRAINT form is not supported");
    YYERROR();
}
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::AddConstraint;
n.def = Box::new(constraint);
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ALTER CONSTRAINT ... */
			| ALTER CONSTRAINT name ConstraintAttributeSpec
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);
// C: 					Constraint *c = makeNode(Constraint);

// C: 					n->subtype = AT_AlterConstraint;
// C: 					n->def = (Node *) c;
// C: 					c->contype = CONSTR_FOREIGN; /* others not supported, yet */
// C: 					c->conname = $3;
// C: 					processCASbits($4, @4, "FOREIGN KEY",
// C: 									&c->deferrable,
// C: 									&c->initdeferred,
// C: 									NULL, NULL, yyscanner);
// C: 					$$ = (Node *) n;


$$ = match crate::dialect::pg::actions::alter_table_cmd_alter_constraint(&mut yyframe, 3, 4) {
    Ok(node) => node,
    Err(msg) => {
        yyerror(&yyflocs[(4) - 1], &msg);
        YYERROR();
        ast::Node::Empty
    }
};
}
			/* ALTER TABLE <name> VALIDATE CONSTRAINT ... */
			| VALIDATE CONSTRAINT name
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_ValidateConstraint;
// C: 					n->name = $3;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::ValidateConstraint;
n.name = Some($3);
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> DROP CONSTRAINT IF EXISTS <name> [RESTRICT|CASCADE] */
			| DROP CONSTRAINT IF_P EXISTS name opt_drop_behavior
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DropConstraint;
// C: 					n->name = $5;
// C: 					n->behavior = $6;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::DropConstraint;
n.name = Some($5);
n.behavior = $6;
n.missing_ok = true;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> DROP CONSTRAINT <name> [RESTRICT|CASCADE] */
			| DROP CONSTRAINT name opt_drop_behavior
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DropConstraint;
// C: 					n->name = $3;
// C: 					n->behavior = $4;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::DropConstraint;
n.name = Some($3);
n.behavior = $4;
n.missing_ok = false;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> SET WITHOUT OIDS, for backward compat */
			| SET WITHOUT OIDS
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DropOids;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_plain(ast::AlterTableType::DropOids);
}
			/* ALTER TABLE <name> CLUSTER ON <indexname> */
			| CLUSTER ON name
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_ClusterOn;
// C: 					n->name = $3;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_name(&mut yyframe, ast::AlterTableType::ClusterOn, 3, false);
}
			/* ALTER TABLE <name> SET WITHOUT CLUSTER */
			| SET WITHOUT CLUSTER
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DropCluster;
// C: 					n->name = NULL;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_plain(ast::AlterTableType::DropCluster);
}
			/* ALTER TABLE <name> SET LOGGED */
			| SET LOGGED
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_SetLogged;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_plain(ast::AlterTableType::SetLogged);
}
			/* ALTER TABLE <name> SET UNLOGGED */
			| SET UNLOGGED
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_SetUnLogged;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_plain(ast::AlterTableType::SetUnLogged);
}
			/* ALTER TABLE <name> ENABLE TRIGGER <trig> */
			| ENABLE_P TRIGGER name
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_EnableTrig;
// C: 					n->name = $3;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::EnableTrig;
n.name = Some($3);
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ENABLE ALWAYS TRIGGER <trig> */
			| ENABLE_P ALWAYS TRIGGER name
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_EnableAlwaysTrig;
// C: 					n->name = $4;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::EnableAlwaysTrig;
n.name = Some($4);
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ENABLE REPLICA TRIGGER <trig> */
			| ENABLE_P REPLICA TRIGGER name
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_EnableReplicaTrig;
// C: 					n->name = $4;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::EnableReplicaTrig;
n.name = Some($4);
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ENABLE TRIGGER ALL */
			| ENABLE_P TRIGGER ALL
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_EnableTrigAll;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::EnableTrigAll;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ENABLE TRIGGER USER */
			| ENABLE_P TRIGGER USER
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_EnableTrigUser;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::EnableTrigUser;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> DISABLE TRIGGER <trig> */
			| DISABLE_P TRIGGER name
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DisableTrig;
// C: 					n->name = $3;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::DisableTrig;
n.name = Some($3);
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> DISABLE TRIGGER ALL */
			| DISABLE_P TRIGGER ALL
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DisableTrigAll;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::DisableTrigAll;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> DISABLE TRIGGER USER */
			| DISABLE_P TRIGGER USER
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DisableTrigUser;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::DisableTrigUser;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ENABLE RULE <rule> */
			| ENABLE_P RULE name
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_EnableRule;
// C: 					n->name = $3;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::EnableRule;
n.name = Some($3);
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ENABLE ALWAYS RULE <rule> */
			| ENABLE_P ALWAYS RULE name
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_EnableAlwaysRule;
// C: 					n->name = $4;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::EnableAlwaysRule;
n.name = Some($4);
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ENABLE REPLICA RULE <rule> */
			| ENABLE_P REPLICA RULE name
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_EnableReplicaRule;
// C: 					n->name = $4;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::EnableReplicaRule;
n.name = Some($4);
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> DISABLE RULE <rule> */
			| DISABLE_P RULE name
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DisableRule;
// C: 					n->name = $3;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::DisableRule;
n.name = Some($3);
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> INHERIT <parent> */
			| INHERIT qualified_name
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_AddInherit;
// C: 					n->def = (Node *) $2;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_def_range(&mut yyframe, ast::AlterTableType::AddInherit, 2);
}
			/* ALTER TABLE <name> NO INHERIT <parent> */
			| NO INHERIT qualified_name
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DropInherit;
// C: 					n->def = (Node *) $3;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_def_range(&mut yyframe, ast::AlterTableType::DropInherit, 3);
}
			/* ALTER TABLE <name> OF <type_name> */
			| OF any_name
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);
// C: 					TypeName   *def = makeTypeNameFromNameList($2);

// C: 					def->location = @2;
// C: 					n->subtype = AT_AddOf;
// C: 					n->def = (Node *) def;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_add_of(&mut yyframe, 2, @2.first as i32);
}
			/* ALTER TABLE <name> NOT OF */
			| NOT OF
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DropOf;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_plain(ast::AlterTableType::DropOf);
}
			/* ALTER TABLE <name> OWNER TO RoleSpec */
			| OWNER TO RoleSpec
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_ChangeOwner;
// C: 					n->newowner = $3;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_change_owner(&mut yyframe, 3);
}
			/* ALTER TABLE <name> SET ACCESS METHOD <amname> */
			| SET ACCESS METHOD name
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_SetAccessMethod;
// C: 					n->name = $4;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_name(&mut yyframe, ast::AlterTableType::SetAccessMethod, 4, false);
}
			/* ALTER TABLE <name> SET TABLESPACE <tablespacename> */
			| SET TABLESPACE name
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_SetTableSpace;
// C: 					n->name = $3;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_name(&mut yyframe, ast::AlterTableType::SetTableSpace, 3, false);
}
			/* ALTER TABLE <name> SET (...) */
			| SET reloptions
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_SetRelOptions;
// C: 					n->def = (Node *) $2;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_list(&mut yyframe, ast::AlterTableType::SetRelOptions, None, 2);
}
			/* ALTER TABLE <name> RESET (...) */
			| RESET reloptions
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_ResetRelOptions;
// C: 					n->def = (Node *) $2;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_list(&mut yyframe, ast::AlterTableType::ResetRelOptions, None, 2);
}
			/* ALTER TABLE <name> REPLICA IDENTITY */
			| REPLICA IDENTITY_P replica_identity
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_ReplicaIdentity;
// C: 					n->def = $3;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::ReplicaIdentity;
n.def = Box::new($3);
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> ENABLE ROW LEVEL SECURITY */
			| ENABLE_P ROW LEVEL SECURITY
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_EnableRowSecurity;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::EnableRowSecurity;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> DISABLE ROW LEVEL SECURITY */
			| DISABLE_P ROW LEVEL SECURITY
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DisableRowSecurity;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::DisableRowSecurity;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> FORCE ROW LEVEL SECURITY */
			| FORCE ROW LEVEL SECURITY
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_ForceRowSecurity;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::ForceRowSecurity;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			/* ALTER TABLE <name> NO FORCE ROW LEVEL SECURITY */
			| NO FORCE ROW LEVEL SECURITY
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_NoForceRowSecurity;
// C: 					$$ = (Node *) n;
let mut n = ast::AlterTableCmd::default();
n.subtype = ast::AlterTableType::NoForceRowSecurity;
$$ = ast::Node::AlterTableCmd(Box::new(n));
}
			| alter_generic_options
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_GenericOptions;
// C: 					n->def = (Node *) $1;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::alter_table_cmd_list(&mut yyframe, ast::AlterTableType::GenericOptions, None, 1);
}
		;

alter_column_default:
			SET DEFAULT a_expr			{
// C:  $$ = $3;
$$ = $3;
}
			| DROP DEFAULT				{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

opt_collate_clause:
			COLLATE any_name
				{

// C: 					CollateClause *n = makeNode(CollateClause);

// C: 					n->arg = NULL;
// C: 					n->collname = $2;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;
yyerror(&yyflocs[(1) - 1], "ALTER COLUMN TYPE COLLATE is not supported");
YYERROR();
$$ = ast::Node::Empty;
}
			| /* EMPTY */				{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

alter_using:
			USING a_expr				{
// C:  $$ = $2;
$$ = $2;
}
			| /* EMPTY */				{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

replica_identity:
			NOTHING
				{

// C: 					ReplicaIdentityStmt *n = makeNode(ReplicaIdentityStmt);

// C: 					n->identity_type = REPLICA_IDENTITY_NOTHING;
// C: 					n->name = NULL;
// C: 					$$ = (Node *) n;
$$ = crate::dialect::pg::actions::replica_identity(&mut yyframe, ast::REPLICA_IDENTITY_NOTHING, None);
}
			| FULL
				{

// C: 					ReplicaIdentityStmt *n = makeNode(ReplicaIdentityStmt);

// C: 					n->identity_type = REPLICA_IDENTITY_FULL;
// C: 					n->name = NULL;
// C: 					$$ = (Node *) n;
$$ = crate::dialect::pg::actions::replica_identity(&mut yyframe, ast::REPLICA_IDENTITY_FULL, None);
}
			| DEFAULT
				{

// C: 					ReplicaIdentityStmt *n = makeNode(ReplicaIdentityStmt);

// C: 					n->identity_type = REPLICA_IDENTITY_DEFAULT;
// C: 					n->name = NULL;
// C: 					$$ = (Node *) n;
$$ = crate::dialect::pg::actions::replica_identity(&mut yyframe, ast::REPLICA_IDENTITY_DEFAULT, None);
}
			| USING INDEX name
				{

// C: 					ReplicaIdentityStmt *n = makeNode(ReplicaIdentityStmt);

// C: 					n->identity_type = REPLICA_IDENTITY_INDEX;
// C: 					n->name = $3;
// C: 					$$ = (Node *) n;
$$ = crate::dialect::pg::actions::replica_identity(&mut yyframe, ast::REPLICA_IDENTITY_INDEX, Some(3));
}
;

reloptions:
			'(' reloption_list ')'					{
// C:  $$ = $2;
$$ = $2;
}
		;

opt_reloptions:		WITH reloptions					{
// C:  $$ = $2;
yyerror(&yyflocs[(1) - 1], "WITH storage parameters are not supported");
YYERROR();
}
			 |		/* EMPTY */						{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

reloption_list:
			reloption_elem							{
// C:  $$ = list_make1($1);
$$ = vec![$1];
}
			| reloption_list ',' reloption_elem		{
// C:  $$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
list.push($3);
$$ = list;
}
		;

/* This should match def_elem and also allow qualified names */
reloption_elem:
			ColLabel '=' def_arg
				{

// C: 					$$ = makeDefElem($1, (Node *) $3, @1);
$$ = crate::dialect::pg::actions::reloption_elem(&mut yyframe, 1, Some(3), (@1).first as i32);
}
			| ColLabel
				{

// C: 					$$ = makeDefElem($1, NULL, @1);
$$ = crate::dialect::pg::actions::reloption_elem(&mut yyframe, 1, None, (@1).first as i32);
}
			| ColLabel '.' ColLabel '=' def_arg
				{

// C: 					$$ = makeDefElemExtended($1, $3, (Node *) $5,
// C: 											 DEFELEM_UNSPEC, @1);
$$ = crate::dialect::pg::actions::reloption_elem_ext(&mut yyframe, 1, 3, Some(5), (@1).first as i32);
}
			| ColLabel '.' ColLabel
				{

// C: 					$$ = makeDefElemExtended($1, $3, NULL, DEFELEM_UNSPEC, @1);
$$ = crate::dialect::pg::actions::reloption_elem_ext(&mut yyframe, 1, 3, None, (@1).first as i32);
}
		;

alter_identity_column_option_list:
			alter_identity_column_option
				{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| alter_identity_column_option_list alter_identity_column_option
				{
// C:  $$ = lappend($1, $2);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
		;

alter_identity_column_option:
			RESTART
				{

// C: 					$$ = makeDefElem("restart", NULL, @1);

$$ = crate::dialect::pg::actions::identity_restart(&mut yyframe, None, (@1).first as i32);
}
			| RESTART opt_with NumericOnly
				{

// C: 					$$ = makeDefElem("restart", (Node *) $3, @1);

$$ = crate::dialect::pg::actions::identity_restart(&mut yyframe, Some(3), (@1).first as i32);
}
			| SET SeqOptElem
				{

// C: 					if (strcmp($2->defname, "as") == 0 ||
// C: 						strcmp($2->defname, "restart") == 0 ||
// C: 						strcmp($2->defname, "owned_by") == 0)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_SYNTAX_ERROR),
// C: 								 errmsg("sequence option \"%s\" not supported here", $2->defname),
// C: 								 parser_errposition(@2)));
// C: 					$$ = $2;

match crate::dialect::pg::actions::identity_set_seqopt(&mut yyframe, 2) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(2) - 1], &msg);
        YYERROR();
    }
}
}
			| SET GENERATED generated_when
				{

// C: 					$$ = makeDefElem("generated", (Node *) makeInteger($3), @1);

$$ = crate::dialect::pg::actions::identity_set_generated(&mut yyframe, 3, (@1).first as i32);
}
		;

PartitionBoundSpec:
			/* a HASH partition */
			FOR VALUES WITH '(' hash_partbound ')'
				{

// C: 					ListCell   *lc;
// C: 					PartitionBoundSpec *n = makeNode(PartitionBoundSpec);

// C: 					n->strategy = PARTITION_STRATEGY_HASH;
// C: 					n->modulus = n->remainder = -1;

// C: 					foreach (lc, $5)
// C: 					{
// C: 						DefElem    *opt = lfirst_node(DefElem, lc);

// C: 						if (strcmp(opt->defname, "modulus") == 0)
// C: 						{
// C: 							if (n->modulus != -1)
// C: 								ereport(ERROR,
// C: 										(errcode(ERRCODE_DUPLICATE_OBJECT),
// C: 										 errmsg("modulus for hash partition provided more than once"),
// C: 										 parser_errposition(opt->location)));
// C: 							n->modulus = defGetInt32(opt);
// C: 						}
// C: 						else if (strcmp(opt->defname, "remainder") == 0)
// C: 						{
// C: 							if (n->remainder != -1)
// C: 								ereport(ERROR,
// C: 										(errcode(ERRCODE_DUPLICATE_OBJECT),
// C: 										 errmsg("remainder for hash partition provided more than once"),
// C: 										 parser_errposition(opt->location)));
// C: 							n->remainder = defGetInt32(opt);
// C: 						}
// C: 						else
// C: 							ereport(ERROR,
// C: 									(errcode(ERRCODE_SYNTAX_ERROR),
// C: 									 errmsg("unrecognized hash partition bound specification \"%s\"",
// C: 											opt->defname),
// C: 									 parser_errposition(opt->location)));
// C: 					}

// C: 					if (n->modulus == -1)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_SYNTAX_ERROR),
// C: 								 errmsg("modulus for hash partition must be specified")));
// C: 					if (n->remainder == -1)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_SYNTAX_ERROR),
// C: 								 errmsg("remainder for hash partition must be specified")));

// C: 					n->location = @3;

// C: 					$$ = n;
match crate::dialect::pg::actions::partition_bound_hash(&mut yyframe, 5, (@3).first as i32) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(3) - 1], &msg);
        YYERROR();
    }
}
}

			/* a LIST partition */
			| FOR VALUES IN_P '(' expr_list ')'
				{

// C: 					PartitionBoundSpec *n = makeNode(PartitionBoundSpec);

// C: 					n->strategy = PARTITION_STRATEGY_LIST;
// C: 					n->is_default = false;
// C: 					n->listdatums = $5;
// C: 					n->location = @3;

// C: 					$$ = n;
$$ = crate::dialect::pg::actions::partition_bound_list(&mut yyframe, 5, (@3).first as i32);
}

			/* a RANGE partition */
			| FOR VALUES FROM '(' expr_list ')' TO '(' expr_list ')'
				{

// C: 					PartitionBoundSpec *n = makeNode(PartitionBoundSpec);

// C: 					n->strategy = PARTITION_STRATEGY_RANGE;
// C: 					n->is_default = false;
// C: 					n->lowerdatums = $5;
// C: 					n->upperdatums = $9;
// C: 					n->location = @3;

// C: 					$$ = n;
$$ = crate::dialect::pg::actions::partition_bound_range(&mut yyframe, 5, 9, (@3).first as i32);
}

			/* a DEFAULT partition */
			| DEFAULT
				{

// C: 					PartitionBoundSpec *n = makeNode(PartitionBoundSpec);

// C: 					n->is_default = true;
// C: 					n->location = @1;

// C: 					$$ = n;
$$ = crate::dialect::pg::actions::partition_bound_default((@1).first as i32);
}
		;

hash_partbound_elem:
		NonReservedWord Iconst
			{

// C: 				$$ = makeDefElem($1, (Node *) makeInteger($2), @1);
$$ = crate::dialect::pg::actions::hash_partbound_elem(&mut yyframe, 1, 2, (@1).first as i32);
}
		;

hash_partbound:
		hash_partbound_elem
			{

// C: 				$$ = list_make1($1);
$$ = vec![$1];
}
		| hash_partbound ',' hash_partbound_elem
			{

// C: 				$$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
list.push($3);
$$ = list;
}
		;

/*****************************************************************************
 *
 *	ALTER TYPE
 *
 * really variants of the ALTER TABLE subcommands with different spellings
 *****************************************************************************/

AlterCompositeTypeStmt:
			ALTER TYPE_P any_name alter_type_cmds
				{

// C: 					AlterTableStmt *n = makeNode(AlterTableStmt);

// C: 					/* can't use qualified_name, sigh */
// C: 					n->relation = makeRangeVarFromAnyName($3, @3, yyscanner);
// C: 					n->cmds = $4;
// C: 					n->objtype = OBJECT_TYPE;
// C: 					$$ = (Node *) n;

match crate::dialect::pg::actions::alter_composite_type(&mut yyframe, 3, 4, (@3).first as i32) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(3) - 1], &msg);
        YYERROR();
    }
}
}
			;

alter_type_cmds:
			alter_type_cmd							{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| alter_type_cmds ',' alter_type_cmd	{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

alter_type_cmd:
			/* ALTER TYPE <name> ADD ATTRIBUTE <coldef> [RESTRICT|CASCADE] */
			ADD_P ATTRIBUTE TableFuncElement opt_drop_behavior
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_AddColumn;
// C: 					n->def = $3;
// C: 					n->behavior = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_type_add_attr(&mut yyframe, 3, 4);
}
			/* ALTER TYPE <name> DROP ATTRIBUTE IF EXISTS <attname> [RESTRICT|CASCADE] */
			| DROP ATTRIBUTE IF_P EXISTS ColId opt_drop_behavior
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DropColumn;
// C: 					n->name = $5;
// C: 					n->behavior = $6;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_type_drop_attr(&mut yyframe, 5, 6, true);
}
			/* ALTER TYPE <name> DROP ATTRIBUTE <attname> [RESTRICT|CASCADE] */
			| DROP ATTRIBUTE ColId opt_drop_behavior
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);

// C: 					n->subtype = AT_DropColumn;
// C: 					n->name = $3;
// C: 					n->behavior = $4;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_type_drop_attr(&mut yyframe, 3, 4, false);
}
			/* ALTER TYPE <name> ALTER ATTRIBUTE <attname> [SET DATA] TYPE <typename> [RESTRICT|CASCADE] */
			| ALTER ATTRIBUTE ColId opt_set_data TYPE_P Typename opt_collate_clause opt_drop_behavior
				{

// C: 					AlterTableCmd *n = makeNode(AlterTableCmd);
// C: 					ColumnDef *def = makeNode(ColumnDef);

// C: 					n->subtype = AT_AlterColumnType;
// C: 					n->name = $3;
// C: 					n->def = (Node *) def;
// C: 					n->behavior = $8;
// C: 					/* We only use these fields of the ColumnDef node */
// C: 					def->typeName = $6;
// C: 					def->collClause = (CollateClause *) $7;
// C: 					def->raw_default = NULL;
// C: 					def->location = @3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_type_alter_attr(&mut yyframe, 3, 6, 7, 8, (@3).first as i32);
}
		;


/*****************************************************************************
 *
 *		QUERY :
 *				close <portalname>
 *
 *****************************************************************************/

ClosePortalStmt:
			CLOSE cursor_name
				{

// C: 					ClosePortalStmt *n = makeNode(ClosePortalStmt);

// C: 					n->portalname = $2;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::close_portal(&mut yyframe, Some(2));
}
			| CLOSE ALL
				{

// C: 					ClosePortalStmt *n = makeNode(ClosePortalStmt);

// C: 					n->portalname = NULL;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::close_portal(&mut yyframe, None);
}
		;


/*****************************************************************************
 *
 *		QUERY :
 *				COPY relname [(columnList)] FROM/TO file [WITH] [(options)]
 *				COPY ( query ) TO file	[WITH] [(options)]
 *
 *				where 'query' can be one of:
 *				{ SELECT | UPDATE | INSERT | DELETE }
 *
 *				and 'file' can be one of:
 *				{ PROGRAM 'command' | STDIN | STDOUT | 'filename' }
 *
 *				In the preferred syntax the options are comma-separated
 *				and use generic identifiers instead of keywords.  The pre-9.0
 *				syntax had a hard-wired, space-separated set of options.
 *
 *				Really old syntax, from versions 7.2 and prior:
 *				COPY [ BINARY ] table FROM/TO file
 *					[ [ USING ] DELIMITERS 'delimiter' ] ]
 *					[ WITH NULL AS 'null string' ]
 *				This option placement is not supported with COPY (query...).
 *
 *****************************************************************************/

CopyStmt:	COPY opt_binary qualified_name opt_column_list
			copy_from opt_program copy_file_name copy_delimiter opt_with
			copy_options where_clause
				{

// C: 					CopyStmt *n = makeNode(CopyStmt);

// C: 					n->relation = $3;
// C: 					n->query = NULL;
// C: 					n->attlist = $4;
// C: 					n->is_from = $5;
// C: 					n->is_program = $6;
// C: 					n->filename = $7;
// C: 					n->whereClause = $11;

// C: 					if (n->is_program && n->filename == NULL)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_SYNTAX_ERROR),
// C: 								 errmsg("STDIN/STDOUT not allowed with PROGRAM"),
// C: 								 parser_errposition(@8)));

// C: 					if (!n->is_from && n->whereClause != NULL)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_SYNTAX_ERROR),
// C: 								 errmsg("WHERE clause not allowed with COPY TO"),
// C: 								 parser_errposition(@11)));

// C: 					n->options = NIL;
// C: 					/* Concatenate user-supplied flags */
// C: 					if ($2)
// C: 						n->options = lappend(n->options, $2);
// C: 					if ($8)
// C: 						n->options = lappend(n->options, $8);
// C: 					if ($10)
// C: 						n->options = list_concat(n->options, $10);
// C: 					$$ = (Node *) n;

match crate::dialect::pg::actions::copy_stmt_table(&mut yyframe, 3, 4, 5, 6, 7, 8, 11, 2, 10) {
    Ok(node) => $$ = node,
    Err((msg, slot)) => {
        yyerror(&yyflocs[(slot) - 1], msg);
        YYERROR();
        $$ = ast::Node::Empty;
    }
}
}
			| COPY '(' PreparableStmt ')' TO opt_program copy_file_name opt_with copy_options
				{

// C: 					CopyStmt *n = makeNode(CopyStmt);

// C: 					n->relation = NULL;
// C: 					n->query = $3;
// C: 					n->attlist = NIL;
// C: 					n->is_from = false;
// C: 					n->is_program = $6;
// C: 					n->filename = $7;
// C: 					n->options = $9;

// C: 					if (n->is_program && n->filename == NULL)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_SYNTAX_ERROR),
// C: 								 errmsg("STDIN/STDOUT not allowed with PROGRAM"),
// C: 								 parser_errposition(@5)));

// C: 					$$ = (Node *) n;

match crate::dialect::pg::actions::copy_stmt_query(&mut yyframe, 3, 6, 7, 9) {
    Ok(node) => $$ = node,
    Err((msg, slot)) => {
        yyerror(&yyflocs[(slot) - 1], msg);
        YYERROR();
        $$ = ast::Node::Empty;
    }
}
}
		;

copy_from:
			FROM									{
// C:  $$ = true;
$$ = true;
}
			| TO										{
// C:  $$ = false;
$$ = false;
}
		;

opt_program:
			PROGRAM									{
// C:  $$ = true;
$$ = true;
}
			| /* EMPTY */							{
// C:  $$ = false;
$$ = false;
}
		;

/*
 * copy_file_name NULL indicates stdio is used. Whether stdin or stdout is
 * used depends on the direction. (It really doesn't make sense to copy from
 * stdout. We silently correct the "typo".)		 - AY 9/94
 */
copy_file_name:
			Sconst									{
// C:  $$ = $1;
$$ = $1;
}
			| STDIN									{
// C:  $$ = NULL;
$$ = String::new();
}
			| STDOUT									{
// C:  $$ = NULL;
$$ = String::new();
}
		;

copy_options: copy_opt_list							{
// C:  $$ = $1;
$$ = $1;
}
			| '(' copy_generic_opt_list ')'			{
// C:  $$ = $2;
$$ = $2;
}
		;

/* old COPY option syntax */
copy_opt_list:
			copy_opt_list copy_opt_item				{
// C:  $$ = lappend($1, $2);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
			| /* EMPTY */							{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

copy_opt_item:
			BINARY
				{

// C: 					$$ = makeDefElem("format", (Node *) makeString("binary"), @1);

$$ = crate::dialect::pg::actions::copy_flag_option("format", "binary", @1.first as i32);
}
			| FREEZE
				{

// C: 					$$ = makeDefElem("freeze", (Node *) makeBoolean(true), @1);

$$ = crate::dialect::pg::actions::copy_bool_option("freeze", true, @1.first as i32);
}
			| DELIMITER opt_as Sconst
				{

// C: 					$$ = makeDefElem("delimiter", (Node *) makeString($3), @1);

$$ = crate::dialect::pg::actions::copy_str_option(&mut yyframe, 3, "delimiter", @1.first as i32);
}
			| NULL_P opt_as Sconst
				{

// C: 					$$ = makeDefElem("null", (Node *) makeString($3), @1);

$$ = crate::dialect::pg::actions::copy_str_option(&mut yyframe, 3, "null", @1.first as i32);
}
			| CSV
				{

// C: 					$$ = makeDefElem("format", (Node *) makeString("csv"), @1);

$$ = crate::dialect::pg::actions::copy_flag_option("format", "csv", @1.first as i32);
}
			| HEADER_P
				{

// C: 					$$ = makeDefElem("header", (Node *) makeBoolean(true), @1);

$$ = crate::dialect::pg::actions::copy_bool_option("header", true, @1.first as i32);
}
			| QUOTE opt_as Sconst
				{

// C: 					$$ = makeDefElem("quote", (Node *) makeString($3), @1);

$$ = crate::dialect::pg::actions::copy_str_option(&mut yyframe, 3, "quote", @1.first as i32);
}
			| ESCAPE opt_as Sconst
				{

// C: 					$$ = makeDefElem("escape", (Node *) makeString($3), @1);

$$ = crate::dialect::pg::actions::copy_str_option(&mut yyframe, 3, "escape", @1.first as i32);
}
			| FORCE QUOTE columnList
				{

// C: 					$$ = makeDefElem("force_quote", (Node *) $3, @1);

$$ = crate::dialect::pg::actions::copy_list_option_at(&mut yyframe, "force_quote", 3, @1.first as i32);
}
			| FORCE QUOTE '*'
				{

// C: 					$$ = makeDefElem("force_quote", (Node *) makeNode(A_Star), @1);

$$ = crate::dialect::pg::actions::copy_star_option("force_quote", @1.first as i32);
}
			| FORCE NOT NULL_P columnList
				{

// C: 					$$ = makeDefElem("force_not_null", (Node *) $4, @1);

$$ = crate::dialect::pg::actions::copy_list_option_at(&mut yyframe, "force_not_null", 4, @1.first as i32);
}
			| FORCE NULL_P columnList
				{

// C: 					$$ = makeDefElem("force_null", (Node *) $3, @1);

$$ = crate::dialect::pg::actions::copy_list_option_at(&mut yyframe, "force_null", 3, @1.first as i32);
}
			| ENCODING Sconst
				{

// C: 					$$ = makeDefElem("encoding", (Node *) makeString($2), @1);

$$ = crate::dialect::pg::actions::copy_str_option(&mut yyframe, 2, "encoding", @1.first as i32);
}
		;

/* The following exist for backward compatibility with very old versions */

opt_binary:
			BINARY
				{

// C: 					$$ = makeDefElem("format", (Node *) makeString("binary"), @1);

$$ = crate::dialect::pg::actions::copy_flag_option("format", "binary", @1.first as i32);
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

copy_delimiter:
			opt_using DELIMITERS Sconst
				{

// C: 					$$ = makeDefElem("delimiter", (Node *) makeString($3), @2);

$$ = crate::dialect::pg::actions::copy_str_option(&mut yyframe, 3, "delimiter", @2.first as i32);
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

opt_using:
			USING
			| /*EMPTY*/
		;

/* new COPY option syntax */
copy_generic_opt_list:
			copy_generic_opt_elem
				{

// C: 					$$ = list_make1($1);

$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| copy_generic_opt_list ',' copy_generic_opt_elem
				{

// C: 					$$ = lappend($1, $3);

$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

copy_generic_opt_elem:
			ColLabel copy_generic_opt_arg
				{

// C: 					$$ = makeDefElem($1, $2, @1);

$$ = crate::dialect::pg::actions::copy_generic_opt_elem(&mut yyframe, 1, 2, @1.first as i32);
}
		;

copy_generic_opt_arg:
			opt_boolean_or_string		{
// C:  $$ = (Node *) makeString($1);
$$ = crate::dialect::pg::actions::string_node(&mut yyframe, 1);
}
			| NumericOnly					{
// C:  $$ = (Node *) $1;
$$ = $1;
}
			| '*'								{
// C:  $$ = (Node *) makeNode(A_Star);
$$ = ast::Node::AStar;
}
			| '(' copy_generic_opt_arg_list ')'		{
// C:  $$ = (Node *) $2;
let items: Vec<ast::Node> = $2;
$$ = ast::Node::List(items);
}
			| /* EMPTY */					{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

copy_generic_opt_arg_list:
			  copy_generic_opt_arg_list_item
				{

// C: 					$$ = list_make1($1);

$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| copy_generic_opt_arg_list ',' copy_generic_opt_arg_list_item
				{

// C: 					$$ = lappend($1, $3);

$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

/* beware of emitting non-string list elements here; see commands/define.c */
copy_generic_opt_arg_list_item:
			opt_boolean_or_string	{
// C:  $$ = (Node *) makeString($1);
$$ = crate::dialect::pg::actions::string_node(&mut yyframe, 1);
}
		;


/*****************************************************************************
 *
 *		QUERY :
 *				CREATE TABLE relname
 *
 *****************************************************************************/

CreateStmt:	CREATE OptTemp TABLE qualified_name '(' OptTableElementList ')'
			OptInherit OptPartitionSpec table_access_method_clause OptWith
			OnCommitOption OptTableSpace
				{

// C: 					CreateStmt *n = makeNode(CreateStmt);

// C: 					$4->relpersistence = $2;
// C: 					n->relation = $4;
// C: 					n->tableElts = $6;
// C: 					n->inhRelations = $8;
// C: 					n->partspec = $9;
// C: 					n->ofTypename = NULL;
// C: 					n->constraints = NIL;
// C: 					n->accessMethod = $10;
// C: 					n->options = $11;
// C: 					n->oncommit = $12;
// C: 					n->tablespacename = $13;
// C: 					n->if_not_exists = false;
// C: 					$$ = (Node *) n;
$$ = crate::dialect::pg::actions::create_table(&mut yyframe, 2, 4, 6, 8, 9, 10, 11, 12, 13, false);
}
		| CREATE OptTemp TABLE IF_P NOT EXISTS qualified_name '('
			OptTableElementList ')' OptInherit OptPartitionSpec table_access_method_clause
			OptWith OnCommitOption OptTableSpace
				{

// C: 					CreateStmt *n = makeNode(CreateStmt);

// C: 					$7->relpersistence = $2;
// C: 					n->relation = $7;
// C: 					n->tableElts = $9;
// C: 					n->inhRelations = $11;
// C: 					n->partspec = $12;
// C: 					n->ofTypename = NULL;
// C: 					n->constraints = NIL;
// C: 					n->accessMethod = $13;
// C: 					n->options = $14;
// C: 					n->oncommit = $15;
// C: 					n->tablespacename = $16;
// C: 					n->if_not_exists = true;
// C: 					$$ = (Node *) n;
$$ = crate::dialect::pg::actions::create_table(&mut yyframe, 2, 7, 9, 11, 12, 13, 14, 15, 16, true);
}
		| CREATE OptTemp TABLE qualified_name OF any_name
			OptTypedTableElementList OptPartitionSpec table_access_method_clause
			OptWith OnCommitOption OptTableSpace
				{

// C: 					CreateStmt *n = makeNode(CreateStmt);

// C: 					$4->relpersistence = $2;
// C: 					n->relation = $4;
// C: 					n->tableElts = $7;
// C: 					n->inhRelations = NIL;
// C: 					n->partspec = $8;
// C: 					n->ofTypename = makeTypeNameFromNameList($6);
// C: 					n->ofTypename->location = @6;
// C: 					n->constraints = NIL;
// C: 					n-// C: 					n->if_not_exists = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_table_of_type(&mut yyframe, 2, 4, 6, 7, 8, 9, 10, 11, 12, false, @6.first as i32);
}
		| CREATE OptTemp TABLE IF_P NOT EXISTS qualified_name OF any_name
			OptTypedTableElementList OptPartitionSpec table_access_method_clause
			OptWith OnCommitOption OptTableSpace
				{

// C: 					CreateStmt *n = makeNode(CreateStmt);

// C: 					$7->relpersistence = $2;
// C: 					n->relation = $7;
// C: 					n->tableElts = $10;
// C: 					n->inhRelations = NIL;
// C: 					n->partspec = $11;
// C: 					n->ofTypename = makeTypeNameFromNameList($9);
// C: 					n->ofTypename->location = @9;
// C: 					n->constraints = NIL;
// C: 					n->accessMethod = $12;
// C: 					n->options = $13;
// C: 					n->oncommit = $14;
// C: 					n->tablespacename = $15;
// C: 					n->if_not_exists = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_table_of_type(&mut yyframe, 2, 7, 9, 10, 11, 12, 13, 14, 15, true, @9.first as i32);
}
		| CREATE OptTemp TABLE qualified_name PARTITION OF qualified_name
			OptTypedTableElementList PartitionBoundSpec OptPartitionSpec
			table_access_method_clause OptWith OnCommitOption OptTableSpace
				{

// C: 					CreateStmt *n = makeNode(CreateStmt);

// C: 					$4->relpersistence = $2;
// C: 					n->relation = $4;
// C: 					n->tableElts = $8;
// C: 					n->inhRelations = list_make1($7);
// C: 					n->partbound = $9;
// C: 					n->partspec = $10;
// C: 					n->ofTypename = NULL;
// C: 					n->constraints = NIL;
// C: 					n->accessMethod = $11;
// C: 					n->options = $12;
// C: 					n->oncommit = $13;
// C: 					n->tablespacename = $14;
// C: 					n->if_not_exists = false;
// C: 					$$ = (Node *) n;
$$ = crate::dialect::pg::actions::create_table_partition_of(&mut yyframe, 2, 4, 7, 8, 9, 10, 11, 12, 13, 14, false);
}
		| CREATE OptTemp TABLE IF_P NOT EXISTS qualified_name PARTITION OF
			qualified_name OptTypedTableElementList PartitionBoundSpec OptPartitionSpec
			table_access_method_clause OptWith OnCommitOption OptTableSpace
				{

// C: 					CreateStmt *n = makeNode(CreateStmt);

// C: 					$7->relpersistence = $2;
// C: 					n->relation = $7;
// C: 					n->tableElts = $11;
// C: 					n->inhRelations = list_make1($10);
// C: 					n->partbound = $12;
// C: 					n->partspec = $13;
// C: 					n->ofTypename = NULL;
// C: 					n->constraints = NIL;
// C: 					n->accessMethod = $14;
// C: 					n->options = $15;
// C: 					n->oncommit = $16;
// C: 					n->tablespacename = $17;
// C: 					n->if_not_exists = true;
// C: 					$$ = (Node *) n;
$$ = crate::dialect::pg::actions::create_table_partition_of(&mut yyframe, 2, 7, 10, 11, 12, 13, 14, 15, 16, 17, true);
}
		;

/*
 * Redundancy here is needed to avoid shift/reduce conflicts,
 * since TEMP is not a reserved word.  See also OptTempTableName.
 *
 * NOTE: we accept both GLOBAL and LOCAL options.  They currently do nothing,
 * but future versions might consider GLOBAL to request SQL-spec-compliant
 * temp table behavior, so warn about that.  Since we have no modules the
 * LOCAL keyword is really meaningless; furthermore, some other products
 * implement LOCAL as meaning the same as our default temp table behavior,
 * so we'll probably continue to treat LOCAL as a noise word.
 */
OptTemp:	TEMPORARY					{
// C:  $$ = RELPERSISTENCE_TEMP;
$$ = 't' as i64;
}
			| TEMP						{
// C:  $$ = RELPERSISTENCE_TEMP;
$$ = 't' as i64;
}
			| LOCAL TEMPORARY			{
// C:  $$ = RELPERSISTENCE_TEMP;
$$ = 't' as i64;
}
			| LOCAL TEMP				{
// C:  $$ = RELPERSISTENCE_TEMP;
$$ = 't' as i64;
}
			| GLOBAL TEMPORARY
				{

// C: 					ereport(WARNING,
// C: 							(errmsg("GLOBAL is deprecated in temporary table creation"),
// C: 							 parser_errposition(@1)));
// C: 					$$ = RELPERSISTENCE_TEMP;

// 受控偏差：GLOBAL 弃用 WARNING 不进 AST（无 warning 通道），接受该形态
// 且 AST 与 TEMP 相同（告警丢弃，不丢语义；DEVIATIONS D-36 同口径）。
$$ = 't' as i64;
}
			| GLOBAL TEMP
				{

// C: 					ereport(WARNING,
// C: 							(errmsg("GLOBAL is deprecated in temporary table creation"),
// C: 							 parser_errposition(@1)));
// C: 					$$ = RELPERSISTENCE_TEMP;

// 受控偏差：GLOBAL 弃用 WARNING 不进 AST（无 warning 通道），接受该形态
// 且 AST 与 TEMP 相同（告警丢弃，不丢语义；DEVIATIONS D-36 同口径）。
$$ = 't' as i64;
}
			| UNLOGGED					{
// C:  $$ = RELPERSISTENCE_UNLOGGED;
$$ = 'u' as i64;
}
			| /*EMPTY*/					{
// C:  $$ = RELPERSISTENCE_PERMANENT;
// 其余 OptTemp 形态保持未译桩（返回 0）；CreateStmt 显式拒绝非 'p' 值。
$$ = 'p' as i64;
}
		;

OptTableElementList:
			TableElementList					{
// C:  $$ = $1;
$$ = $1;
}
			| /*EMPTY*/							{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

OptTypedTableElementList:
			'(' TypedTableElementList ')'		{
// C:  $$ = $2;
$$ = $2;
}
			| /*EMPTY*/							{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

TableElementList:
			TableElement
				{

// C: 					$$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| TableElementList ',' TableElement
				{

// C: 					$$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

TypedTableElementList:
			TypedTableElement
				{

// C: 					$$ = list_make1($1);
$$ = vec![$1];
}
			| TypedTableElementList ',' TypedTableElement
				{

// C: 					$$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
list.push($3);
$$ = list;
}
		;

TableElement:
			columnDef							{
// C:  $$ = $1;
$$ = $1;
}
			| TableLikeClause					{
// C:  $$ = $1;
// 第二十三片转正（TableLikeClause 位掩码 + canonical 全列出）。
$$ = $1;
}
			| TableConstraint					{
// C:  $$ = $1;
$$ = $1;
}
		;

TypedTableElement:
			columnOptions						{
// C:  $$ = $1;
$$ = $1;
}
			| TableConstraint					{
// C:  $$ = $1;
$$ = $1;
}
		;

columnDef:	ColId Typename opt_column_storage opt_column_compression create_generic_options ColQualList
				{

// C: 					ColumnDef *n = makeNode(ColumnDef);

// C: 					n->colname = $1;
// C: 					n->typeName = $2;
// C: 					n->storage_name = $3;
// C: 					n->compression = $4;
// C: 					n->inhcount = 0;
// C: 					n->is_local = true;
// C: 					n->is_not_null = false;
// C: 					n->is_from_type = false;
// C: 					n->storage = 0;
// C: 					n->raw_default = NULL;
// C: 					n->cooked_default = NULL;
// C: 					n->collOid = InvalidOid;
// C: 					n->fdwoptions = $5;
// C: 					SplitColQualList($6, &n->constraints, &n->collClause,
// C: 									 yyscanner);
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;
let mut n = ast::ColumnDef::default();
n.colname = $1;
n.type_name = Some(*$2);
let storage_name: String = $3;
n.storage_name = if storage_name.is_empty() { None } else { Some(storage_name) };
let compression: String = $4;
n.compression = if compression.is_empty() { None } else { Some(compression) };
n.inhcount = 0;
n.is_local = true;
n.is_not_null = false;
n.is_from_type = false;
n.storage = 0;
n.raw_default = Box::new(ast::Node::Empty);
n.cooked_default = Box::new(ast::Node::Empty);
n.fdwoptions = $5;
// SplitColQualList（PG 16）：Constraint 全部保留在 constraints（DEFAULT 不搬到
// raw_default），CollateClause 拆到 coll_clause；其余节点不可达。
let quals: Vec<ast::Node> = $6;
let mut constraints: Vec<ast::Node> = Vec::new();
let mut coll_clause: Box<ast::Node> = Box::new(ast::Node::Empty);
for q in quals {
    match q {
        ast::Node::CollateClause(c) => {
            if !coll_clause.is_empty() {
                yyerror(&yyflocs[(6) - 1], "multiple COLLATE clauses not allowed");
                YYERROR();
            } else {
                coll_clause = Box::new(ast::Node::CollateClause(c));
            }
        }
        other => constraints.push(other),
    }
}
n.constraints = constraints;
n.coll_clause = coll_clause;
n.location = @1.first as i32;
$$ = ast::Node::ColumnDef(Box::new(n));
}
		;

columnOptions:	ColId ColQualList
				{

// C: 					ColumnDef *n = makeNode(ColumnDef);

// C: 					n->colname = $1;
// C: 					n->typeName = NULL;
// C: 					n->inhcount = 0;
// C: 					n->is_local = true;
// C: 					n->is_not_null = false;
// C: 					n->is_from_type = false;
// C: 					n->storage = 0;
// C: 					n->raw_default = NULL;
// C: 					n->cooked_default = NULL;
// C: 					n->collOid = InvalidOid;
// C: 					SplitColQualList($2, &n->constraints, &n->collClause,
// C: 									 yyscanner);
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;
match crate::dialect::pg::actions::column_options(&mut yyframe, 1, 2, (@1).first as i32) {
    Ok(node) => $$ = node,
    Err(()) => {
        yyerror(&yyflocs[(1) - 1], "multiple COLLATE clauses not allowed");
        YYERROR();
    }
}
}
				| ColId WITH OPTIONS ColQualList
				{

// C: 					ColumnDef *n = makeNode(ColumnDef);

// C: 					n->colname = $1;
// C: 					n->typeName = NULL;
// C: 					n->inhcount = 0;
// C: 					n->is_local = true;
// C: 					n->is_not_null = false;
// C: 					n->is_from_type = false;
// C: 					n->storage = 0;
// C: 					n->raw_default = NULL;
// C: 					n->cooked_default = NULL;
// C: 					n->collOid = InvalidOid;
// C: 					SplitColQualList($4, &n->constraints, &n->collClause,
// C: 									 yyscanner);
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;
match crate::dialect::pg::actions::column_options(&mut yyframe, 1, 4, (@1).first as i32) {
    Ok(node) => $$ = node,
    Err(()) => {
        yyerror(&yyflocs[(1) - 1], "multiple COLLATE clauses not allowed");
        YYERROR();
    }
}
}
		;

column_compression:
			COMPRESSION ColId						{
// C:  $$ = $2;
$$ = crate::dialect::pg::actions::take_str(&mut yyframe, 2);
}
			| COMPRESSION DEFAULT					{
// C:  $$ = pstrdup("default");
$$ = String::from("default");
}
		;

opt_column_compression:
			column_compression						{
// C:  $$ = $1;
$$ = crate::dialect::pg::actions::take_str(&mut yyframe, 1);
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = String::new();
}
		;

column_storage:
			STORAGE ColId							{
// C:  $$ = $2;
$$ = $2;
}
			| STORAGE DEFAULT						{
// C:  $$ = pstrdup("default");
$$ = String::from("default");
}
		;

opt_column_storage:
			column_storage							{
// C:  $$ = $1;
$$ = $1;
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = String::new();
}
		;

ColQualList:
			ColQualList ColConstraint				{
// C:  $$ = lappend($1, $2);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

ColConstraint:
			CONSTRAINT name ColConstraintElem
				{

// C: 					Constraint *n = castNode(Constraint, $3);

// C: 					n->conname = $2;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;
let elem: ast::Node = $3;
let mut c = match elem {
    ast::Node::Constraint(c) => *c,
    _ => {
        yyerror(&yyflocs[(3) - 1], "column constraint is not supported");
        YYERROR();
        ast::Constraint::default()
    }
};
c.conname = Some($2);
c.location = @1.first as i32;
$$ = ast::Node::Constraint(Box::new(c));
}
			| ColConstraintElem						{
// C:  $$ = $1;
$$ = $1;
}
			| ConstraintAttr						{
// C:  $$ = $1;
$$ = $1;
}
			| COLLATE any_name
				{

// C: 					/*
// C: 					 * Note: the CollateClause is momentarily included in
// C: 					 * the list built by ColQualList, but we split it out
// C: 					 * again in SplitColQualList.
// C: 					 */
// C: 					CollateClause *n = makeNode(CollateClause);

// C: 					n->arg = NULL;
// C: 					n->collname = $2;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;
let collname: Vec<ast::Node> = $2;
let mut n = ast::CollateClause::default();
n.arg = Box::new(ast::Node::Empty);
n.collname = collname;
n.location = @1.first as i32;
$$ = ast::Node::CollateClause(Box::new(n));
}
		;

/* DEFAULT NULL is already the default for Postgres.
 * But define it here and carry it forward into the system
 * to make it explicit.
 * - thomas 1998-09-13
 *
 * WITH NULL and NULL are not SQL-standard syntax elements,
 * so leave them out. Use DEFAULT NULL to explicitly indicate
 * that a column may have that value. WITH NULL leads to
 * shift/reduce conflicts with WITH TIME ZONE anyway.
 * - thomas 1999-01-08
 *
 * DEFAULT expression must be b_expr not a_expr to prevent shift/reduce
 * conflict on NOT (since NOT might start a subsequent NOT NULL constraint,
 * or be part of a_expr NOT LIKE or similar constructs).
 */
ColConstraintElem:
			NOT NULL_P
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_NOTNULL;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;
let mut c = ast::Constraint::default();
c.contype = ast::ConstrType::NotNull;
c.location = @1.first as i32;
$$ = ast::Node::Constraint(Box::new(c));
}
			| NULL_P
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_NULL;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;
let mut c = ast::Constraint::default();
c.contype = ast::ConstrType::Null;
c.location = @1.first as i32;
$$ = ast::Node::Constraint(Box::new(c));
}
			| UNIQUE opt_unique_null_treatment opt_definition OptConsTableSpace
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_UNIQUE;
// C: 					n->location = @1;
// C: 					n->nulls_not_distinct = !$2;
// C: 					n->keys = NULL;
// C: 					n->options = $3;
// C: 					n->indexname = NULL;
// C: 					n->indexspace = $4;
// C: 					$$ = (Node *) n;
let nulls_distinct: bool = $2;
let opts: Vec<ast::Node> = $3;
if !opts.is_empty() {
    yyerror(&yyflocs[(3) - 1], "WITH storage parameters are not supported");
    YYERROR();
}
let mut c = ast::Constraint::default();
c.contype = ast::ConstrType::Unique;
c.location = @1.first as i32;
c.nulls_not_distinct = !nulls_distinct;
c.keys = Vec::new();
c.options = opts;
c.indexname = None;
c.indexspace = None;
$$ = ast::Node::Constraint(Box::new(c));
}
			| PRIMARY KEY opt_definition OptConsTableSpace
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_PRIMARY;
// C: 					n->location = @1;
// C: 					n->keys = NULL;
// C: 					n->options = $3;
// C: 					n->indexname = NULL;
// C: 					n->indexspace = $4;
// C: 					$$ = (Node *) n;
let opts: Vec<ast::Node> = $3;
if !opts.is_empty() {
    yyerror(&yyflocs[(3) - 1], "WITH storage parameters are not supported");
    YYERROR();
}
let mut c = ast::Constraint::default();
c.contype = ast::ConstrType::Primary;
c.location = @1.first as i32;
c.keys = Vec::new();
c.options = opts;
c.indexname = None;
c.indexspace = None;
$$ = ast::Node::Constraint(Box::new(c));
}
			| CHECK '(' a_expr ')' opt_no_inherit
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_CHECK;
// C: 					n->location = @1;
// C: 					n->is_no_inherit = $5;
// C: 					n->raw_expr = $3;
// C: 					n->cooked_expr = NULL;
// C: 					n->skip_validation = false;
// C: 					n->initially_valid = true;
// C: 					$$ = (Node *) n;
let mut c = ast::Constraint::default();
c.contype = ast::ConstrType::Check;
c.location = @1.first as i32;
c.is_no_inherit = $5;
c.raw_expr = Box::new($3);
c.cooked_expr = Box::new(ast::Node::Empty);
c.skip_validation = false;
c.initially_valid = true;
$$ = ast::Node::Constraint(Box::new(c));
}
			| DEFAULT b_expr
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_DEFAULT;
// C: 					n->location = @1;
// C: 					n->raw_expr = $2;
// C: 					n->cooked_expr = NULL;
// C: 					$$ = (Node *) n;
let mut c = ast::Constraint::default();
c.contype = ast::ConstrType::Default;
c.location = @1.first as i32;
c.raw_expr = Box::new($2);
c.cooked_expr = Box::new(ast::Node::Empty);
$$ = ast::Node::Constraint(Box::new(c));
}
			| GENERATED generated_when AS IDENTITY_P OptParenthesizedSeqOptList
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_IDENTITY;
// C: 					n->generated_when = $2;
// C: 					n->options = $5;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;
let when_code: i64 = $2;
let options: Vec<ast::Node> = $5;
// 序列选项（START/INCREMENT/CACHE/…）未建模：非空即显式拒绝，不静默丢。
if !options.is_empty() {
    yyerror(&yyflocs[(5) - 1], "identity sequence options are not supported");
    YYERROR();
}
let mut c = ast::Constraint::default();
c.contype = ast::ConstrType::Identity;
c.generated_when = char::from_u32(when_code as u32).unwrap_or('\0');
c.options = Vec::new();
c.location = @1.first as i32;
$$ = ast::Node::Constraint(Box::new(c));
}
			| GENERATED generated_when AS '(' a_expr ')' STORED
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_GENERATED;
// C: 					n->generated_when = $2;
// C: 					n->raw_expr = $5;
// C: 					n->cooked_expr = NULL;
// C: 					n->location = @1;

// C: 					/*
// C: 					 * Can't do this in the grammar because of shift/reduce
// C: 					 * conflicts.  (IDENTITY allows both ALWAYS and BY
// C: 					 * DEFAULT, but generated columns only allow ALWAYS.)  We
// C: 					 * can also give a more useful error message and location.
// C: 					 */
// C: 					if ($2 != ATTRIBUTE_IDENTITY_ALWAYS)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_SYNTAX_ERROR),
// C: 								 errmsg("for a generated column, GENERATED ALWAYS must be specified"),
// C: 								 parser_errposition(@2)));

// C: 					$$ = (Node *) n;
let when_code: i64 = $2;
let raw_expr: ast::Node = $5;
if when_code != ast::ATTRIBUTE_IDENTITY_ALWAYS as i64 {
    yyerror(&yyflocs[(2) - 1], "for a generated column, GENERATED ALWAYS must be specified");
    YYERROR();
}
let mut c = ast::Constraint::default();
c.contype = ast::ConstrType::Generated;
c.generated_when = ast::ATTRIBUTE_IDENTITY_ALWAYS;
c.raw_expr = Box::new(raw_expr);
c.cooked_expr = Box::new(ast::Node::Empty);
c.location = @1.first as i32;
$$ = ast::Node::Constraint(Box::new(c));
}
			| REFERENCES qualified_name opt_column_list key_match key_actions
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_FOREIGN;
// C: 					n->location = @1;
// C: 					n->pktable = $2;
// C: 					n->fk_attrs = NIL;
// C: 					n->pk_attrs = $3;
// C: 					n->fk_matchtype = $4;
// C: 					n->fk_upd_action = ($5)->updateAction->action;
// C: 					n->fk_del_action = ($5)->deleteAction->action;
// C: 					n->fk_del_set_cols = ($5)->deleteAction->cols;
// C: 					n->skip_validation = false;
// C: 					n->initially_valid = true;
// C: 					$$ = (Node *) n;
let pktable: ast::RangeVar = *$2;
let pk_attrs: Vec<ast::Node> = $3;
let match_code: i64 = $4;
let actions: ast::KeyActions = *$5;
let mut c = ast::Constraint::default();
c.contype = ast::ConstrType::Foreign;
c.location = @1.first as i32;
c.pktable = Some(pktable);
c.fk_attrs = Vec::new();
c.pk_attrs = pk_attrs;
c.fk_matchtype = char::from_u32(match_code as u32).unwrap_or(ast::FKCONSTR_MATCH_SIMPLE);
c.fk_upd_action = actions.update_action.action;
c.fk_del_action = actions.delete_action.action;
c.fk_del_set_cols = actions.delete_action.cols;
c.skip_validation = false;
c.initially_valid = true;
$$ = ast::Node::Constraint(Box::new(c));
}
		;

opt_unique_null_treatment:
			NULLS_P DISTINCT		{
// C:  $$ = true;
$$ = true;
}
			| NULLS_P NOT DISTINCT	{
// C:  $$ = false;
$$ = false;
}
			| /*EMPTY*/				{
// C:  $$ = true;
$$ = true;
}
		;

generated_when:
			ALWAYS			{
// C:  $$ = ATTRIBUTE_IDENTITY_ALWAYS;
$$ = ast::ATTRIBUTE_IDENTITY_ALWAYS as i64;
}
			| BY DEFAULT	{
// C:  $$ = ATTRIBUTE_IDENTITY_BY_DEFAULT;
$$ = ast::ATTRIBUTE_IDENTITY_BY_DEFAULT as i64;
}
		;

/*
 * ConstraintAttr represents constraint attributes, which we parse as if
 * they were independent constraint clauses, in order to avoid shift/reduce
 * conflicts (since NOT might start either an independent NOT NULL clause
 * or an attribute).  parse_utilcmd.c is responsible for attaching the
 * attribute information to the preceding "real" constraint node, and for
 * complaining if attribute clauses appear in the wrong place or wrong
 * combinations.
 *
 * See also ConstraintAttributeSpec, which can be used in places where
 * there is no parsing conflict.  (Note: currently, NOT VALID and NO INHERIT
 * are allowed clauses in ConstraintAttributeSpec, but not here.  Someday we
 * might need to allow them here too, but for the moment it doesn't seem
 * useful in the statements that use ConstraintAttr.)
 */
ConstraintAttr:
			DEFERRABLE
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_ATTR_DEFERRABLE;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;

let mut c = ast::Constraint::default();
c.contype = ast::ConstrType::AttrDeferrable;
c.location = @1.first as i32;
$$ = ast::Node::Constraint(Box::new(c));
}
			| NOT DEFERRABLE
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_ATTR_NOT_DEFERRABLE;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;

let mut c = ast::Constraint::default();
c.contype = ast::ConstrType::AttrNotDeferrable;
c.location = @1.first as i32;
$$ = ast::Node::Constraint(Box::new(c));
}
			| INITIALLY DEFERRED
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_ATTR_DEFERRED;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;

let mut c = ast::Constraint::default();
c.contype = ast::ConstrType::AttrDeferred;
c.location = @1.first as i32;
$$ = ast::Node::Constraint(Box::new(c));
}
			| INITIALLY IMMEDIATE
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_ATTR_IMMEDIATE;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;

let mut c = ast::Constraint::default();
c.contype = ast::ConstrType::AttrImmediate;
c.location = @1.first as i32;
$$ = ast::Node::Constraint(Box::new(c));
}
		;


TableLikeClause:
			LIKE qualified_name TableLikeOptionList
				{

// C: 					TableLikeClause *n = makeNode(TableLikeClause);

// C: 					n->relation = $2;
// C: 					n->options = $3;
// C: 					n->relationOid = InvalidOid;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::table_like_clause(&mut yyframe, 2, 3);
}
		;

TableLikeOptionList:
				TableLikeOptionList INCLUDING TableLikeOption	{
// C:  $$ = $1 | $3;
let base: i64 = $1;
let bit: i64 = $3;
$$ = base | bit;
}
				| TableLikeOptionList EXCLUDING TableLikeOption	{
// C:  $$ = $1 & ~$3;
let base: i64 = $1;
let bit: i64 = $3;
$$ = base & !bit;
}
				| /* EMPTY */						{
// C:  $$ = 0;
$$ = 0;
}
		;

TableLikeOption:
				COMMENTS			{
// C:  $$ = CREATE_TABLE_LIKE_COMMENTS;
$$ = ast::CREATE_TABLE_LIKE_COMMENTS;
}
				| COMPRESSION		{
// C:  $$ = CREATE_TABLE_LIKE_COMPRESSION;
$$ = ast::CREATE_TABLE_LIKE_COMPRESSION;
}
				| CONSTRAINTS		{
// C:  $$ = CREATE_TABLE_LIKE_CONSTRAINTS;
$$ = ast::CREATE_TABLE_LIKE_CONSTRAINTS;
}
				| DEFAULTS			{
// C:  $$ = CREATE_TABLE_LIKE_DEFAULTS;
$$ = ast::CREATE_TABLE_LIKE_DEFAULTS;
}
				| IDENTITY_P		{
// C:  $$ = CREATE_TABLE_LIKE_IDENTITY;
$$ = ast::CREATE_TABLE_LIKE_IDENTITY;
}
				| GENERATED			{
// C:  $$ = CREATE_TABLE_LIKE_GENERATED;
$$ = ast::CREATE_TABLE_LIKE_GENERATED;
}
				| INDEXES			{
// C:  $$ = CREATE_TABLE_LIKE_INDEXES;
$$ = ast::CREATE_TABLE_LIKE_INDEXES;
}
				| STATISTICS		{
// C:  $$ = CREATE_TABLE_LIKE_STATISTICS;
$$ = ast::CREATE_TABLE_LIKE_STATISTICS;
}
				| STORAGE			{
// C:  $$ = CREATE_TABLE_LIKE_STORAGE;
$$ = ast::CREATE_TABLE_LIKE_STORAGE;
}
				| ALL				{
// C:  $$ = CREATE_TABLE_LIKE_ALL;
$$ = ast::CREATE_TABLE_LIKE_ALL;
}
		;


/* ConstraintElem specifies constraint syntax which is not embedded into
 *	a column definition. ColConstraintElem specifies the embedded form.
 * - thomas 1997-12-03
 */
TableConstraint:
			CONSTRAINT name ConstraintElem
				{

// C: 					Constraint *n = castNode(Constraint, $3);

// C: 					n->conname = $2;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;
let elem: ast::Node = $3;
let mut c = match elem {
    ast::Node::Constraint(c) => *c,
    _ => {
        yyerror(&yyflocs[(3) - 1], "table constraint is not supported");
        YYERROR();
        ast::Constraint::default()
    }
};
c.conname = Some($2);
c.location = @1.first as i32;
$$ = ast::Node::Constraint(Box::new(c));
}
			| ConstraintElem						{
// C:  $$ = $1;
$$ = $1;
}
		;

ConstraintElem:
			CHECK '(' a_expr ')' ConstraintAttributeSpec
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_CHECK;
// C: 					n->location = @1;
// C: 					n->raw_expr = $3;
// C: 					n->cooked_expr = NULL;
// C: 					processCASbits($5, @5, "CHECK",
// C: 								   NULL, NULL, &n->skip_validation,
// C: 								   &n->is_no_inherit, yyscanner);
// C: 					n->initially_valid = !n->skip_validation;
// C: 					$$ = (Node *) n;
match crate::dialect::pg::actions::constraint_check(&mut yyframe, 3, 5, (@1).first as i32) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(5) - 1], &msg);
        YYERROR();
    }
}
}
			| UNIQUE opt_unique_null_treatment '(' columnList ')' opt_c_include opt_definition OptConsTableSpace
				ConstraintAttributeSpec
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_UNIQUE;
// C: 					n->location = @1;
// C: 					n->nulls_not_distinct = !$2;
// C: 					n->keys = $4;
// C: 					n->including = $6;
// C: 					n->options = $7;
// C: 					n->indexname = NULL;
// C: 					n->indexspace = $8;
// C: 					processCASbits($9, @9, "UNIQUE",
// C: 								   &n->deferrable, &n->initdeferred, NULL,
// C: 								   NULL, yyscanner);
// C: 					$$ = (Node *) n;
let nulls_distinct: bool = $2;
/* opt_definition 的 WITH (storage parameters) 保持精确拒绝（上游同文案；
 * 第二十九片起 opt_definition 转直译，约束侧由本臂守门）。 */
let opts_guard: Vec<ast::Node> = $7;
if !opts_guard.is_empty() {
    yyerror(&yyflocs[(7) - 1], "WITH storage parameters are not supported");
    YYERROR();
}
match crate::dialect::pg::actions::constraint_unique_pk(
    &mut yyframe, false, nulls_distinct, 4, 6, 7, 8, 9, (@1).first as i32,
) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(9) - 1], &msg);
        YYERROR();
    }
}
}
			| UNIQUE ExistingIndex ConstraintAttributeSpec
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_UNIQUE;
// C: 					n->location = @1;
// C: 					n->keys = NIL;
// C: 					n->including = NIL;
// C: 					n->options = NIL;
// C: 					n->indexname = $2;
// C: 					n->indexspace = NULL;
// C: 					processCASbits($3, @3, "UNIQUE",
// C: 								   &n->deferrable, &n->initdeferred, NULL,
// C: 								   NULL, yyscanner);
// C: 					$$ = (Node *) n;
match crate::dialect::pg::actions::constraint_using_index(
    &mut yyframe, false, 2, 3, (@1).first as i32,
) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(3) - 1], &msg);
        YYERROR();
    }
}
}
			| PRIMARY KEY '(' columnList ')' opt_c_include opt_definition OptConsTableSpace
				ConstraintAttributeSpec
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_PRIMARY;
// C: 					n->location = @1;
// C: 					n->keys = $4;
// C: 					n->including = $6;
// C: 					n->options = $7;
// C: 					n->indexname = NULL;
// C: 					n->indexspace = $8;
// C: 					processCASbits($9, @9, "PRIMARY KEY",
// C: 								   &n->deferrable, &n->initdeferred, NULL,
// C: 								   NULL, yyscanner);
// C: 					$$ = (Node *) n;
/* opt_definition 的 WITH (storage parameters) 保持精确拒绝（上游同文案；
 * 第二十九片起 opt_definition 转直译，约束侧由本臂守门）。 */
let opts_guard: Vec<ast::Node> = $7;
if !opts_guard.is_empty() {
    yyerror(&yyflocs[(7) - 1], "WITH storage parameters are not supported");
    YYERROR();
}
match crate::dialect::pg::actions::constraint_unique_pk(
    &mut yyframe, true, true, 4, 6, 7, 8, 9, (@1).first as i32,
) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(9) - 1], &msg);
        YYERROR();
    }
}
}
			| PRIMARY KEY ExistingIndex ConstraintAttributeSpec
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_PRIMARY;
// C: 					n->location = @1;
// C: 					n->keys = NIL;
// C: 					n->including = NIL;
// C: 					n->options = NIL;
// C: 					n->indexname = $3;
// C: 					n->indexspace = NULL;
// C: 					processCASbits($4, @4, "PRIMARY KEY",
// C: 								   &n->deferrable, &n->initdeferred, NULL,
// C: 								   NULL, yyscanner);
// C: 					$$ = (Node *) n;
match crate::dialect::pg::actions::constraint_using_index(
    &mut yyframe, true, 3, 4, (@1).first as i32,
) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(4) - 1], &msg);
        YYERROR();
    }
}
}
			| EXCLUDE access_method_clause '(' ExclusionConstraintList ')'
				opt_c_include opt_definition OptConsTableSpace OptWhereClause
				ConstraintAttributeSpec
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_EXCLUSION;
// C: 					n->location = @1;
// C: 					n->access_method = $2;
// C: 					n->exclusions = $4;
// C: 					n->including = $6;
// C: 					n->options = $7;
// C: 					n->indexname = NULL;
// C: 					n->indexspace = $8;
// C: 					n->where_clause = $9;
// C: 					processCASbits($10, @10, "EXCLUDE",
// C: 								   &n->deferrable, &n->initdeferred, NULL,
// C: 								   NULL, yyscanner);
// C: 					$$ = (Node *) n;
/* opt_definition 的 WITH (storage parameters) 保持精确拒绝（上游同文案；
 * 第二十九片起 opt_definition 转直译，约束侧由本臂守门）。 */
let opts_guard: Vec<ast::Node> = $7;
if !opts_guard.is_empty() {
    yyerror(&yyflocs[(7) - 1], "WITH storage parameters are not supported");
    YYERROR();
}
match crate::dialect::pg::actions::constraint_exclude(
    &mut yyframe, 2, 4, 6, 7, 8, 9, 10, (@1).first as i32,
) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(10) - 1], &msg);
        YYERROR();
    }
}
}
			| FOREIGN KEY '(' columnList ')' REFERENCES qualified_name
				opt_column_list key_match key_actions ConstraintAttributeSpec
				{

// C: 					Constraint *n = makeNode(Constraint);

// C: 					n->contype = CONSTR_FOREIGN;
// C: 					n->location = @1;
// C: 					n->pktable = $7;
// C: 					n->fk_attrs = $4;
// C: 					n->pk_attrs = $8;
// C: 					n->fk_matchtype = $9;
// C: 					n->fk_upd_action = ($10)->updateAction->action;
// C: 					n->fk_del_action = ($10)->deleteAction->action;
// C: 					n->fk_del_set_cols = ($10)->deleteAction->cols;
// C: 					processCASbits($11, @11, "FOREIGN KEY",
// C: 								   &n->deferrable, &n->initdeferred,
// C: 								   &n->skip_validation, NULL,
// C: 								   yyscanner);
// C: 					n->initially_valid = !n->skip_validation;
// C: 					$$ = (Node *) n;
match crate::dialect::pg::actions::constraint_foreign_key(
    &mut yyframe, 7, 4, 8, 9, 10, 11, (@1).first as i32,
) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(11) - 1], &msg);
        YYERROR();
    }
}
}
		;

opt_no_inherit:	NO INHERIT							{
// C:   $$ = true;
$$ = true;
}
			| /* EMPTY */							{
// C:   $$ = false;
$$ = false;
}
		;

opt_column_list:
			'(' columnList ')'						{
// C:  $$ = $2;
$$ = $2;
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

columnList:
			columnElem								{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| columnList ',' columnElem				{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

columnElem: ColId
				{

// C: 					$$ = (Node *) makeString($1);
$$ = ast::Node::String($1);
}
		;

opt_c_include:	INCLUDE '(' columnList ')'			{
// C:  $$ = $3;
yyerror(&yyflocs[(1) - 1], "INCLUDE is not supported");
YYERROR();
}
			 |		/* EMPTY */						{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

key_match:  MATCH FULL
			{

// C: 				$$ = FKCONSTR_MATCH_FULL;
$$ = ast::FKCONSTR_MATCH_FULL as i64;
}
		| MATCH PARTIAL
			{

// C: 				ereport(ERROR,
// C: 						(errcode(ERRCODE_FEATURE_NOT_SUPPORTED),
// C: 						 errmsg("MATCH PARTIAL not yet implemented"),
// C: 						 parser_errposition(@1)));
// C: 				$$ = FKCONSTR_MATCH_PARTIAL;
yyerror(&yyflocs[(1) - 1], "MATCH PARTIAL is not supported");
YYERROR();
$$ = ast::FKCONSTR_MATCH_SIMPLE as i64;
}
		| MATCH SIMPLE
			{

// C: 				$$ = FKCONSTR_MATCH_SIMPLE;
$$ = ast::FKCONSTR_MATCH_SIMPLE as i64;
}
		| /*EMPTY*/
			{

// C: 				$$ = FKCONSTR_MATCH_SIMPLE;
$$ = ast::FKCONSTR_MATCH_SIMPLE as i64;
}
		;

ExclusionConstraintList:
			ExclusionConstraintElem					{
// C:  $$ = list_make1($1);
$$ = $1;
}
			| ExclusionConstraintList ',' ExclusionConstraintElem
													{
// C:  $$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
list.extend($3);
$$ = list;
}
		;

ExclusionConstraintElem: index_elem WITH any_operator
			{

// C: 				$$ = list_make2($1, $3);
$$ = crate::dialect::pg::actions::exclusion_elem(&mut yyframe, 1, 3);
}
			/* allow OPERATOR() decoration for the benefit of ruleutils.c */
			| index_elem WITH OPERATOR '(' any_operator ')'
			{

// C: 				$$ = list_make2($1, $5);
$$ = crate::dialect::pg::actions::exclusion_elem(&mut yyframe, 1, 5);
}
		;

OptWhereClause:
			WHERE '(' a_expr ')'					{
// C:  $$ = $3;
$$ = $3;
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

key_actions:
			key_update
				{

// C: 					KeyActions *n = palloc(sizeof(KeyActions));

// C: 					n->updateAction = $1;
// C: 					n->deleteAction = palloc(sizeof(KeyAction));
// C: 					n->deleteAction->action = FKCONSTR_ACTION_NOACTION;
// C: 					n->deleteAction->cols = NIL;
// C: 					$$ = n;
let update_action: ast::KeyAction = $1;
let mut out = Box::<ast::KeyActions>::default();
out.update_action = update_action;
out.delete_action = ast::KeyAction::default();
$$ = out;
}
			| key_delete
				{

// C: 					KeyActions *n = palloc(sizeof(KeyActions));

// C: 					n->updateAction = palloc(sizeof(KeyAction));
// C: 					n->updateAction->action = FKCONSTR_ACTION_NOACTION;
// C: 					n->updateAction->cols = NIL;
// C: 					n->deleteAction = $1;
// C: 					$$ = n;
let delete_action: ast::KeyAction = $1;
let mut out = Box::<ast::KeyActions>::default();
out.update_action = ast::KeyAction::default();
out.delete_action = delete_action;
$$ = out;
}
			| key_update key_delete
				{

// C: 					KeyActions *n = palloc(sizeof(KeyActions));

// C: 					n->updateAction = $1;
// C: 					n->deleteAction = $2;
// C: 					$$ = n;
let update_action: ast::KeyAction = $1;
let delete_action: ast::KeyAction = $2;
let mut out = Box::<ast::KeyActions>::default();
out.update_action = update_action;
out.delete_action = delete_action;
$$ = out;
}
			| key_delete key_update
				{

// C: 					KeyActions *n = palloc(sizeof(KeyActions));

// C: 					n->updateAction = $2;
// C: 					n->deleteAction = $1;
// C: 					$$ = n;
let delete_action: ast::KeyAction = $1;
let update_action: ast::KeyAction = $2;
let mut out = Box::<ast::KeyActions>::default();
out.update_action = update_action;
out.delete_action = delete_action;
$$ = out;
}
			| /*EMPTY*/
				{

// C: 					KeyActions *n = palloc(sizeof(KeyActions));

// C: 					n->updateAction = palloc(sizeof(KeyAction));
// C: 					n->updateAction->action = FKCONSTR_ACTION_NOACTION;
// C: 					n->updateAction->cols = NIL;
// C: 					n->deleteAction = palloc(sizeof(KeyAction));
// C: 					n->deleteAction->action = FKCONSTR_ACTION_NOACTION;
// C: 					n->deleteAction->cols = NIL;
// C: 					$$ = n;
$$ = Box::new(ast::KeyActions::default());
}
		;

key_update: ON UPDATE key_action
				{

// C: 					if (($3)->cols)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_FEATURE_NOT_SUPPORTED),
// C: 								 errmsg("a column list with %s is only supported for ON DELETE actions",
// C: 										($3)->action == FKCONSTR_ACTION_SETNULL ? "SET NULL" : "SET DEFAULT"),
// C: 								 parser_errposition(@1)));
// C: 					$$ = $3;
let action: ast::KeyAction = $3;
if !action.cols.is_empty() {
    yyerror(
        &yyflocs[(1) - 1],
        "a column list with SET NULL/SET DEFAULT is only supported for ON DELETE actions",
    );
    YYERROR();
}
$$ = action;
}
		;

key_delete: ON DELETE_P key_action
				{

// C: 					$$ = $3;
$$ = $3;
}
		;

key_action:
			NO ACTION
				{

// C: 					KeyAction *n = palloc(sizeof(KeyAction));

// C: 					n->action = FKCONSTR_ACTION_NOACTION;
// C: 					n->cols = NIL;
// C: 					$$ = n;
let mut n = ast::KeyAction::default();
n.action = ast::FKCONSTR_ACTION_NOACTION;
n.cols = Vec::new();
$$ = n;
}
			| RESTRICT
				{

// C: 					KeyAction *n = palloc(sizeof(KeyAction));

// C: 					n->action = FKCONSTR_ACTION_RESTRICT;
// C: 					n->cols = NIL;
// C: 					$$ = n;
let mut n = ast::KeyAction::default();
n.action = ast::FKCONSTR_ACTION_RESTRICT;
n.cols = Vec::new();
$$ = n;
}
			| CASCADE
				{

// C: 					KeyAction *n = palloc(sizeof(KeyAction));

// C: 					n->action = FKCONSTR_ACTION_CASCADE;
// C: 					n->cols = NIL;
// C: 					$$ = n;
let mut n = ast::KeyAction::default();
n.action = ast::FKCONSTR_ACTION_CASCADE;
n.cols = Vec::new();
$$ = n;
}
			| SET NULL_P opt_column_list
				{

// C: 					KeyAction *n = palloc(sizeof(KeyAction));

// C: 					n->action = FKCONSTR_ACTION_SETNULL;
// C: 					n->cols = $3;
// C: 					$$ = n;
let cols: Vec<ast::Node> = $3;
let mut n = ast::KeyAction::default();
n.action = ast::FKCONSTR_ACTION_SETNULL;
n.cols = cols;
$$ = n;
}
			| SET DEFAULT opt_column_list
				{

// C: 					KeyAction *n = palloc(sizeof(KeyAction));

// C: 					n->action = FKCONSTR_ACTION_SETDEFAULT;
// C: 					n->cols = $3;
// C: 					$$ = n;
let cols: Vec<ast::Node> = $3;
let mut n = ast::KeyAction::default();
n.action = ast::FKCONSTR_ACTION_SETDEFAULT;
n.cols = cols;
$$ = n;
}
		;

OptInherit: INHERITS '(' qualified_name_list ')'	{
// C:  $$ = $3;
$$ = $3;
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

/* Optional partition key specification */
OptPartitionSpec: PartitionSpec	{
// C:  $$ = $1;
$$ = $1;
}
			| /*EMPTY*/			{
// C:  $$ = NULL;
$$ = None;
}
		;

PartitionSpec: PARTITION BY ColId '(' part_params ')'
				{

// C: 					PartitionSpec *n = makeNode(PartitionSpec);

// C: 					n->strategy = parsePartitionStrategy($3);
// C: 					n->partParams = $5;
// C: 					n->location = @1;

// C: 					$$ = n;
match crate::dialect::pg::actions::partition_spec(&mut yyframe, 3, 5, (@1).first as i32) {
    Ok(node) => $$ = Some(Box::new(node)),
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], &msg);
        YYERROR();
    }
}
}
		;

part_params:	part_elem						{
// C:  $$ = list_make1($1);
$$ = vec![$1];
}
			| part_params ',' part_elem			{
// C:  $$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
list.push($3);
$$ = list;
}
		;

part_elem: ColId opt_collate opt_qualified_name
				{

// C: 					PartitionElem *n = makeNode(PartitionElem);

// C: 					n->name = $1;
// C: 					n->expr = NULL;
// C: 					n->collation = $2;
// C: 					n->opclass = $3;
// C: 					n->location = @1;
// C: 					$$ = n;
$$ = crate::dialect::pg::actions::part_elem_col(&mut yyframe, 1, 2, 3, (@1).first as i32);
}
			| func_expr_windowless opt_collate opt_qualified_name
				{

// C: 					PartitionElem *n = makeNode(PartitionElem);

// C: 					n->name = NULL;
// C: 					n->expr = $1;
// C: 					n->collation = $2;
// C: 					n->opclass = $3;
// C: 					n->location = @1;
// C: 					$$ = n;
$$ = crate::dialect::pg::actions::part_elem_expr(&mut yyframe, 1, 2, 3, (@1).first as i32);
}
			| '(' a_expr ')' opt_collate opt_qualified_name
				{

// C: 					PartitionElem *n = makeNode(PartitionElem);

// C: 					n->name = NULL;
// C: 					n->expr = $2;
// C: 					n->collation = $4;
// C: 					n->opclass = $5;
// C: 					n->location = @1;
// C: 					$$ = n;
$$ = crate::dialect::pg::actions::part_elem_expr(&mut yyframe, 2, 4, 5, (@1).first as i32);
}
		;

table_access_method_clause:
			USING name							{
// C:  $$ = $2;
$$ = $2;
}
			| /*EMPTY*/							{
// C:  $$ = NULL;
$$ = String::new();
}
		;

/* WITHOUT OIDS is legacy only */
OptWith:
			WITH reloptions				{
// C:  $$ = $2;
yyerror(&yyflocs[(1) - 1], "WITH storage parameters are not supported");
YYERROR();
}
			| WITHOUT OIDS				{
// C:  $$ = NIL;
// 上游 WITHOUT OIDS 是 no-op（NIL），接受并规范化掉。
$$ = Vec::new();
}
			| /*EMPTY*/					{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

OnCommitOption:  ON COMMIT DROP				{
// C:  $$ = ONCOMMIT_DROP;
$$ = ast::OnCommitAction::Drop;
}
			| ON COMMIT DELETE_P ROWS		{
// C:  $$ = ONCOMMIT_DELETE_ROWS;
$$ = ast::OnCommitAction::DeleteRows;
}
			| ON COMMIT PRESERVE ROWS		{
// C:  $$ = ONCOMMIT_PRESERVE_ROWS;
$$ = ast::OnCommitAction::PreserveRows;
}
			| /*EMPTY*/						{
// C:  $$ = ONCOMMIT_NOOP;
$$ = ast::OnCommitAction::Noop;
}
		;

OptTableSpace:   TABLESPACE name					{
// C:  $$ = $2;
$$ = $2;
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = String::new();
}
		;

OptConsTableSpace:   USING INDEX TABLESPACE name	{
// C:  $$ = $4;
$$ = $4;
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = String::new();
}
		;

ExistingIndex:   USING INDEX name					{
// C:  $$ = $3;
$$ = $3;
}
		;

/*****************************************************************************
 *
 *		QUERY :
 *				CREATE STATISTICS [[IF NOT EXISTS] stats_name] [(stat types)]
 *					ON expression-list FROM from_list
 *
 * Note: the expectation here is that the clauses after ON are a subset of
 * SELECT syntax, allowing for expressions and joined tables, and probably
 * someday a WHERE clause.  Much less than that is currently implemented,
 * but the grammar accepts it and then we'll throw FEATURE_NOT_SUPPORTED
 * errors as necessary at execution.
 *
 * Statistics name is optional unless IF NOT EXISTS is specified.
 *
 *****************************************************************************/

CreateStatsStmt:
			CREATE STATISTICS opt_qualified_name
			opt_name_list ON stats_params FROM from_list
				{

// C: 					CreateStatsStmt *n = makeNode(CreateStatsStmt);

// C: 					n->defnames = $3;
// C: 					n->stat_types = $4;
// C: 					n->exprs = $6;
// C: 					n->relations = $8;
// C: 					n->stxcomment = NULL;
// C: 					n->if_not_exists = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_stats(&mut yyframe, 3, 4, 6, 8, false);
}
			| CREATE STATISTICS IF_P NOT EXISTS any_name
			opt_name_list ON stats_params FROM from_list
				{

// C: 					CreateStatsStmt *n = makeNode(CreateStatsStmt);

// C: 					n->defnames = $6;
// C: 					n->stat_types = $7;
// C: 					n->exprs = $9;
// C: 					n->relations = $11;
// C: 					n->stxcomment = NULL;
// C: 					n->if_not_exists = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_stats(&mut yyframe, 6, 7, 9, 11, true);
}
			;

/*
 * Statistics attributes can be either simple column references, or arbitrary
 * expressions in parens.  For compatibility with index attributes permitted
 * in CREATE INDEX, we allow an expression that's just a function call to be
 * written without parens.
 */

stats_params:	stats_param							{
// C:  $$ = list_make1($1);
$$ = vec![$1];
}
			| stats_params ',' stats_param			{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

/* 第二十八片：stats_param 恒产出 StatsElem 节点，改走既有 <node> 通道
 * （上游 <selem> 不加 union 成员——D-42 口径）。 */
stats_param:	ColId
				{

// C: 					$$ = makeNode(StatsElem);
// C: 					$$->name = $1;
// C: 					$$->expr = NULL;

$$ = crate::dialect::pg::actions::stats_param_name(&mut yyframe, 1);
}
			| func_expr_windowless
				{

// C: 					$$ = makeNode(StatsElem);
// C: 					$$->name = NULL;
// C: 					$$->expr = $1;

$$ = crate::dialect::pg::actions::stats_param_expr(&mut yyframe, 1);
}
			| '(' a_expr ')'
				{

// C: 					$$ = makeNode(StatsElem);
// C: 					$$->name = NULL;
// C: 					$$->expr = $2;

$$ = crate::dialect::pg::actions::stats_param_expr(&mut yyframe, 2);
}
		;

/*****************************************************************************
 *
 *		QUERY :
 *				ALTER STATISTICS [IF EXISTS] stats_name
 *					SET STATISTICS  <SignedIconst>
 *
 *****************************************************************************/

AlterStatsStmt:
			ALTER STATISTICS any_name SET STATISTICS SignedIconst
				{

// C: 					AlterStatsStmt *n = makeNode(AlterStatsStmt);

// C: 					n->defnames = $3;
// C: 					n->missing_ok = false;
// C: 					n->stxstattarget = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_stats(&mut yyframe, 3, false, 6);
}
			| ALTER STATISTICS IF_P EXISTS any_name SET STATISTICS SignedIconst
				{

// C: 					AlterStatsStmt *n = makeNode(AlterStatsStmt);

// C: 					n->defnames = $5;
// C: 					n->missing_ok = true;
// C: 					n->stxstattarget = $8;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_stats(&mut yyframe, 5, true, 8);
}
			;

/*****************************************************************************
 *
 *		QUERY :
 *				CREATE TABLE relname AS SelectStmt [ WITH [NO] DATA ]
 *
 *
 * Note: SELECT ... INTO is a now-deprecated alternative for this.
 *
 *****************************************************************************/

CreateAsStmt:
		CREATE OptTemp TABLE create_as_target AS SelectStmt opt_with_data
				{

// C: 					CreateTableAsStmt *ctas = makeNode(CreateTableAsStmt);

// C: 					ctas->query = $6;
// C: 					ctas->into = $4;
// C: 					ctas->objtype = OBJECT_TABLE;
// C: 					ctas->is_select_into = false;
// C: 					ctas->if_not_exists = false;
// C: 					/* cram additional flags into the IntoClause */
// C: 					$4->rel->relpersistence = $2;
// C: 					$4->skipData = !($7);
// C: 					$$ = (Node *) ctas;
let persistence: i64 = $2;
if persistence != ('p' as i64) {
    yyerror(&yyflocs[(2) - 1], "CREATE TEMP/UNLOGGED TABLE AS is not supported");
    YYERROR();
}
let into_node: Option<Box<ast::Node>> = $4;
let mut into = match into_node {
    Some(node) => match *node {
        ast::Node::IntoClause(n) => *n,
        _ => {
            yyerror(&yyflocs[(4) - 1], "CREATE TABLE AS target is not supported");
            YYERROR();
            ast::IntoClause::default()
        }
    },
    None => {
        yyerror(&yyflocs[(4) - 1], "CREATE TABLE AS target is not supported");
        YYERROR();
        ast::IntoClause::default()
    }
};
into.rel.relpersistence = 'p';
into.skip_data = !$7;
let mut n = ast::CreateTableAsStmt::default();
n.query = Box::new($6);
n.into = Box::new(ast::Node::IntoClause(Box::new(into)));
n.objtype = ast::ObjectType::Table;
n.is_select_into = false;
n.if_not_exists = false;
$$ = ast::Node::CreateTableAsStmt(Box::new(n));
}
		| CREATE OptTemp TABLE IF_P NOT EXISTS create_as_target AS SelectStmt opt_with_data
				{

// C: 					CreateTableAsStmt *ctas = makeNode(CreateTableAsStmt);

// C: 					ctas->query = $9;
// C: 					ctas->into = $7;
// C: 					ctas->objtype = OBJECT_TABLE;
// C: 					ctas->is_select_into = false;
// C: 					ctas->if_not_exists = true;
// C: 					/* cram additional flags into the IntoClause */
// C: 					$7->rel->relpersistence = $2;
// C: 					$7->skipData = !($10);
// C: 					$$ = (Node *) ctas;
let persistence: i64 = $2;
if persistence != ('p' as i64) {
    yyerror(&yyflocs[(2) - 1], "CREATE TEMP/UNLOGGED TABLE AS is not supported");
    YYERROR();
}
let into_node: Option<Box<ast::Node>> = $7;
let mut into = match into_node {
    Some(node) => match *node {
        ast::Node::IntoClause(n) => *n,
        _ => {
            yyerror(&yyflocs[(7) - 1], "CREATE TABLE AS target is not supported");
            YYERROR();
            ast::IntoClause::default()
        }
    },
    None => {
        yyerror(&yyflocs[(7) - 1], "CREATE TABLE AS target is not supported");
        YYERROR();
        ast::IntoClause::default()
    }
};
into.rel.relpersistence = 'p';
into.skip_data = !$10;
let mut n = ast::CreateTableAsStmt::default();
n.query = Box::new($9);
n.into = Box::new(ast::Node::IntoClause(Box::new(into)));
n.objtype = ast::ObjectType::Table;
n.is_select_into = false;
n.if_not_exists = true;
$$ = ast::Node::CreateTableAsStmt(Box::new(n));
}
		;

create_as_target:
			qualified_name opt_column_list table_access_method_clause
			OptWith OnCommitOption OptTableSpace
				{

// C: 					$$ = makeNode(IntoClause);
// C: 					$$->rel = $1;
// C: 					$$->colNames = $2;
// C: 					$$->accessMethod = $3;
// C: 					$$->options = $4;
// C: 					$$->onCommit = $5;
// C: 					$$->tableSpaceName = $6;
// C: 					$$->viewQuery = NULL;
// C: 					$$->skipData = false;		/* might get changed later */
let access_method: String = $3;
let tsp: String = $6;
let mut into = ast::IntoClause::default();
into.rel = *$1;
into.col_names = $2;
into.access_method = if access_method.is_empty() { None } else { Some(access_method) };
into.options = $4;
into.on_commit = $5;
into.table_space_name = if tsp.is_empty() { None } else { Some(tsp) };
into.view_query = Box::new(ast::Node::Empty);
into.skip_data = false;
$$ = Some(Box::new(ast::Node::IntoClause(Box::new(into))));
}
		;

opt_with_data:
			WITH DATA_P								{
// C:  $$ = true;
$$ = true;
}
			| WITH NO DATA_P						{
// C:  $$ = false;
$$ = false;
}
			| /*EMPTY*/								{
// C:  $$ = true;
$$ = true;
}
		;


/*****************************************************************************
 *
 *		QUERY :
 *				CREATE MATERIALIZED VIEW relname AS SelectStmt
 *
 *****************************************************************************/

CreateMatViewStmt:
		CREATE OptNoLog MATERIALIZED VIEW create_mv_target AS SelectStmt opt_with_data
				{

// C: 					CreateTableAsStmt *ctas = makeNode(CreateTableAsStmt);

// C: 					ctas->query = $7;
// C: 					ctas->into = $5;
// C: 					ctas->objtype = OBJECT_MATVIEW;
// C: 					ctas->is_select_into = false;
// C: 					ctas->if_not_exists = false;
// C: 					/* cram additional flags into the IntoClause */
// C: 					$5->rel->relpersistence = $2;
// C: 					$5->skipData = !($8);
// C: 					$$ = (Node *) ctas;

match crate::dialect::pg::actions::create_matview(&mut yyframe, 2, 5, 7, 8, false) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(5) - 1], msg);
        YYERROR();
        $$ = ast::Node::Empty;
    }
}
}
		| CREATE OptNoLog MATERIALIZED VIEW IF_P NOT EXISTS create_mv_target AS SelectStmt opt_with_data
				{

// C: 					CreateTableAsStmt *ctas = makeNode(CreateTableAsStmt);

// C: 					ctas->query = $10;
// C: 					ctas->into = $8;
// C: 					ctas->objtype = OBJECT_MATVIEW;
// C: 					ctas->is_select_into = false;
// C: 					ctas->if_not_exists = true;
// C: 					/* cram additional flags into the IntoClause */
// C: 					$8->rel->relpersistence = $2;
// C: 					$8->skipData = !($11);
// C: 					$$ = (Node *) ctas;

match crate::dialect::pg::actions::create_matview(&mut yyframe, 2, 8, 10, 11, true) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(8) - 1], msg);
        YYERROR();
        $$ = ast::Node::Empty;
    }
}
}
		;

create_mv_target:
			qualified_name opt_column_list table_access_method_clause opt_reloptions OptTableSpace
				{

// C: 					$$ = makeNode(IntoClause);
// C: 					$$->rel = $1;
// C: 					$$->colNames = $2;
// C: 					$$->accessMethod = $3;
// C: 					$$->options = $4;
// C: 					$$->onCommit = ONCOMMIT_NOOP;
// C: 					$$->tableSpaceName = $5;
// C: 					$$->viewQuery = NULL;		/* filled at analysis time */
// C: 					$$->skipData = false;		/* might get changed later */

$$ = crate::dialect::pg::actions::create_mv_target(&mut yyframe, 1, 2, 3, 4, 5);
}
		;

OptNoLog:	UNLOGGED					{
// C:  $$ = RELPERSISTENCE_UNLOGGED;
$$ = 'u' as i64;
}
			| /*EMPTY*/					{
// C:  $$ = RELPERSISTENCE_PERMANENT;
$$ = 'p' as i64;
}
		;


/*****************************************************************************
 *
 *		QUERY :
 *				REFRESH MATERIALIZED VIEW qualified_name
 *
 *****************************************************************************/

RefreshMatViewStmt:
			REFRESH MATERIALIZED VIEW opt_concurrently qualified_name opt_with_data
				{

// C: 					RefreshMatViewStmt *n = makeNode(RefreshMatViewStmt);

// C: 					n->concurrent = $4;
// C: 					n->relation = $5;
// C: 					n->skipData = !($6);
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::refresh_matview(&mut yyframe, 4, 5, 6);
}
		;


/*****************************************************************************
 *
 *		QUERY :
 *				CREATE SEQUENCE seqname
 *				ALTER SEQUENCE seqname
 *
 *****************************************************************************/

CreateSeqStmt:
			CREATE OptTemp SEQUENCE qualified_name OptSeqOptList
				{

// C: 					CreateSeqStmt *n = makeNode(CreateSeqStmt);

// C: 					$4->relpersistence = $2;
// C: 					n->sequence = $4;
// C: 					n->options = $5;
// C: 					n->ownerId = InvalidOid;
// C: 					n->if_not_exists = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_seq(&mut yyframe, 2, 4, 5, false);
}
			| CREATE OptTemp SEQUENCE IF_P NOT EXISTS qualified_name OptSeqOptList
				{

// C: 					CreateSeqStmt *n = makeNode(CreateSeqStmt);

// C: 					$7->relpersistence = $2;
// C: 					n->sequence = $7;
// C: 					n->options = $8;
// C: 					n->ownerId = InvalidOid;
// C: 					n->if_not_exists = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_seq(&mut yyframe, 2, 7, 8, true);
}
		;

AlterSeqStmt:
			ALTER SEQUENCE qualified_name SeqOptList
				{

// C: 					AlterSeqStmt *n = makeNode(AlterSeqStmt);

// C: 					n->sequence = $3;
// C: 					n->options = $4;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_seq(&mut yyframe, 3, 4, false);
}
			| ALTER SEQUENCE IF_P EXISTS qualified_name SeqOptList
				{

// C: 					AlterSeqStmt *n = makeNode(AlterSeqStmt);

// C: 					n->sequence = $5;
// C: 					n->options = $6;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_seq(&mut yyframe, 5, 6, true);
}

		;

OptSeqOptList: SeqOptList							{
// C:  $$ = $1;
$$ = $1;
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

OptParenthesizedSeqOptList: '(' SeqOptList ')'		{
// C:  $$ = $2;
// 序列选项（START/INCREMENT/CACHE/CYCLE/…）未建模：显式拒绝，不静默丢。
yyerror(&yyflocs[(1) - 1], "identity sequence options are not supported");
YYERROR();
$$ = Vec::new();
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

SeqOptList: SeqOptElem								{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| SeqOptList SeqOptElem					{
// C:  $$ = lappend($1, $2);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
		;

SeqOptElem: AS SimpleTypename
				{

// C: 					$$ = makeDefElem("as", (Node *) $2, @1);

$$ = crate::dialect::pg::actions::seq_opt_elem_typnam(&mut yyframe, "as", 2, @1.first as i32);
}
			| CACHE NumericOnly
				{

// C: 					$$ = makeDefElem("cache", (Node *) $2, @1);

$$ = crate::dialect::pg::actions::seq_opt_elem_node(&mut yyframe, "cache", 2, @1.first as i32);
}
			| CYCLE
				{

// C: 					$$ = makeDefElem("cycle", (Node *) makeBoolean(true), @1);

$$ = crate::dialect::pg::actions::seq_opt_cycle(&mut yyframe, true, @1.first as i32);
}
			| NO CYCLE
				{

// C: 					$$ = makeDefElem("cycle", (Node *) makeBoolean(false), @1);

$$ = crate::dialect::pg::actions::seq_opt_cycle(&mut yyframe, false, @1.first as i32);
}
			| INCREMENT opt_by NumericOnly
				{

// C: 					$$ = makeDefElem("increment", (Node *) $3, @1);

$$ = crate::dialect::pg::actions::seq_opt_elem_node(&mut yyframe, "increment", 3, @1.first as i32);
}
			| LOGGED
				{

// C: 					$$ = makeDefElem("logged", NULL, @1);

$$ = crate::dialect::pg::actions::seq_opt_elem("logged", ast::Node::Empty, @1.first as i32);
}
			| MAXVALUE NumericOnly
				{

// C: 					$$ = makeDefElem("maxvalue", (Node *) $2, @1);

$$ = crate::dialect::pg::actions::seq_opt_elem_node(&mut yyframe, "maxvalue", 2, @1.first as i32);
}
			| MINVALUE NumericOnly
				{

// C: 					$$ = makeDefElem("minvalue", (Node *) $2, @1);

$$ = crate::dialect::pg::actions::seq_opt_elem_node(&mut yyframe, "minvalue", 2, @1.first as i32);
}
			| NO MAXVALUE
				{

// C: 					$$ = makeDefElem("maxvalue", NULL, @1);

$$ = crate::dialect::pg::actions::seq_opt_elem("maxvalue", ast::Node::Empty, @1.first as i32);
}
			| NO MINVALUE
				{

// C: 					$$ = makeDefElem("minvalue", NULL, @1);

$$ = crate::dialect::pg::actions::seq_opt_elem("minvalue", ast::Node::Empty, @1.first as i32);
}
			| OWNED BY any_name
				{

// C: 					$$ = makeDefElem("owned_by", (Node *) $3, @1);

$$ = crate::dialect::pg::actions::seq_opt_elem_list(&mut yyframe, "owned_by", 3, @1.first as i32);
}
			| SEQUENCE NAME_P any_name
				{

// C: 					$$ = makeDefElem("sequence_name", (Node *) $3, @1);

$$ = crate::dialect::pg::actions::seq_opt_elem_list(&mut yyframe, "sequence_name", 3, @1.first as i32);
}
			| START opt_with NumericOnly
				{

// C: 					$$ = makeDefElem("start", (Node *) $3, @1);

$$ = crate::dialect::pg::actions::seq_opt_elem_node(&mut yyframe, "start", 3, @1.first as i32);
}
			| RESTART
				{

// C: 					$$ = makeDefElem("restart", NULL, @1);

$$ = crate::dialect::pg::actions::seq_opt_elem("restart", ast::Node::Empty, @1.first as i32);
}
			| RESTART opt_with NumericOnly
				{

// C: 					$$ = makeDefElem("restart", (Node *) $3, @1);

$$ = crate::dialect::pg::actions::seq_opt_elem_node(&mut yyframe, "restart", 3, @1.first as i32);
}
			| UNLOGGED
				{

// C: 					$$ = makeDefElem("unlogged", NULL, @1);

$$ = crate::dialect::pg::actions::seq_opt_elem("unlogged", ast::Node::Empty, @1.first as i32);
}
		;

opt_by:		BY
			| /* EMPTY */
	  ;

NumericOnly:
			FCONST								{
// C:  $$ = (Node *) makeFloat($1);
$$ = crate::dialect::pg::actions::numeric_float_at(&mut yyframe, 1, false, @1.first as i32);
}
			| '+' FCONST						{
// C:  $$ = (Node *) makeFloat($2);
$$ = crate::dialect::pg::actions::numeric_float_at(&mut yyframe, 2, false, @1.first as i32);
}
			| '-' FCONST
				{

// C: 					Float	   *f = makeFloat($2);

// C: 					doNegateFloat(f);
// C: 					$$ = (Node *) f;

$$ = crate::dialect::pg::actions::numeric_float_at(&mut yyframe, 2, true, @1.first as i32);
}
			| SignedIconst						{
// C:  $$ = (Node *) makeInteger($1);
$$ = crate::dialect::pg::actions::numeric_int_at(&mut yyframe, 1, @1.first as i32);
}
		;

NumericOnly_list:	NumericOnly						{
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
				| NumericOnly_list ',' NumericOnly	{
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

/*****************************************************************************
 *
 *		QUERIES :
 *				CREATE [OR REPLACE] [TRUSTED] [PROCEDURAL] LANGUAGE ...
 *				DROP [PROCEDURAL] LANGUAGE ...
 *
 *****************************************************************************/

CreatePLangStmt:
			CREATE opt_or_replace opt_trusted opt_procedural LANGUAGE name
			{

// C: 				/*
// C: 				 * We now interpret parameterless CREATE LANGUAGE as
// C: 				 * CREATE EXTENSION.  "OR REPLACE" is silently translated
// C: 				 * to "IF NOT EXISTS", which isn't quite the same, but
// C: 				 * seems more useful than throwing an error.  We just
// C: 				 * ignore TRUSTED, as the previous code would have too.
// C: 				 */
// C: 				CreateExtensionStmt *n = makeNode(CreateExtensionStmt);

// C: 				n->if_not_exists = $2;
// C: 				n->extname = $6;
// C: 				n->options = NIL;
// C: 				$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_plang_ext(&mut yyframe, 2, 6);
}
			| CREATE opt_or_replace opt_trusted opt_procedural LANGUAGE name
			  HANDLER handler_name opt_inline_handler opt_validator
			{

// C: 				CreatePLangStmt *n = makeNode(CreatePLangStmt);

// C: 				n->replace = $2;
// C: 				n->plname = $6;
// C: 				n->plhandler = $8;
// C: 				n->plinline = $9;
// C: 				n->plvalidator = $10;
// C: 				n->pltrusted = $3;
// C: 				$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_plang(&mut yyframe, 2, 3, 6, 8, 9, 10);
}
		;

opt_trusted:
			TRUSTED									{
// C:  $$ = true;
$$ = true;
}
			| /*EMPTY*/								{
// C:  $$ = false;
$$ = false;
}
		;

/* This ought to be just func_name, but that causes reduce/reduce conflicts
 * (CREATE LANGUAGE is the only place where func_name isn't followed by '(').
 * Work around by using simple names, instead.
 */
handler_name:
			name						{
// C:  $$ = list_make1(makeString($1));
$$ = crate::dialect::pg::actions::list1_str(&mut yyframe, 1);
}
			| name attrs				{
// C:  $$ = lcons(makeString($1), $2);
$$ = crate::dialect::pg::actions::handler_name(&mut yyframe, 1, Some(2));
}
		;

opt_inline_handler:
			INLINE_P handler_name					{
// C:  $$ = $2;
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 2);
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

validator_clause:
			VALIDATOR handler_name					{
// C:  $$ = $2;
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 2);
}
			| NO VALIDATOR							{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

opt_validator:
			validator_clause						{
// C:  $$ = $1;
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 1);
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

opt_procedural:
			PROCEDURAL
			| /*EMPTY*/
		;

/*****************************************************************************
 *
 *		QUERY:
 *             CREATE TABLESPACE tablespace LOCATION '/path/to/tablespace/'
 *
 *****************************************************************************/

CreateTableSpaceStmt: CREATE TABLESPACE name OptTableSpaceOwner LOCATION Sconst opt_reloptions
				{

// C: 					CreateTableSpaceStmt *n = makeNode(CreateTableSpaceStmt);

// C: 					n->tablespacename = $3;
// C: 					n->owner = $4;
// C: 					n->location = $6;
// C: 					n->options = $7;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_tablespace(&mut yyframe, 3, 4, 6, 7);
}
		;

/* 第二十八片：OptTableSpaceOwner 恒产出 RoleSpec 节点 / NULL（Node::Empty），
 * 改走既有 <node> 通道（上游 <rolespec> 不加 union 成员——D-42 口径）。 */
OptTableSpaceOwner: OWNER RoleSpec		{
// C:  $$ = $2;
$$ = $2;
}
			| /*EMPTY */				{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

/*****************************************************************************
 *
 *		QUERY :
 *				DROP TABLESPACE <tablespace>
 *
 *		No need for drop behaviour as we cannot implement dependencies for
 *		objects in other databases; we can only support RESTRICT.
 *
 ****************************************************************************/

DropTableSpaceStmt: DROP TABLESPACE name
				{

// C: 					DropTableSpaceStmt *n = makeNode(DropTableSpaceStmt);

// C: 					n->tablespacename = $3;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_tablespace(&mut yyframe, 3, false);
}
				|  DROP TABLESPACE IF_P EXISTS name
				{

// C: 					DropTableSpaceStmt *n = makeNode(DropTableSpaceStmt);

// C: 					n->tablespacename = $5;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_tablespace(&mut yyframe, 5, true);
}
		;

/*****************************************************************************
 *
 *		QUERY:
 *             CREATE EXTENSION extension
 *             [ WITH ] [ SCHEMA schema ] [ VERSION version ]
 *
 *****************************************************************************/

CreateExtensionStmt: CREATE EXTENSION name opt_with create_extension_opt_list
				{

// C: 					CreateExtensionStmt *n = makeNode(CreateExtensionStmt);

// C: 					n->extname = $3;
// C: 					n->if_not_exists = false;
// C: 					n->options = $5;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_extension_stmt(&mut yyframe, 3, 5, false);
}
				| CREATE EXTENSION IF_P NOT EXISTS name opt_with create_extension_opt_list
				{

// C: 					CreateExtensionStmt *n = makeNode(CreateExtensionStmt);

// C: 					n->extname = $6;
// C: 					n->if_not_exists = true;
// C: 					n->options = $8;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_extension_stmt(&mut yyframe, 6, 8, true);
}
		;

create_extension_opt_list:
			create_extension_opt_list create_extension_opt_item
				{
// C:  $$ = lappend($1, $2);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
			| /* EMPTY */
				{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

create_extension_opt_item:
			SCHEMA name
				{

// C: 					$$ = makeDefElem("schema", (Node *) makeString($2), @1);

$$ = crate::dialect::pg::actions::create_extension_opt_str(&mut yyframe, "schema", 2, yyflocs[(1) - 1].first as i32);
}
			| VERSION_P NonReservedWord_or_Sconst
				{

// C: 					$$ = makeDefElem("new_version", (Node *) makeString($2), @1);

$$ = crate::dialect::pg::actions::create_extension_opt_str(&mut yyframe, "new_version", 2, yyflocs[(1) - 1].first as i32);
}
			| FROM NonReservedWord_or_Sconst
				{

// C: 					ereport(ERROR,
// C: 							(errcode(ERRCODE_FEATURE_NOT_SUPPORTED),
// C: 							 errmsg("CREATE EXTENSION ... FROM is no longer supported"),
// C: 							 parser_errposition(@1)));

yyerror(&yyflocs[(1) - 1], "CREATE EXTENSION ... FROM is no longer supported");
YYERROR();
$$ = ast::Node::Empty;
}
			| CASCADE
				{

// C: 					$$ = makeDefElem("cascade", (Node *) makeBoolean(true), @1);

$$ = crate::dialect::pg::actions::create_extension_opt_cascade(yyflocs[(1) - 1].first as i32);
}
		;

/*****************************************************************************
 *
 * ALTER EXTENSION name UPDATE [ TO version ]
 *
 *****************************************************************************/

AlterExtensionStmt: ALTER EXTENSION name UPDATE alter_extension_opt_list
				{

// C: 					AlterExtensionStmt *n = makeNode(AlterExtensionStmt);

// C: 					n->extname = $3;
// C: 					n->options = $5;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_extension(&mut yyframe, 3, 5);
}
		;

alter_extension_opt_list:
			alter_extension_opt_list alter_extension_opt_item
				{
// C:  $$ = lappend($1, $2);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
			| /* EMPTY */
				{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

alter_extension_opt_item:
			TO NonReservedWord_or_Sconst
				{

// C: 					$$ = makeDefElem("new_version", (Node *) makeString($2), @1);

$$ = crate::dialect::pg::actions::alter_extension_opt_item(&mut yyframe, 2, (@1).first as i32);
}
		;

/*****************************************************************************
 *
 * ALTER EXTENSION name ADD/DROP object-identifier
 *
 *****************************************************************************/

AlterExtensionContentsStmt:
			ALTER EXTENSION name add_drop object_type_name name
				{

// C: 					AlterExtensionContentsStmt *n = makeNode(AlterExtensionContentsStmt);

// C: 					n->extname = $3;
// C: 					n->action = $4;
// C: 					n->objtype = $5;
// C: 					n->object = (Node *) makeString($6);
// C: 					$$ = (Node *) n;


match crate::dialect::pg::actions::alter_extension_contents_named(&mut yyframe, 3, 4, 5, 6)
{
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| ALTER EXTENSION name add_drop object_type_any_name any_name
				{

// C: 					AlterExtensionContentsStmt *n = makeNode(AlterExtensionContentsStmt);

// C: 					n->extname = $3;
// C: 					n->action = $4;
// C: 					n->objtype = $5;
// C: 					n->object = (Node *) $6;
// C: 					$$ = (Node *) n;


match crate::dialect::pg::actions::alter_extension_contents_any_name(&mut yyframe, 3, 4, 5, 6)
{
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| ALTER EXTENSION name add_drop AGGREGATE aggregate_with_argtypes
				{

// C: 					AlterExtensionContentsStmt *n = makeNode(AlterExtensionContentsStmt);

// C: 					n->extname = $3;
// C: 					n->action = $4;
// C: 					n->objtype = OBJECT_AGGREGATE;
// C: 					n->object = (Node *) $6;
// C: 					$$ = (Node *) n;


match crate::dialect::pg::actions::alter_extension_contents_node(&mut yyframe, 3, 4, ast::ObjectType::Aggregate, 6)
{
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| ALTER EXTENSION name add_drop CAST '(' Typename AS Typename ')'
				{

// C: 					AlterExtensionContentsStmt *n = makeNode(AlterExtensionContentsStmt);

// C: 					n->extname = $3;
// C: 					n->action = $4;
// C: 					n->objtype = OBJECT_CAST;
// C: 					n->object = (Node *) list_make2($7, $9);
// C: 					$$ = (Node *) n;


match crate::dialect::pg::actions::alter_extension_contents_cast(&mut yyframe, 3, 4, 7, 9)
{
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| ALTER EXTENSION name add_drop DOMAIN_P Typename
				{

// C: 					AlterExtensionContentsStmt *n = makeNode(AlterExtensionContentsStmt);

// C: 					n->extname = $3;
// C: 					n->action = $4;
// C: 					n->objtype = OBJECT_DOMAIN;
// C: 					n->object = (Node *) $6;
// C: 					$$ = (Node *) n;


match crate::dialect::pg::actions::alter_extension_contents_typnam(&mut yyframe, 3, 4, ast::ObjectType::Domain, 6)
{
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| ALTER EXTENSION name add_drop FUNCTION function_with_argtypes
				{

// C: 					AlterExtensionContentsStmt *n = makeNode(AlterExtensionContentsStmt);

// C: 					n->extname = $3;
// C: 					n->action = $4;
// C: 					n->objtype = OBJECT_FUNCTION;
// C: 					n->object = (Node *) $6;
// C: 					$$ = (Node *) n;


match crate::dialect::pg::actions::alter_extension_contents_node(&mut yyframe, 3, 4, ast::ObjectType::Function, 6)
{
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| ALTER EXTENSION name add_drop OPERATOR operator_with_argtypes
				{

// C: 					AlterExtensionContentsStmt *n = makeNode(AlterExtensionContentsStmt);

// C: 					n->extname = $3;
// C: 					n->action = $4;
// C: 					n->objtype = OBJECT_OPERATOR;
// C: 					n->object = (Node *) $6;
// C: 					$$ = (Node *) n;


match crate::dialect::pg::actions::alter_extension_contents_node(&mut yyframe, 3, 4, ast::ObjectType::Operator, 6)
{
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| ALTER EXTENSION name add_drop OPERATOR CLASS any_name USING name
				{

// C: 					AlterExtensionContentsStmt *n = makeNode(AlterExtensionContentsStmt);

// C: 					n->extname = $3;
// C: 					n->action = $4;
// C: 					n->objtype = OBJECT_OPCLASS;
// C: 					n->object = (Node *) lcons(makeString($9), $7);
// C: 					$$ = (Node *) n;


match crate::dialect::pg::actions::alter_extension_contents_am_list(&mut yyframe, 3, 4, ast::ObjectType::OpClass, 7, 9)
{
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| ALTER EXTENSION name add_drop OPERATOR FAMILY any_name USING name
				{

// C: 					AlterExtensionContentsStmt *n = makeNode(AlterExtensionContentsStmt);

// C: 					n->extname = $3;
// C: 					n->action = $4;
// C: 					n->objtype = OBJECT_OPFAMILY;
// C: 					n->object = (Node *) lcons(makeString($9), $7);
// C: 					$$ = (Node *) n;


match crate::dialect::pg::actions::alter_extension_contents_am_list(&mut yyframe, 3, 4, ast::ObjectType::OpFamily, 7, 9)
{
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| ALTER EXTENSION name add_drop PROCEDURE function_with_argtypes
				{

// C: 					AlterExtensionContentsStmt *n = makeNode(AlterExtensionContentsStmt);

// C: 					n->extname = $3;
// C: 					n->action = $4;
// C: 					n->objtype = OBJECT_PROCEDURE;
// C: 					n->object = (Node *) $6;
// C: 					$$ = (Node *) n;


match crate::dialect::pg::actions::alter_extension_contents_node(&mut yyframe, 3, 4, ast::ObjectType::Procedure, 6)
{
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| ALTER EXTENSION name add_drop ROUTINE function_with_argtypes
				{

// C: 					AlterExtensionContentsStmt *n = makeNode(AlterExtensionContentsStmt);

// C: 					n->extname = $3;
// C: 					n->action = $4;
// C: 					n->objtype = OBJECT_ROUTINE;
// C: 					n->object = (Node *) $6;
// C: 					$$ = (Node *) n;


match crate::dialect::pg::actions::alter_extension_contents_node(&mut yyframe, 3, 4, ast::ObjectType::Routine, 6)
{
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| ALTER EXTENSION name add_drop TRANSFORM FOR Typename LANGUAGE name
				{

// C: 					AlterExtensionContentsStmt *n = makeNode(AlterExtensionContentsStmt);

// C: 					n->extname = $3;
// C: 					n->action = $4;
// C: 					n->objtype = OBJECT_TRANSFORM;
// C: 					n->object = (Node *) list_make2($7, makeString($9));
// C: 					$$ = (Node *) n;


match crate::dialect::pg::actions::alter_extension_contents_transform(&mut yyframe, 3, 4, 7, 9)
{
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| ALTER EXTENSION name add_drop TYPE_P Typename
				{

// C: 					AlterExtensionContentsStmt *n = makeNode(AlterExtensionContentsStmt);

// C: 					n->extname = $3;
// C: 					n->action = $4;
// C: 					n->objtype = OBJECT_TYPE;
// C: 					n->object = (Node *) $6;
// C: 					$$ = (Node *) n;


match crate::dialect::pg::actions::alter_extension_contents_typnam(&mut yyframe, 3, 4, ast::ObjectType::Type, 6)
{
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
		;

/*****************************************************************************
 *
 *		QUERY:
 *             CREATE FOREIGN DATA WRAPPER name options
 *
 *****************************************************************************/

CreateFdwStmt: CREATE FOREIGN DATA_P WRAPPER name opt_fdw_options create_generic_options
				{

// C: 					CreateFdwStmt *n = makeNode(CreateFdwStmt);

// C: 					n->fdwname = $5;
// C: 					n->func_options = $6;
// C: 					n->options = $7;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_fdw(&mut yyframe, 5, 6, 7);
}
		;

fdw_option:
			HANDLER handler_name				{
// C:  $$ = makeDefElem("handler", (Node *) $2, @1);
$$ = crate::dialect::pg::actions::fdw_option(&mut yyframe, "handler", Some(2), (@1).first as i32);
}
			| NO HANDLER						{
// C:  $$ = makeDefElem("handler", NULL, @1);
$$ = crate::dialect::pg::actions::fdw_option(&mut yyframe, "handler", None, (@1).first as i32);
}
			| VALIDATOR handler_name			{
// C:  $$ = makeDefElem("validator", (Node *) $2, @1);
$$ = crate::dialect::pg::actions::fdw_option(&mut yyframe, "validator", Some(2), (@1).first as i32);
}
			| NO VALIDATOR						{
// C:  $$ = makeDefElem("validator", NULL, @1);
$$ = crate::dialect::pg::actions::fdw_option(&mut yyframe, "validator", None, (@1).first as i32);
}
		;

fdw_options:
			fdw_option							{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| fdw_options fdw_option			{
// C:  $$ = lappend($1, $2);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
		;

opt_fdw_options:
			fdw_options							{
// C:  $$ = $1;
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 1);
}
			| /*EMPTY*/							{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

/*****************************************************************************
 *
 *		QUERY :
 *				ALTER FOREIGN DATA WRAPPER name options
 *
 ****************************************************************************/

AlterFdwStmt: ALTER FOREIGN DATA_P WRAPPER name opt_fdw_options alter_generic_options
				{

// C: 					AlterFdwStmt *n = makeNode(AlterFdwStmt);

// C: 					n->fdwname = $5;
// C: 					n->func_options = $6;
// C: 					n->options = $7;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_fdw(&mut yyframe, 5, 6, Some(7));
}
			| ALTER FOREIGN DATA_P WRAPPER name fdw_options
				{

// C: 					AlterFdwStmt *n = makeNode(AlterFdwStmt);

// C: 					n->fdwname = $5;
// C: 					n->func_options = $6;
// C: 					n->options = NIL;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_fdw(&mut yyframe, 5, 6, None);
}
		;

/* Options definition for CREATE FDW, SERVER and USER MAPPING */
create_generic_options:
			OPTIONS '(' generic_option_list ')'			{
// C:  $$ = $3;
/* 第二十九片起直译（FDW/SERVER/USER MAPPING/IMPORT FOREIGN SCHEMA
 * 的 OPTIONS 选项族；AST 镜像无条件）。 */
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 3);
}
			| /*EMPTY*/									{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

generic_option_list:
			generic_option_elem
				{

// C: 					$$ = list_make1($1);

$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| generic_option_list ',' generic_option_elem
				{

// C: 					$$ = lappend($1, $3);

$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

/* Options definition for ALTER FDW, SERVER and USER MAPPING */
alter_generic_options:
			OPTIONS	'(' alter_generic_option_list ')'		{
// C:  $$ = $3;
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 3);
}
		;

alter_generic_option_list:
			alter_generic_option_elem
				{

// C: 					$$ = list_make1($1);

$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| alter_generic_option_list ',' alter_generic_option_elem
				{

// C: 					$$ = lappend($1, $3);

$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

alter_generic_option_elem:
			generic_option_elem
				{

// C: 					$$ = $1;

$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 1);
}
			| SET generic_option_elem
				{

// C: 					$$ = $2;
// C: 					$$->defaction = DEFELEM_SET;

$$ = crate::dialect::pg::actions::generic_option_action(&mut yyframe, 2, ast::DefElemAction::Set);
}
			| ADD_P generic_option_elem
				{

// C: 					$$ = $2;
// C: 					$$->defaction = DEFELEM_ADD;

$$ = crate::dialect::pg::actions::generic_option_action(&mut yyframe, 2, ast::DefElemAction::Add);
}
			| DROP generic_option_name
				{

// C: 					$$ = makeDefElemExtended(NULL, $2, NULL, DEFELEM_DROP, @2);

$$ = crate::dialect::pg::actions::generic_option_drop(&mut yyframe, 2, (@2).first as i32);
}
		;

generic_option_elem:
			generic_option_name generic_option_arg
				{

// C: 					$$ = makeDefElem($1, $2, @1);

$$ = crate::dialect::pg::actions::generic_option_elem(&mut yyframe, 1, 2, (@1).first as i32);
}
		;

generic_option_name:
				ColLabel			{
// C:  $$ = $1;
$$ = $1;
}
		;

/* We could use def_arg here, but the spec only requires string literals */
generic_option_arg:
				Sconst				{
// C:  $$ = (Node *) makeString($1);
$$ = ast::Node::String($1);
}
		;

/*****************************************************************************
 *
 *		QUERY:
 *             CREATE SERVER name [TYPE] [VERSION] [OPTIONS]
 *
 *****************************************************************************/

CreateForeignServerStmt: CREATE SERVER name opt_type opt_foreign_server_version
						 FOREIGN DATA_P WRAPPER name create_generic_options
				{

// C: 					CreateForeignServerStmt *n = makeNode(CreateForeignServerStmt);

// C: 					n->servername = $3;
// C: 					n->servertype = $4;
// C: 					n->version = $5;
// C: 					n->fdwname = $9;
// C: 					n->options = $10;
// C: 					n->if_not_exists = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_server(&mut yyframe, 3, 4, 5, 9, 10, false);
}
				| CREATE SERVER IF_P NOT EXISTS name opt_type opt_foreign_server_version
						 FOREIGN DATA_P WRAPPER name create_generic_options
				{

// C: 					CreateForeignServerStmt *n = makeNode(CreateForeignServerStmt);

// C: 					n->servername = $6;
// C: 					n->servertype = $7;
// C: 					n->version = $8;
// C: 					n->fdwname = $12;
// C: 					n->options = $13;
// C: 					n->if_not_exists = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_server(&mut yyframe, 6, 7, 8, 12, 13, true);
}
		;

/* 第二十九片：<str> 空串占位承载上游 NULL（与 cluster_index_specification
 * 空形态同一口径），create_server 辅助内归一 Option::None。 */
opt_type:
			TYPE_P Sconst			{
// C:  $$ = $2;
$$ = $2;
}
			| /*EMPTY*/				{
// C:  $$ = NULL;
$$ = String::new();
}
		;


foreign_server_version:
			VERSION_P Sconst		{
// C:  $$ = $2;
$$ = $2;
}
		|	VERSION_P NULL_P		{
// C:  $$ = NULL;
$$ = String::new();
}
		;

opt_foreign_server_version:
			foreign_server_version	{
// C:  $$ = $1;
$$ = crate::dialect::pg::actions::take_str(&mut yyframe, 1);
}
			| /*EMPTY*/				{
// C:  $$ = NULL;
$$ = String::new();
}
		;

/*****************************************************************************
 *
 *		QUERY :
 *				ALTER SERVER name [VERSION] [OPTIONS]
 *
 ****************************************************************************/

AlterForeignServerStmt: ALTER SERVER name foreign_server_version alter_generic_options
				{

// C: 					AlterForeignServerStmt *n = makeNode(AlterForeignServerStmt);

// C: 					n->servername = $3;
// C: 					n->version = $4;
// C: 					n->options = $5;
// C: 					n->has_version = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_server(&mut yyframe, 3, Some(4), Some(5), true);
}
			| ALTER SERVER name foreign_server_version
				{

// C: 					AlterForeignServerStmt *n = makeNode(AlterForeignServerStmt);

// C: 					n->servername = $3;
// C: 					n->version = $4;
// C: 					n->has_version = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_server(&mut yyframe, 3, Some(4), None, true);
}
			| ALTER SERVER name alter_generic_options
				{

// C: 					AlterForeignServerStmt *n = makeNode(AlterForeignServerStmt);

// C: 					n->servername = $3;
// C: 					n->options = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_server(&mut yyframe, 3, None, Some(4), false);
}
		;

/*****************************************************************************
 *
 *		QUERY:
 *             CREATE FOREIGN TABLE relname (...) SERVER name (...)
 *
 *****************************************************************************/

CreateForeignTableStmt:
		CREATE FOREIGN TABLE qualified_name
			'(' OptTableElementList ')'
			OptInherit SERVER name create_generic_options
				{

// C: 					CreateForeignTableStmt *n = makeNode(CreateForeignTableStmt);

// C: 					$4->relpersistence = RELPERSISTENCE_PERMANENT;
// C: 					n->base.relation = $4;
// C: 					n->base.tableElts = $6;
// C: 					n->base.inhRelations = $8;
// C: 					n->base.ofTypename = NULL;
// C: 					n->base.constraints = NIL;
// C: 					n->base.options = NIL;
// C: 					n->base.oncommit = ONCOMMIT_NOOP;
// C: 					n->base.tablespacename = NULL;
// C: 					n->base.if_not_exists = false;
// C: 					/* FDW-specific data */
// C: 					n->servername = $10;
// C: 					n->options = $11;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_foreign_table(&mut yyframe, 4, 6, 8, 10, 11, false);
}
		| CREATE FOREIGN TABLE IF_P NOT EXISTS qualified_name
			'(' OptTableElementList ')'
			OptInherit SERVER name create_generic_options
				{

// C: 					CreateForeignTableStmt *n = makeNode(CreateForeignTableStmt);

// C: 					$7->relpersistence = RELPERSISTENCE_PERMANENT;
// C: 					n->base.relation = $7;
// C: 					n->base.tableElts = $9;
// C: 					n->base.inhRelations = $11;
// C: 					n->base.ofTypename = NULL;
// C: 					n->base.constraints = NIL;
// C: 					n->base.options = NIL;
// C: 					n->base.oncommit = ONCOMMIT_NOOP;
// C: 					n->base.tablespacename = NULL;
// C: 					n->base.if_not_exists = true;
// C: 					/* FDW-specific data */
// C: 					n->servername = $13;
// C: 					n->options = $14;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_foreign_table(&mut yyframe, 7, 9, 11, 13, 14, true);
}
		| CREATE FOREIGN TABLE qualified_name
			PARTITION OF qualified_name OptTypedTableElementList PartitionBoundSpec
			SERVER name create_generic_options
				{

// C: 					CreateForeignTableStmt *n = makeNode(CreateForeignTableStmt);

// C: 					$4->relpersistence = RELPERSISTENCE_PERMANENT;
// C: 					n->base.relation = $4;
// C: 					n->base.inhRelations = list_make1($7);
// C: 					n->base.tableElts = $8;
// C: 					n->base.partbound = $9;
// C: 					n->base.ofTypename = NULL;
// C: 					n->base.constraints = NIL;
// C: 					n->base.options = NIL;
// C: 					n->base.oncommit = ONCOMMIT_NOOP;
// C: 					n->base.tablespacename = NULL;
// C: 					n->base.if_not_exists = false;
// C: 					/* FDW-specific data */
// C: 					n->servername = $11;
// C: 					n->options = $12;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_foreign_table_partition_of(&mut yyframe, 4, 7, 8, 9, 11, 12, false);
}
		| CREATE FOREIGN TABLE IF_P NOT EXISTS qualified_name
			PARTITION OF qualified_name OptTypedTableElementList PartitionBoundSpec
			SERVER name create_generic_options
				{

// C: 					CreateForeignTableStmt *n = makeNode(CreateForeignTableStmt);

// C: 					$7->relpersistence = RELPERSISTENCE_PERMANENT;
// C: 					n->base.relation = $7;
// C: 					n->base.inhRelations = list_make1($10);
// C: 					n->base.tableElts = $11;
// C: 					n->base.partbound = $12;
// C: 					n->base.ofTypename = NULL;
// C: 					n->base.constraints = NIL;
// C: 					n->base.options = NIL;
// C: 					n->base.oncommit = ONCOMMIT_NOOP;
// C: 					n->base.tablespacename = NULL;
// C: 					n->base.if_not_exists = true;
// C: 					/* FDW-specific data */
// C: 					n->servername = $14;
// C: 					n->options = $15;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_foreign_table_partition_of(&mut yyframe, 7, 10, 11, 12, 14, 15, true);
}
		;

/*****************************************************************************
 *
 *		QUERY:
 *				IMPORT FOREIGN SCHEMA remote_schema
 *				[ { LIMIT TO | EXCEPT } ( table_list ) ]
 *				FROM SERVER server_name INTO local_schema [ OPTIONS (...) ]
 *
 ****************************************************************************/

ImportForeignSchemaStmt:
		IMPORT_P FOREIGN SCHEMA name import_qualification
		  FROM SERVER name INTO name create_generic_options
			{

// C: 				ImportForeignSchemaStmt *n = makeNode(ImportForeignSchemaStmt);

// C: 				n->server_name = $8;
// C: 				n->remote_schema = $4;
// C: 				n->local_schema = $10;
// C: 				n->list_type = $5->type;
// C: 				n->table_list = $5->table_names;
// C: 				n->options = $11;
// C: 				$$ = (Node *) n;

$$ = crate::dialect::pg::actions::import_foreign_schema(&mut yyframe, 4, 5, 8, 10, 11);
}
		;

/* 第二十九片：FDW_IMPORT_SCHEMA_* 判别值经既有 <ival> 通道（D-42 口径）。 */
import_qualification_type:
		LIMIT TO				{
// C:  $$ = FDW_IMPORT_SCHEMA_LIMIT_TO;
$$ = ast::ImportForeignSchemaType::LimitTo.code();
}
		| EXCEPT				{
// C:  $$ = FDW_IMPORT_SCHEMA_EXCEPT;
$$ = ast::ImportForeignSchemaType::Except.code();
}
		;

import_qualification:
		import_qualification_type '(' relation_expr_list ')'
			{

// C: 				ImportQual *n = (ImportQual *) palloc(sizeof(ImportQual));

// C: 				n->type = $1;
// C: 				n->table_names = $3;
// C: 				$$ = n;

let iq_type: i64 = $1;
$$ = crate::dialect::pg::actions::import_qual(&mut yyframe, iq_type, Some(3));
}
		| /*EMPTY*/
			{

// C: 				ImportQual *n = (ImportQual *) palloc(sizeof(ImportQual));
// C: 				n->type = FDW_IMPORT_SCHEMA_ALL;
// C: 				n->table_names = NIL;
// C: 				$$ = n;

$$ = crate::dialect::pg::actions::import_qual(&mut yyframe, ast::ImportForeignSchemaType::All.code(), None);
}
		;

/*****************************************************************************
 *
 *		QUERY:
 *             CREATE USER MAPPING FOR auth_ident SERVER name [OPTIONS]
 *
 *****************************************************************************/

CreateUserMappingStmt: CREATE USER MAPPING FOR auth_ident SERVER name create_generic_options
				{

// C: 					CreateUserMappingStmt *n = makeNode(CreateUserMappingStmt);

// C: 					n->user = $5;
// C: 					n->servername = $7;
// C: 					n->options = $8;
// C: 					n->if_not_exists = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_user_mapping(&mut yyframe, 5, 7, 8, false);
}
				| CREATE USER MAPPING IF_P NOT EXISTS FOR auth_ident SERVER name create_generic_options
				{

// C: 					CreateUserMappingStmt *n = makeNode(CreateUserMappingStmt);

// C: 					n->user = $8;
// C: 					n->servername = $10;
// C: 					n->options = $11;
// C: 					n->if_not_exists = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_user_mapping(&mut yyframe, 8, 10, 11, true);
}
		;

/* User mapping authorization identifier */
auth_ident: RoleSpec			{
// C:  $$ = $1;
$$ = $1;
}
			| USER				{
// C:  $$ = makeRoleSpec(ROLESPEC_CURRENT_USER, @1);
$$ = crate::dialect::pg::actions::role_spec(ast::RoleSpecType::CurrentUser, @1.first as i32);
}
		;

/*****************************************************************************
 *
 *		QUERY :
 *				DROP USER MAPPING FOR auth_ident SERVER name
 *
 * XXX you'd think this should have a CASCADE/RESTRICT option, even if it's
 * only pro forma; but the SQL standard doesn't show one.
 ****************************************************************************/

DropUserMappingStmt: DROP USER MAPPING FOR auth_ident SERVER name
				{

// C: 					DropUserMappingStmt *n = makeNode(DropUserMappingStmt);

// C: 					n->user = $5;
// C: 					n->servername = $7;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_user_mapping(&mut yyframe, 5, 7, false);
}
				|  DROP USER MAPPING IF_P EXISTS FOR auth_ident SERVER name
				{

// C: 					DropUserMappingStmt *n = makeNode(DropUserMappingStmt);

// C: 					n->user = $7;
// C: 					n->servername = $9;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_user_mapping(&mut yyframe, 7, 9, true);
}
		;

/*****************************************************************************
 *
 *		QUERY :
 *				ALTER USER MAPPING FOR auth_ident SERVER name OPTIONS
 *
 ****************************************************************************/

AlterUserMappingStmt: ALTER USER MAPPING FOR auth_ident SERVER name alter_generic_options
				{

// C: 					AlterUserMappingStmt *n = makeNode(AlterUserMappingStmt);

// C: 					n->user = $5;
// C: 					n->servername = $7;
// C: 					n->options = $8;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_user_mapping(&mut yyframe, 5, 7, 8);
}
		;

/*****************************************************************************
 *
 *		QUERIES:
 *				CREATE POLICY name ON table
 *					[AS { PERMISSIVE | RESTRICTIVE } ]
 *					[FOR { SELECT | INSERT | UPDATE | DELETE } ]
 *					[TO role, ...]
 *					[USING (qual)] [WITH CHECK (with check qual)]
 *				ALTER POLICY name ON table [TO role, ...]
 *					[USING (qual)] [WITH CHECK (with check qual)]
 *
 *****************************************************************************/

CreatePolicyStmt:
			CREATE POLICY name ON qualified_name RowSecurityDefaultPermissive
				RowSecurityDefaultForCmd RowSecurityDefaultToRole
				RowSecurityOptionalExpr RowSecurityOptionalWithCheck
				{
$$ = crate::dialect::pg::actions::create_policy(&mut yyframe, 3, 5, 6, 7, 8, 9, 10);
}
		;

AlterPolicyStmt:
			ALTER POLICY name ON qualified_name RowSecurityOptionalToRole
				RowSecurityOptionalExpr RowSecurityOptionalWithCheck
				{
$$ = crate::dialect::pg::actions::alter_policy(&mut yyframe, 3, 5, 6, 7, 8);
}
		;

RowSecurityOptionalExpr:
			USING '(' a_expr ')'	{
$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 3);
}
			| /* EMPTY */			{
$$ = ast::Node::Empty;
}
		;

RowSecurityOptionalWithCheck:
			WITH CHECK '(' a_expr ')'		{
$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 4);
}
			| /* EMPTY */					{
$$ = ast::Node::Empty;
}
		;

RowSecurityDefaultToRole:
			TO role_list			{
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 2);
}
			| /* EMPTY */			{
$$ = vec![crate::dialect::pg::actions::role_spec(ast::RoleSpecType::Public, -1)];
}
		;

RowSecurityOptionalToRole:
			TO role_list			{
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 2);
}
			| /* EMPTY */			{
$$ = Vec::new();
}
		;

RowSecurityDefaultPermissive:
			AS IDENT
				{
$$ = match crate::dialect::pg::actions::row_security_permissive(&mut yyframe, 2) {
    Ok(v) => v,
    Err(msg) => {
        // unrecognized row security option：上游同文案（errmsg + hint
        // "Only PERMISSIVE or RESTRICTIVE policies are supported currently."，
        // 本镜像不落 hint，与保留拒绝口径一致）。
        yyerror(&yyflocs[(2) - 1], &msg);
        YYERROR();
        true
    }
};
}
			| /* EMPTY */			{
$$ = true;
}
		;

RowSecurityDefaultForCmd:
			FOR row_security_cmd	{
$$ = crate::dialect::pg::actions::take_str(&mut yyframe, 2);
}
			| /* EMPTY */			{
$$ = "all".to_string();
}
		;

row_security_cmd:
			ALL				{
$$ = "all".to_string();
}
		|	SELECT			{
$$ = "select".to_string();
}
		|	INSERT			{
$$ = "insert".to_string();
}
		|	UPDATE			{
$$ = "update".to_string();
}
		|	DELETE_P		{
$$ = "delete".to_string();
}
		;

/*****************************************************************************
 *
 *		QUERY:
 *             CREATE ACCESS METHOD name HANDLER handler_name
 *
 *****************************************************************************/

CreateAmStmt: CREATE ACCESS METHOD name TYPE_P am_type HANDLER handler_name
				{

// C: 					CreateAmStmt *n = makeNode(CreateAmStmt);

// C: 					n->amname = $4;
// C: 					n->handler_name = $8;
// C: 					n->amtype = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_am(&mut yyframe, 4, 6, 8);
}
		;

am_type:
			INDEX			{
// C:  $$ = AMTYPE_INDEX;
// %type <chr> 改指既有 <ival> 通道（上游 'i'/'t' 字符码，D-42 口径）。
$$ = ast::AmType::Index.code();
}
		|	TABLE			{
// C:  $$ = AMTYPE_TABLE;
$$ = ast::AmType::Table.code();
}
		;

/*****************************************************************************
 *
 *		QUERIES :
 *				CREATE TRIGGER ...
 *
 *****************************************************************************/

CreateTrigStmt:
			CREATE opt_or_replace TRIGGER name TriggerActionTime TriggerEvents ON
			qualified_name TriggerReferencing TriggerForSpec TriggerWhen
			EXECUTE FUNCTION_or_PROCEDURE func_name '(' TriggerFuncArgs ')'
				{

// C: 					CreateTrigStmt *n = makeNode(CreateTrigStmt);

// C: 					n->replace = $2;
// C: 					n->isconstraint = false;
// C: 					n->trigname = $4;
// C: 					n->relation = $8;
// C: 					n->funcname = $14;
// C: 					n->args = $16;
// C: 					n->row = $10;
// C: 					n->timing = $5;
// C: 					n->events = intVal(linitial($6));
// C: 					n->columns = (List *) lsecond($6);
// C: 					n->whenClause = $11;
// C: 					n->transitionRels = $9;
// C: 					n->deferrable = false;
// C: 					n->initdeferred = false;
// C: 					n->constrrel = NULL;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_trigger(&mut yyframe, 2, 4, 5, 6, 8, 9, 10, 11, 14, 16);
}
		  | CREATE opt_or_replace CONSTRAINT TRIGGER name AFTER TriggerEvents ON
			qualified_name OptConstrFromTable ConstraintAttributeSpec
			FOR EACH ROW TriggerWhen
			EXECUTE FUNCTION_or_PROCEDURE func_name '(' TriggerFuncArgs ')'
				{

// C: 					CreateTrigStmt *n = makeNode(CreateTrigStmt);

// C: 					n->replace = $2;
// C: 					if (n->replace) /* not supported, see CreateTrigger */
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_FEATURE_NOT_SUPPORTED),
// C: 								 errmsg("CREATE OR REPLACE CONSTRAINT TRIGGER is not supported")));
// C: 					n->isconstraint = true;
// C: 					n->trigname = $5;
// C: 					n->relation = $9;
// C: 					n->funcname = $18;
// C: 					n->args = $20;
// C: 					n->row = true;
// C: 					n->timing = TRIGGER_TYPE_AFTER;
// C: 					n->events = intVal(linitial($7));
// C: 					n->columns = (List *) lsecond($7);
// C: 					n->whenClause = $15;
// C: 					n->transitionRels = NIL;
// C: 					processCASbits($11, @11, "TRIGGER",
// C: 								   &n->deferrable, &n->initdeferred, NULL,
// C: 								   NULL, yyscanner);
// C: 					n->constrrel = $10;
// C: 					$$ = (Node *) n;

match crate::dialect::pg::actions::create_constraint_trigger(&mut yyframe, 2, 5, 7, 9, 10, 11, 15, 18, 20) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(11) - 1], &msg);
        YYERROR();
    }
}
}
		;

TriggerActionTime:
			BEFORE								{
// C:  $$ = TRIGGER_TYPE_BEFORE;
$$ = ast::TRIGGER_TYPE_BEFORE as i64;
}
			| AFTER								{
// C:  $$ = TRIGGER_TYPE_AFTER;
$$ = ast::TRIGGER_TYPE_AFTER as i64;
}
			| INSTEAD OF						{
// C:  $$ = TRIGGER_TYPE_INSTEAD;
$$ = ast::TRIGGER_TYPE_INSTEAD as i64;
}
		;

TriggerEvents:
			TriggerOneEvent
				{
// C:  $$ = $1;
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 1);
}
			| TriggerEvents OR TriggerOneEvent
				{

// C: 					int			events1 = intVal(linitial($1));
// C: 					int			events2 = intVal(linitial($3));
// C: 					List	   *columns1 = (List *) lsecond($1);
// C: 					List	   *columns2 = (List *) lsecond($3);

// C: 					if (events1 & events2)
// C: 						parser_yyerror("duplicate trigger events specified");
// C: 					/*
// C: 					 * concat'ing the columns lists loses information about
// C: 					 * which columns went with which event, but so long as
// C: 					 * only UPDATE carries columns and we disallow multiple
// C: 					 * UPDATE items, it doesn't matter.  Command execution
// C: 					 * should just ignore the columns for non-UPDATE events.
// C: 					 */
// C: 					$$ = list_make2(makeInteger(events1 | events2),
// C: 									list_concat(columns1, columns2));

match crate::dialect::pg::actions::trigger_events_or(&mut yyframe, 1, 3) {
    Ok(list) => $$ = list,
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], &msg);
        YYERROR();
    }
}
}
		;

TriggerOneEvent:
			INSERT
				{
// C:  $$ = list_make2(makeInteger(TRIGGER_TYPE_INSERT), NIL);
$$ = crate::dialect::pg::actions::trigger_one_event(&mut yyframe, ast::TRIGGER_TYPE_INSERT, None);
}
			| DELETE_P
				{
// C:  $$ = list_make2(makeInteger(TRIGGER_TYPE_DELETE), NIL);
$$ = crate::dialect::pg::actions::trigger_one_event(&mut yyframe, ast::TRIGGER_TYPE_DELETE, None);
}
			| UPDATE
				{
// C:  $$ = list_make2(makeInteger(TRIGGER_TYPE_UPDATE), NIL);
$$ = crate::dialect::pg::actions::trigger_one_event(&mut yyframe, ast::TRIGGER_TYPE_UPDATE, None);
}
			| UPDATE OF columnList
				{
// C:  $$ = list_make2(makeInteger(TRIGGER_TYPE_UPDATE), $3);
$$ = crate::dialect::pg::actions::trigger_one_event(&mut yyframe, ast::TRIGGER_TYPE_UPDATE, Some(3));
}
			| TRUNCATE
				{
// C:  $$ = list_make2(makeInteger(TRIGGER_TYPE_TRUNCATE), NIL);
$$ = crate::dialect::pg::actions::trigger_one_event(&mut yyframe, ast::TRIGGER_TYPE_TRUNCATE, None);
}
		;

TriggerReferencing:
			REFERENCING TriggerTransitions			{
// C:  $$ = $2;
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 2);
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

TriggerTransitions:
			TriggerTransition						{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| TriggerTransitions TriggerTransition	{
// C:  $$ = lappend($1, $2);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
		;

TriggerTransition:
			TransitionOldOrNew TransitionRowOrTable opt_as TransitionRelName
				{

// C: 					TriggerTransition *n = makeNode(TriggerTransition);

// C: 					n->name = $4;
// C: 					n->isNew = $1;
// C: 					n->isTable = $2;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::trigger_transition(&mut yyframe, 1, 2, 4);
}
		;

TransitionOldOrNew:
			NEW										{
// C:  $$ = true;
$$ = true;
}
			| OLD									{
// C:  $$ = false;
$$ = false;
}
		;

TransitionRowOrTable:
			TABLE									{
// C:  $$ = true;
$$ = true;
}
			/*
			 * According to the standard, lack of a keyword here implies ROW.
			 * Support for that would require prohibiting ROW entirely here,
			 * reserving the keyword ROW, and/or requiring AS (instead of
			 * allowing it to be optional, as the standard specifies) as the
			 * next token.  Requiring ROW seems cleanest and easiest to
			 * explain.
			 */
			| ROW									{
// C:  $$ = false;
$$ = false;
}
		;

TransitionRelName:
			ColId									{
// C:  $$ = $1;
$$ = crate::dialect::pg::actions::take_str(&mut yyframe, 1);
}
		;

TriggerForSpec:
			FOR TriggerForOptEach TriggerForType
				{

// C: 					$$ = $3;

$$ = crate::dialect::pg::actions::take_bool(&mut yyframe, 3);
}
			| /* EMPTY */
				{

// C: 					/*
// C: 					 * If ROW/STATEMENT not specified, default to
// C: 					 * STATEMENT, per SQL
// C: 					 */
// C: 					$$ = false;

$$ = false;
}
		;

TriggerForOptEach:
			EACH
			| /*EMPTY*/
		;

TriggerForType:
			ROW										{
// C:  $$ = true;
$$ = true;
}
			| STATEMENT								{
// C:  $$ = false;
$$ = false;
}
		;

TriggerWhen:
			WHEN '(' a_expr ')'						{
// C:  $$ = $3;
$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 3);
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

FUNCTION_or_PROCEDURE:
			FUNCTION
		|	PROCEDURE
		;

TriggerFuncArgs:
			TriggerFuncArg							{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| TriggerFuncArgs ',' TriggerFuncArg	{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

TriggerFuncArg:
			Iconst
				{

// C: 					$$ = (Node *) makeString(psprintf("%d", $1));

$$ = crate::dialect::pg::actions::trigger_func_arg_int(&mut yyframe, 1);
}
			| FCONST								{
// C:  $$ = (Node *) makeString($1);
$$ = ast::Node::String(crate::dialect::pg::actions::take_str(&mut yyframe, 1));
}
			| Sconst								{
// C:  $$ = (Node *) makeString($1);
$$ = ast::Node::String(crate::dialect::pg::actions::take_str(&mut yyframe, 1));
}
			| ColLabel								{
// C:  $$ = (Node *) makeString($1);
$$ = ast::Node::String(crate::dialect::pg::actions::take_str(&mut yyframe, 1));
}
		;

OptConstrFromTable:
			FROM qualified_name						{
// C:  $$ = $2;
$$ = crate::dialect::pg::actions::take_range(&mut yyframe, 2);
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
// <range> 通道无 Option：堆上零值（relname 空）= 上游 NULL 哨兵（片 29.5）。
$$ = Box::new(ast::RangeVar::default());
}
		;

ConstraintAttributeSpec:
			/*EMPTY*/
				{
// C:  $$ = 0;
$$ = 0;
}
			| ConstraintAttributeSpec ConstraintAttributeElem
				{

// C: 					/*
// C: 					 * We must complain about conflicting options.
// C: 					 * We could, but choose not to, complain about redundant
// C: 					 * options (ie, where $2's bit is already set in $1).
// C: 					 */
// C: 					int		newspec = $1 | $2;

// C: 					/* special message for this case */
// C: 					if ((newspec & (CAS_NOT_DEFERRABLE | CAS_INITIALLY_DEFERRED)) == (CAS_NOT_DEFERRABLE | CAS_INITIALLY_DEFERRED))
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_SYNTAX_ERROR),
// C: 								 errmsg("constraint declared INITIALLY DEFERRED must be DEFERRABLE"),
// C: 								 parser_errposition(@2)));
// C: 					/* generic message for other conflicts */
// C: 					if ((newspec & (CAS_NOT_DEFERRABLE | CAS_DEFERRABLE)) == (CAS_NOT_DEFERRABLE | CAS_DEFERRABLE) ||
// C: 						(newspec & (CAS_INITIALLY_IMMEDIATE | CAS_INITIALLY_DEFERRED)) == (CAS_INITIALLY_IMMEDIATE | CAS_INITIALLY_DEFERRED))
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_SYNTAX_ERROR),
// C: 								 errmsg("conflicting constraint properties"),
// C: 								 parser_errposition(@2)));
// C: 					$$ = newspec;
let spec: i64 = $1;
let elem: i64 = $2;
let newspec: i64 = spec | elem;
if (newspec & (ast::CAS_NOT_DEFERRABLE | ast::CAS_INITIALLY_DEFERRED))
    == (ast::CAS_NOT_DEFERRABLE | ast::CAS_INITIALLY_DEFERRED)
{
    yyerror(&yyflocs[(2) - 1], "constraint declared INITIALLY DEFERRED must be DEFERRABLE");
    YYERROR();
}
if (newspec & (ast::CAS_NOT_DEFERRABLE | ast::CAS_DEFERRABLE))
    == (ast::CAS_NOT_DEFERRABLE | ast::CAS_DEFERRABLE)
    || (newspec & (ast::CAS_INITIALLY_IMMEDIATE | ast::CAS_INITIALLY_DEFERRED))
        == (ast::CAS_INITIALLY_IMMEDIATE | ast::CAS_INITIALLY_DEFERRED)
{
    yyerror(&yyflocs[(2) - 1], "conflicting constraint properties");
    YYERROR();
}
// 第二十一片起 NOT VALID / NO INHERIT 位透传，由消费臂按上游
// processCASbits 逐形态处理（CHECK/FK NOT VALID、CHECK 列级 NO INHERIT）。
$$ = newspec;
}
		;

ConstraintAttributeElem:
			NOT DEFERRABLE					{
// C:  $$ = CAS_NOT_DEFERRABLE;
$$ = ast::CAS_NOT_DEFERRABLE;
}
			| DEFERRABLE					{
// C:  $$ = CAS_DEFERRABLE;
$$ = ast::CAS_DEFERRABLE;
}
			| INITIALLY IMMEDIATE			{
// C:  $$ = CAS_INITIALLY_IMMEDIATE;
$$ = ast::CAS_INITIALLY_IMMEDIATE;
}
			| INITIALLY DEFERRED			{
// C:  $$ = CAS_INITIALLY_DEFERRED;
$$ = ast::CAS_INITIALLY_DEFERRED;
}
			| NOT VALID						{
// C:  $$ = CAS_NOT_VALID;
$$ = ast::CAS_NOT_VALID;
}
			| NO INHERIT					{
// C:  $$ = CAS_NO_INHERIT;
$$ = ast::CAS_NO_INHERIT;
}
		;


/*****************************************************************************
 *
 *		QUERIES :
 *				CREATE EVENT TRIGGER ...
 *				ALTER EVENT TRIGGER ...
 *
 *****************************************************************************/

CreateEventTrigStmt:
			CREATE EVENT TRIGGER name ON ColLabel
			EXECUTE FUNCTION_or_PROCEDURE func_name '(' ')'
				{

// C: 					CreateEventTrigStmt *n = makeNode(CreateEventTrigStmt);

// C: 					n->trigname = $4;
// C: 					n->eventname = $6;
// C: 					n->whenclause = NULL;
// C: 					n->funcname = $9;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_event_trigger(&mut yyframe, 4, 6, None, 9);
}
		  | CREATE EVENT TRIGGER name ON ColLabel
			WHEN event_trigger_when_list
			EXECUTE FUNCTION_or_PROCEDURE func_name '(' ')'
				{

// C: 					CreateEventTrigStmt *n = makeNode(CreateEventTrigStmt);

// C: 					n->trigname = $4;
// C: 					n->eventname = $6;
// C: 					n->whenclause = $8;
// C: 					n->funcname = $11;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_event_trigger(&mut yyframe, 4, 6, Some(8), 11);
}
		;

event_trigger_when_list:
		  event_trigger_when_item
			{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
		| event_trigger_when_list AND event_trigger_when_item
			{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

event_trigger_when_item:
		ColId IN_P '(' event_trigger_value_list ')'
			{
// C:  $$ = makeDefElem($1, (Node *) $4, @1);
$$ = crate::dialect::pg::actions::event_trigger_when_item(&mut yyframe, 1, 4, (@1).first as i32);
}
		;

event_trigger_value_list:
		  SCONST
			{
// C:  $$ = list_make1(makeString($1));
$$ = crate::dialect::pg::actions::list1_str(&mut yyframe, 1);
}
		| event_trigger_value_list ',' SCONST
			{
// C:  $$ = lappend($1, makeString($3));
$$ = crate::dialect::pg::actions::list_push_str(&mut yyframe, 1, 3);
}
		;

AlterEventTrigStmt:
			ALTER EVENT TRIGGER name enable_trigger
				{

// C: 					AlterEventTrigStmt *n = makeNode(AlterEventTrigStmt);

// C: 					n->trigname = $4;
// C: 					n->tgenabled = $5;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_event_trigger(&mut yyframe, 4, 5);
}
		;

enable_trigger:
			ENABLE_P					{
// C:  $$ = TRIGGER_FIRES_ON_ORIGIN;
$$ = ast::TRIGGER_FIRES_ON_ORIGIN;
}
			| ENABLE_P REPLICA			{
// C:  $$ = TRIGGER_FIRES_ON_REPLICA;
$$ = ast::TRIGGER_FIRES_ON_REPLICA;
}
			| ENABLE_P ALWAYS			{
// C:  $$ = TRIGGER_FIRES_ALWAYS;
$$ = ast::TRIGGER_FIRES_ALWAYS;
}
			| DISABLE_P					{
// C:  $$ = TRIGGER_DISABLED;
$$ = ast::TRIGGER_DISABLED;
}
		;

/*****************************************************************************
 *
 *		QUERY :
 *				CREATE ASSERTION ...
 *
 *****************************************************************************/

CreateAssertionStmt:
			CREATE ASSERTION any_name CHECK '(' a_expr ')' ConstraintAttributeSpec
				{

// C: 					ereport(ERROR,
// C: 							(errcode(ERRCODE_FEATURE_NOT_SUPPORTED),
// C: 							 errmsg("CREATE ASSERTION is not yet implemented")));

// C: 					$$ = NULL;

$$ = crate::dialect::pg::actions::create_assertion(&mut yyframe, 3, 6, 8, (@1).first as i32);
}
		;


/*****************************************************************************
 *
 *		QUERY :
 *				define (aggregate,operator,type)
 *
 *****************************************************************************/

DefineStmt:
			CREATE opt_or_replace AGGREGATE func_name aggr_args definition
				{

// C: 					DefineStmt *n = makeNode(DefineStmt);

// C: 					n->kind = OBJECT_AGGREGATE;
// C: 					n->oldstyle = false;
// C: 					n->replace = $2;
// C: 					n->defnames = $4;
// C: 					n->args = $5;
// C: 					n->definition = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::define_aggregate(&mut yyframe, 2, 4, 5, 6);
}
			| CREATE opt_or_replace AGGREGATE func_name old_aggr_definition
				{

// C: 					/* old-style (pre-8.2) syntax for CREATE AGGREGATE */
// C: 					DefineStmt *n = makeNode(DefineStmt);

// C: 					n->kind = OBJECT_AGGREGATE;
// C: 					n->oldstyle = true;
// C: 					n->replace = $2;
// C: 					n->defnames = $4;
// C: 					n->args = NIL;
// C: 					n->definition = $5;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::define_old_aggregate(&mut yyframe, 2, 4, 5);
}
			| CREATE OPERATOR any_operator definition
				{

// C: 					DefineStmt *n = makeNode(DefineStmt);

// C: 					n->kind = OBJECT_OPERATOR;
// C: 					n->oldstyle = false;
// C: 					n->defnames = $3;
// C: 					n->args = NIL;
// C: 					n->definition = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::define_operator(&mut yyframe, 3, 4);
}
			| CREATE TYPE_P any_name definition
					{

// C: 					DefineStmt *n = makeNode(DefineStmt);

// C: 					n->kind = OBJECT_TYPE;
// C: 					n->oldstyle = false;
// C: 					n->defnames = $3;
// C: 					n->args = NIL;
// C: 					n->definition = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::define_type(&mut yyframe, 3, Some(4));
}
				| CREATE TYPE_P any_name
					{

// C: 					/* Shell type (identified by lack of definition) */
// C: 					DefineStmt *n = makeNode(DefineStmt);

// C: 					n->kind = OBJECT_TYPE;
// C: 					n->oldstyle = false;
// C: 					n->defnames = $3;
// C: 					n->args = NIL;
// C: 					n->definition = NIL;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::define_type(&mut yyframe, 3, None);
}
				| CREATE TYPE_P any_name AS '(' OptTableFuncElementList ')'
					{

// C: 					CompositeTypeStmt *n = makeNode(CompositeTypeStmt);

// C: 					/* can't use qualified_name, sigh */
// C: 					n->typevar = makeRangeVarFromAnyName($3, @3, yyscanner);
// C: 					n->coldeflist = $6;
// C: 					$$ = (Node *) n;

match crate::dialect::pg::actions::composite_type(&mut yyframe, 3, 6, (@3).first as i32) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(3) - 1], &msg);
        YYERROR();
    }
}
}
				| CREATE TYPE_P any_name AS ENUM_P '(' opt_enum_val_list ')'
					{

// C: 					CreateEnumStmt *n = makeNode(CreateEnumStmt);

// C: 					n->typeName = $3;
// C: 					n->vals = $7;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_enum(&mut yyframe, 3, 7);
}
				| CREATE TYPE_P any_name AS RANGE definition
					{

// C: 					CreateRangeStmt *n = makeNode(CreateRangeStmt);

// C: 					n->typeName = $3;
// C: 					n->params = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_range(&mut yyframe, 3, 6);
}
				| CREATE TEXT_P SEARCH PARSER any_name definition
					{

// C: 					DefineStmt *n = makeNode(DefineStmt);

// C: 					n->kind = OBJECT_TSPARSER;
// C: 					n->args = NIL;
// C: 					n->defnames = $5;
// C: 					n->definition = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::define_ts(&mut yyframe, ast::ObjectType::TsParser, 5, 6);
}
				| CREATE TEXT_P SEARCH DICTIONARY any_name definition
					{

// C: 					DefineStmt *n = makeNode(DefineStmt);

// C: 					n->kind = OBJECT_TSDICTIONARY;
// C: 					n->args = NIL;
// C: 					n->defnames = $5;
// C: 					n->definition = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::define_ts(&mut yyframe, ast::ObjectType::TsDictionary, 5, 6);
}
				| CREATE TEXT_P SEARCH TEMPLATE any_name definition
					{

// C: 					DefineStmt *n = makeNode(DefineStmt);

// C: 					n->kind = OBJECT_TSTEMPLATE;
// C: 					n->args = NIL;
// C: 					n->defnames = $5;
// C: 					n->definition = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::define_ts(&mut yyframe, ast::ObjectType::TsTemplate, 5, 6);
}
				| CREATE TEXT_P SEARCH CONFIGURATION any_name definition
					{

// C: 					DefineStmt *n = makeNode(DefineStmt);

// C: 					n->kind = OBJECT_TSCONFIGURATION;
// C: 					n->args = NIL;
// C: 					n->defnames = $5;
// C: 					n->definition = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::define_ts(&mut yyframe, ast::ObjectType::TsConfiguration, 5, 6);
}
				| CREATE COLLATION any_name definition
					{

// C: 					DefineStmt *n = makeNode(DefineStmt);

// C: 					n->kind = OBJECT_COLLATION;
// C: 					n->args = NIL;
// C: 					n->defnames = $3;
// C: 					n->definition = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::define_collation(&mut yyframe, 3, 4, false);
}
				| CREATE COLLATION IF_P NOT EXISTS any_name definition
					{

// C: 					DefineStmt *n = makeNode(DefineStmt);

// C: 					n->kind = OBJECT_COLLATION;
// C: 					n->args = NIL;
// C: 					n->defnames = $6;
// C: 					n->definition = $7;
// C: 					n->if_not_exists = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::define_collation(&mut yyframe, 6, 7, true);
}
				| CREATE COLLATION any_name FROM any_name
					{

// C: 					DefineStmt *n = makeNode(DefineStmt);

// C: 					n->kind = OBJECT_COLLATION;
// C: 					n->args = NIL;
// C: 					n->defnames = $3;
// C: 					n->definition = list_make1(makeDefElem("from", (Node *) $5, @5));
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::define_collation_from(&mut yyframe, 3, 5, false, (@5).first as i32);
}
				| CREATE COLLATION IF_P NOT EXISTS any_name FROM any_name
					{

// C: 					DefineStmt *n = makeNode(DefineStmt);

// C: 					n->kind = OBJECT_COLLATION;
// C: 					n->args = NIL;
// C: 					n->defnames = $6;
// C: 					n->definition = list_make1(makeDefElem("from", (Node *) $8, @8));
// C: 					n->if_not_exists = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::define_collation_from(&mut yyframe, 6, 8, true, (@8).first as i32);
}
			;

definition: '(' def_list ')'						{
// C:  $$ = $2;
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 2);
}
		;

def_list:	def_elem								{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| def_list ',' def_elem					{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

def_elem:	ColLabel '=' def_arg
				{

// C: 					$$ = makeDefElem($1, (Node *) $3, @1);

$$ = crate::dialect::pg::actions::reloption_elem(&mut yyframe, 1, Some(3), @1.first as i32);
}
			| ColLabel
				{

// C: 					$$ = makeDefElem($1, NULL, @1);

$$ = crate::dialect::pg::actions::reloption_elem(&mut yyframe, 1, None, @1.first as i32);
}
		;

/* Note: any simple identifier will be returned as a type name! */
def_arg:	func_type						{
// C:  $$ = (Node *) $1;
$$ = crate::dialect::pg::actions::def_arg_typename(&mut yyframe, 1);
}
			| reserved_keyword				{
// C:  $$ = (Node *) makeString(pstrdup($1));
$$ = crate::dialect::pg::actions::def_arg_string(&mut yyframe, 1, true);
}
			| qual_all_Op					{
// C:  $$ = (Node *) $1;
$$ = crate::dialect::pg::actions::def_arg_opnames(&mut yyframe, 1);
}
			| NumericOnly					{
// C:  $$ = (Node *) $1;
$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 1);
}
			| Sconst						{
// C:  $$ = (Node *) makeString($1);
$$ = crate::dialect::pg::actions::def_arg_string(&mut yyframe, 1, false);
}
			| NONE							{
// C:  $$ = (Node *) makeString(pstrdup($1));
// NONE 是无载荷关键字 token：经 .keyword 通道取值（上游 yylval.keyword）。
$$ = crate::dialect::pg::actions::def_arg_string(&mut yyframe, 1, true);
}
		;

old_aggr_definition: '(' old_aggr_list ')'			{
// C:  $$ = $2;
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 2);
}
		;

old_aggr_list: old_aggr_elem						{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| old_aggr_list ',' old_aggr_elem		{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

/*
 * Must use IDENT here to avoid reduce/reduce conflicts; fortunately none of
 * the item names needed in old aggregate definitions are likely to become
 * SQL keywords.
 */
old_aggr_elem:  IDENT '=' def_arg
				{

// C: 					$$ = makeDefElem($1, (Node *) $3, @1);

$$ = crate::dialect::pg::actions::reloption_elem(&mut yyframe, 1, Some(3), @1.first as i32);
}
		;

opt_enum_val_list:
			enum_val_list							{
// C:  $$ = $1;
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 1);
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
			;

enum_val_list:	Sconst
					{
// C:  $$ = list_make1(makeString($1));
$$ = crate::dialect::pg::actions::list1_str(&mut yyframe, 1);
}
				| enum_val_list ',' Sconst
					{
// C:  $$ = lappend($1, makeString($3));
$$ = crate::dialect::pg::actions::list_push_str(&mut yyframe, 1, 3);
}
			;

/*****************************************************************************
 *
 *	ALTER TYPE enumtype ADD ...
 *
 *****************************************************************************/

AlterEnumStmt:
			ALTER TYPE_P any_name ADD_P VALUE_P opt_if_not_exists Sconst
				{

// C: 				AlterEnumStmt *n = makeNode(AlterEnumStmt);

// C: 				n->typeName = $3;
// C: 				n->oldVal = NULL;
// C: 				n->newVal = $7;
// C: 				n->newValNeighbor = NULL;
// C: 				n->newValIsAfter = true;
// C: 				n->skipIfNewValExists = $6;
// C: 				$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_enum(&mut yyframe, 3, None, 7, None, true, Some(6));
}
			 | ALTER TYPE_P any_name ADD_P VALUE_P opt_if_not_exists Sconst BEFORE Sconst
				{

// C: 				AlterEnumStmt *n = makeNode(AlterEnumStmt);

// C: 				n->typeName = $3;
// C: 				n->oldVal = NULL;
// C: 				n->newVal = $7;
// C: 				n->newValNeighbor = $9;
// C: 				n->newValIsAfter = false;
// C: 				n->skipIfNewValExists = $6;
// C: 				$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_enum(&mut yyframe, 3, None, 7, Some(9), false, Some(6));
}
			 | ALTER TYPE_P any_name ADD_P VALUE_P opt_if_not_exists Sconst AFTER Sconst
				{

// C: 				AlterEnumStmt *n = makeNode(AlterEnumStmt);

// C: 				n->typeName = $3;
// C: 				n->oldVal = NULL;
// C: 				n->newVal = $7;
// C: 				n->newValNeighbor = $9;
// C: 				n->newValIsAfter = true;
// C: 				n->skipIfNewValExists = $6;
// C: 				$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_enum(&mut yyframe, 3, None, 7, Some(9), true, Some(6));
}
			 | ALTER TYPE_P any_name RENAME VALUE_P Sconst TO Sconst
				{

// C: 				AlterEnumStmt *n = makeNode(AlterEnumStmt);

// C: 				n->typeName = $3;
// C: 				n->oldVal = $6;
// C: 				n->newVal = $8;
// C: 				n->newValNeighbor = NULL;
// C: 				n->newValIsAfter = false;
// C: 				n->skipIfNewValExists = false;
// C: 				$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_enum(&mut yyframe, 3, Some(6), 8, None, false, None);
}
			 ;

opt_if_not_exists: IF_P NOT EXISTS              {
// C:  $$ = true;
$$ = true;
}
			| /* EMPTY */                          {
// C:  $$ = false;
$$ = false;
}
			;


/*****************************************************************************
 *
 *		QUERIES :
 *				CREATE OPERATOR CLASS ...
 *				CREATE OPERATOR FAMILY ...
 *				ALTER OPERATOR FAMILY ...
 *				DROP OPERATOR CLASS ...
 *				DROP OPERATOR FAMILY ...
 *
 *****************************************************************************/

CreateOpClassStmt:
			CREATE OPERATOR CLASS any_name opt_default FOR TYPE_P Typename
			USING name opt_opfamily AS opclass_item_list
					{

// C: 					CreateOpClassStmt *n = makeNode(CreateOpClassStmt);

// C: 					n->opclassname = $4;
// C: 					n->isDefault = $5;
// C: 					n->datatype = $8;
// C: 					n->amname = $10;
// C: 					n->opfamilyname = $11;
// C: 					n->items = $13;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_opclass(&mut yyframe, 4, 5, 8, 10, 11, 13);
}
			;

opclass_item_list:
			opclass_item							{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| opclass_item_list ',' opclass_item	{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

opclass_item:
			OPERATOR Iconst any_operator opclass_purpose opt_recheck
				{

// C: 					CreateOpClassItem *n = makeNode(CreateOpClassItem);
// C: 					ObjectWithArgs *owa = makeNode(ObjectWithArgs);

// C: 					owa->objname = $3;
// C: 					owa->objargs = NIL;
// C: 					n->itemtype = OPCLASS_ITEM_OPERATOR;
// C: 					n->name = owa;
// C: 					n->number = $2;
// C: 					n->order_family = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::opclass_item_op_bare(&mut yyframe, 2, 3, 4);
}
			| OPERATOR Iconst operator_with_argtypes opclass_purpose
			  opt_recheck
				{

// C: 					CreateOpClassItem *n = makeNode(CreateOpClassItem);

// C: 					n->itemtype = OPCLASS_ITEM_OPERATOR;
// C: 					n->name = $3;
// C: 					n->number = $2;
// C: 					n->order_family = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::opclass_item_op_owa(&mut yyframe, 2, 3, 4);
}
			| FUNCTION Iconst function_with_argtypes
				{

// C: 					CreateOpClassItem *n = makeNode(CreateOpClassItem);

// C: 					n->itemtype = OPCLASS_ITEM_FUNCTION;
// C: 					n->name = $3;
// C: 					n->number = $2;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::opclass_item_func(&mut yyframe, 2, 3, None);
}
			| FUNCTION Iconst '(' type_list ')' function_with_argtypes
				{

// C: 					CreateOpClassItem *n = makeNode(CreateOpClassItem);

// C: 					n->itemtype = OPCLASS_ITEM_FUNCTION;
// C: 					n->name = $6;
// C: 					n->number = $2;
// C: 					n->class_args = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::opclass_item_func(&mut yyframe, 2, 6, Some(4));
}
			| STORAGE Typename
				{

// C: 					CreateOpClassItem *n = makeNode(CreateOpClassItem);

// C: 					n->itemtype = OPCLASS_ITEM_STORAGETYPE;
// C: 					n->storedtype = $2;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::opclass_item_storage(&mut yyframe, 2);
}
		;

opt_default:	DEFAULT						{
// C:  $$ = true;
$$ = true;
}
			| /*EMPTY*/						{
// C:  $$ = false;
$$ = false;
}
		;

opt_opfamily:	FAMILY any_name				{
// C:  $$ = $2;
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 2);
}
			| /*EMPTY*/						{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

opclass_purpose: FOR SEARCH					{
// C:  $$ = NIL;
// FOR SEARCH 与缺省形态上游同置 NIL（AST 不可区分），canonical unparse
// 统一按缺省形态还原。
$$ = Vec::new();
}
			| FOR ORDER BY any_name			{
// C:  $$ = $4;
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 4);
}
			| /*EMPTY*/						{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

opt_recheck:	RECHECK
				{

// C: 					/*
// C: 					 * RECHECK no longer does anything in opclass definitions,
// C: 					 * but we still accept it to ease porting of old database
// C: 					 * dumps.
// C: 					 */
// C: 					ereport(NOTICE,
// C: 							(errcode(ERRCODE_FEATURE_NOT_SUPPORTED),
// C: 							 errmsg("RECHECK is no longer required"),
// C: 							 errhint("Update your data type."),
// C: 							 parser_errposition(@1)));
// C: 					$$ = true;

// RECHECK 在 opclass 定义中已无语义（上游 NOTICE 后照常接受）；本镜像
// 无 warning 通道，接受且不进 AST（与 D-40 的 GLOBAL TEMP 告警丢弃同口径）。
$$ = true;
}
			| /*EMPTY*/						{
// C:  $$ = false;
$$ = false;
}
		;


CreateOpFamilyStmt:
			CREATE OPERATOR FAMILY any_name USING name
				{

// C: 					CreateOpFamilyStmt *n = makeNode(CreateOpFamilyStmt);

// C: 					n->opfamilyname = $4;
// C: 					n->amname = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_opfamily(&mut yyframe, 4, 6);
}
		;

AlterOpFamilyStmt:
			ALTER OPERATOR FAMILY any_name USING name ADD_P opclass_item_list
				{

// C: 					AlterOpFamilyStmt *n = makeNode(AlterOpFamilyStmt);

// C: 					n->opfamilyname = $4;
// C: 					n->amname = $6;
// C: 					n->isDrop = false;
// C: 					n->items = $8;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_opfamily(&mut yyframe, 4, 6, false, 8);
}
			| ALTER OPERATOR FAMILY any_name USING name DROP opclass_drop_list
				{

// C: 					AlterOpFamilyStmt *n = makeNode(AlterOpFamilyStmt);

// C: 					n->opfamilyname = $4;
// C: 					n->amname = $6;
// C: 					n->isDrop = true;
// C: 					n->items = $8;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_opfamily(&mut yyframe, 4, 6, true, 8);
}
		;

opclass_drop_list:
			opclass_drop							{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| opclass_drop_list ',' opclass_drop	{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

opclass_drop:
			OPERATOR Iconst '(' type_list ')'
				{

// C: 					CreateOpClassItem *n = makeNode(CreateOpClassItem);

// C: 					n->itemtype = OPCLASS_ITEM_OPERATOR;
// C: 					n->number = $2;
// C: 					n->class_args = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::opclass_drop(&mut yyframe, 2, 4, true);
}
			| FUNCTION Iconst '(' type_list ')'
				{

// C: 					CreateOpClassItem *n = makeNode(CreateOpClassItem);

// C: 					n->itemtype = OPCLASS_ITEM_FUNCTION;
// C: 					n->number = $2;
// C: 					n->class_args = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::opclass_drop(&mut yyframe, 2, 4, false);
}
		;


DropOpClassStmt:
			DROP OPERATOR CLASS any_name USING name opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->objects = list_make1(lcons(makeString($6), $4));
// C: 					n->removeType = OBJECT_OPCLASS;
// C: 					n->behavior = $7;
// C: 					n->missing_ok = false;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_opclass_or_family(&mut yyframe, ast::ObjectType::OpClass, 4, 6, 7, false);
}
			| DROP OPERATOR CLASS IF_P EXISTS any_name USING name opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->objects = list_make1(lcons(makeString($8), $6));
// C: 					n->removeType = OBJECT_OPCLASS;
// C: 					n->behavior = $9;
// C: 					n->missing_ok = true;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_opclass_or_family(&mut yyframe, ast::ObjectType::OpClass, 6, 8, 9, true);
}
		;

DropOpFamilyStmt:
			DROP OPERATOR FAMILY any_name USING name opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->objects = list_make1(lcons(makeString($6), $4));
// C: 					n->removeType = OBJECT_OPFAMILY;
// C: 					n->behavior = $7;
// C: 					n->missing_ok = false;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_opclass_or_family(&mut yyframe, ast::ObjectType::OpFamily, 4, 6, 7, false);
}
			| DROP OPERATOR FAMILY IF_P EXISTS any_name USING name opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->objects = list_make1(lcons(makeString($8), $6));
// C: 					n->removeType = OBJECT_OPFAMILY;
// C: 					n->behavior = $9;
// C: 					n->missing_ok = true;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_opclass_or_family(&mut yyframe, ast::ObjectType::OpFamily, 6, 8, 9, true);
}
		;


/*****************************************************************************
 *
 *		QUERY:
 *
 *		DROP OWNED BY username [, username ...] [ RESTRICT | CASCADE ]
 *		REASSIGN OWNED BY username [, username ...] TO username
 *
 *****************************************************************************/
DropOwnedStmt:
			DROP OWNED BY role_list opt_drop_behavior
				{

// C: 					DropOwnedStmt *n = makeNode(DropOwnedStmt);

// C: 					n->roles = $4;
// C: 					n->behavior = $5;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_owned(&mut yyframe, 4, 5);
}
		;

ReassignOwnedStmt:
			REASSIGN OWNED BY role_list TO RoleSpec
				{

// C: 					ReassignOwnedStmt *n = makeNode(ReassignOwnedStmt);

// C: 					n->roles = $4;
// C: 					n->newrole = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::reassign_owned(&mut yyframe, 4, 6);
}
		;

/*****************************************************************************
 *
 *		QUERY:
 *
 *		DROP itemtype [ IF EXISTS ] itemname [, itemname ...]
 *           [ RESTRICT | CASCADE ]
 *
 *****************************************************************************/

DropStmt:	DROP object_type_any_name IF_P EXISTS any_name_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = $2;
// C: 					n->missing_ok = true;
// C: 					n->objects = $5;
// C: 					n->behavior = $6;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;
let remove_type: ast::ObjectType = $2;
if !matches!(
    remove_type,
    ast::ObjectType::Table
        | ast::ObjectType::View
        | ast::ObjectType::Index
        | ast::ObjectType::Sequence
        | ast::ObjectType::StatisticExt
) {
    yyerror(&yyflocs[(2) - 1], "only DROP TABLE/VIEW/INDEX/SEQUENCE/STATISTICS is supported");
    YYERROR();
}
let mut n = ast::DropStmt::default();
n.remove_type = remove_type;
n.missing_ok = true;
n.objects = $5;
n.behavior = $6;
n.concurrent = false;
$$ = ast::Node::DropStmt(Box::new(n));
}
			| DROP object_type_any_name any_name_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = $2;
// C: 					n->missing_ok = false;
// C: 					n->objects = $3;
// C: 					n->behavior = $4;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;
let remove_type: ast::ObjectType = $2;
if !matches!(
    remove_type,
    ast::ObjectType::Table
        | ast::ObjectType::View
        | ast::ObjectType::Index
        | ast::ObjectType::Sequence
        | ast::ObjectType::StatisticExt
) {
    yyerror(&yyflocs[(2) - 1], "only DROP TABLE/VIEW/INDEX/SEQUENCE/STATISTICS is supported");
    YYERROR();
}
let mut n = ast::DropStmt::default();
n.remove_type = remove_type;
n.missing_ok = false;
n.objects = $3;
n.behavior = $4;
n.concurrent = false;
$$ = ast::Node::DropStmt(Box::new(n));
}
			| DROP drop_type_name IF_P EXISTS name_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = $2;
// C: 					n->missing_ok = true;
// C: 					n->objects = $5;
// C: 					n->behavior = $6;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;
let remove_type: ast::ObjectType = $2;
if !matches!(
    remove_type,
    ast::ObjectType::Schema
        | ast::ObjectType::AccessMethod
        | ast::ObjectType::EventTrigger
        | ast::ObjectType::ForeignServer
        | ast::ObjectType::Fdw
        | ast::ObjectType::Publication
) {
    // drop_type_name 其余对象（EXTENSION/LANGUAGE/…）本片仍未译：显式拒绝，
    // 不静默丢。
    yyerror(&yyflocs[(2) - 1], "only DROP SCHEMA/ACCESS METHOD/EVENT TRIGGER/SERVER/FOREIGN DATA WRAPPER/PUBLICATION is supported for name-list object types");
    YYERROR();
}
let mut n = ast::DropStmt::default();
n.remove_type = remove_type;
n.missing_ok = true;
n.objects = $5;
n.behavior = $6;
n.concurrent = false;
$$ = ast::Node::DropStmt(Box::new(n));
}
			| DROP drop_type_name name_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = $2;
// C: 					n->missing_ok = false;
// C: 					n->objects = $3;
// C: 					n->behavior = $4;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;
let remove_type: ast::ObjectType = $2;
if !matches!(
    remove_type,
    ast::ObjectType::Schema
        | ast::ObjectType::AccessMethod
        | ast::ObjectType::EventTrigger
        | ast::ObjectType::ForeignServer
        | ast::ObjectType::Fdw
        | ast::ObjectType::Publication
) {
    // drop_type_name 其余对象（EXTENSION/LANGUAGE/…）本片仍未译：显式拒绝，
    // 不静默丢。
    yyerror(&yyflocs[(2) - 1], "only DROP SCHEMA/ACCESS METHOD/EVENT TRIGGER/SERVER/FOREIGN DATA WRAPPER/PUBLICATION is supported for name-list object types");
    YYERROR();
}
let mut n = ast::DropStmt::default();
n.remove_type = remove_type;
n.missing_ok = false;
n.objects = $3;
n.behavior = $4;
n.concurrent = false;
$$ = ast::Node::DropStmt(Box::new(n));
}
			| DROP object_type_name_on_any_name name ON any_name opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = $2;
// C: 					n->objects = list_make1(lappend($5, makeString($3)));
// C: 					n->behavior = $6;
// C: 					n->missing_ok = false;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;
// 第二十六片起支持 DROP TRIGGER … ON …；第二十七片起 DROP POLICY …
// ON … 转正；RULE 仍显式拒绝。
let obj_type: ast::ObjectType = $2;
if !matches!(obj_type, ast::ObjectType::Trigger | ast::ObjectType::Policy) {
    yyerror(&yyflocs[(2) - 1], "only DROP TRIGGER/POLICY is supported for table-attached object types");
    YYERROR();
}
$$ = crate::dialect::pg::actions::drop_on_any_name(&mut yyframe, obj_type, 3, 5, false, 6);
}
			| DROP object_type_name_on_any_name IF_P EXISTS name ON any_name opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = $2;
// C: 					n->objects = list_make1(lappend($7, makeString($5)));
// C: 					n->behavior = $8;
// C: 					n->missing_ok = true;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;
let obj_type: ast::ObjectType = $2;
if !matches!(obj_type, ast::ObjectType::Trigger | ast::ObjectType::Policy) {
    yyerror(&yyflocs[(2) - 1], "only DROP TRIGGER/POLICY is supported for table-attached object types");
    YYERROR();
}
$$ = crate::dialect::pg::actions::drop_on_any_name(&mut yyframe, obj_type, 5, 7, true, 8);
}
			| DROP TYPE_P type_name_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_TYPE;
// C: 					n->missing_ok = false;
// C: 					n->objects = $3;
// C: 					n->behavior = $4;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;
yyerror(&yyflocs[(2) - 1], "only DROP TABLE is supported");
YYERROR();
}
			| DROP TYPE_P IF_P EXISTS type_name_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_TYPE;
// C: 					n->missing_ok = true;
// C: 					n->objects = $5;
// C: 					n->behavior = $6;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;
yyerror(&yyflocs[(2) - 1], "only DROP TABLE is supported");
YYERROR();
}
			| DROP DOMAIN_P type_name_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_DOMAIN;
// C: 					n->missing_ok = false;
// C: 					n->objects = $3;
// C: 					n->behavior = $4;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;
yyerror(&yyflocs[(2) - 1], "only DROP TABLE is supported");
YYERROR();
}
			| DROP DOMAIN_P IF_P EXISTS type_name_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_DOMAIN;
// C: 					n->missing_ok = true;
// C: 					n->objects = $5;
// C: 					n->behavior = $6;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;
yyerror(&yyflocs[(2) - 1], "only DROP TABLE is supported");
YYERROR();
}
			| DROP INDEX CONCURRENTLY any_name_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_INDEX;
// C: 					n->missing_ok = false;
// C: 					n->objects = $4;
// C: 					n->behavior = $5;
// C: 					n->concurrent = true;
// C: 					$$ = (Node *) n;
let mut n = ast::DropStmt::default();
n.remove_type = ast::ObjectType::Index;
n.missing_ok = false;
n.objects = $4;
n.behavior = $5;
n.concurrent = true;
$$ = ast::Node::DropStmt(Box::new(n));
}
			| DROP INDEX CONCURRENTLY IF_P EXISTS any_name_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_INDEX;
// C: 					n->missing_ok = true;
// C: 					n->objects = $6;
// C: 					n->behavior = $7;
// C: 					n->concurrent = true;
// C: 					$$ = (Node *) n;
let mut n = ast::DropStmt::default();
n.remove_type = ast::ObjectType::Index;
n.missing_ok = true;
n.objects = $6;
n.behavior = $7;
n.concurrent = true;
$$ = ast::Node::DropStmt(Box::new(n));
}
		;

/* object types taking any_name/any_name_list */
object_type_any_name:
			TABLE									{
// C:  $$ = OBJECT_TABLE;
$$ = ast::ObjectType::Table;
}
			| SEQUENCE								{
// C:  $$ = OBJECT_SEQUENCE;
$$ = ast::ObjectType::Sequence;
}
			| VIEW									{
// C:  $$ = OBJECT_VIEW;
$$ = ast::ObjectType::View;
}
			| MATERIALIZED VIEW						{
$$ = ast::ObjectType::MatView;
}
			| INDEX									{
// C:  $$ = OBJECT_INDEX;
$$ = ast::ObjectType::Index;
}
			| FOREIGN TABLE							{
// C:  $$ = OBJECT_FOREIGN_TABLE;
$$ = ast::ObjectType::ForeignTable;
}
			| COLLATION								{
$$ = ast::ObjectType::Collation;
}
			| CONVERSION_P							{
// C:  $$ = OBJECT_CONVERSION;
$$ = ast::ObjectType::Conversion;
}
			| STATISTICS							{
// C:  $$ = OBJECT_STATISTIC_EXT;
/* 第二十八片：DROP STATISTICS 转正；SECURITY LABEL 白名单不含本对象
 * （sec_label 门精确拒绝，AST 镜像无条件）。 */
$$ = ast::ObjectType::StatisticExt;
}
			| TEXT_P SEARCH PARSER					{
$$ = ast::ObjectType::TsParser;
}
			| TEXT_P SEARCH DICTIONARY				{
$$ = ast::ObjectType::TsDictionary;
}
			| TEXT_P SEARCH TEMPLATE				{
$$ = ast::ObjectType::TsTemplate;
}
			| TEXT_P SEARCH CONFIGURATION			{
$$ = ast::ObjectType::TsConfiguration;
}
		;

/*
 * object types taking name/name_list
 *
 * DROP handles some of them separately
 */

object_type_name:
			drop_type_name							{
$$ = crate::dialect::pg::actions::objtype_at(&mut yyframe, 1);
}
			| DATABASE								{
$$ = ast::ObjectType::Database;
}
			| ROLE									{
$$ = ast::ObjectType::Role;
}
			| SUBSCRIPTION							{
// C:  $$ = OBJECT_SUBSCRIPTION;
$$ = ast::ObjectType::Subscription;
}
			| TABLESPACE							{
$$ = ast::ObjectType::Tablespace;
}
		;

drop_type_name:
			ACCESS METHOD							{
// C:  $$ = OBJECT_ACCESS_METHOD;
$$ = ast::ObjectType::AccessMethod;
}
			| EVENT TRIGGER							{
// C:  $$ = OBJECT_EVENT_TRIGGER;
$$ = ast::ObjectType::EventTrigger;
}
			| EXTENSION								{
// C:  $$ = OBJECT_EXTENSION;
$$ = ast::ObjectType::Extension;
}
			| FOREIGN DATA_P WRAPPER				{
$$ = ast::ObjectType::Fdw;
}
			| opt_procedural LANGUAGE				{
$$ = ast::ObjectType::Language;
}
			| PUBLICATION							{
// C:  $$ = OBJECT_PUBLICATION;
$$ = ast::ObjectType::Publication;
}
			| SCHEMA								{
// C:  $$ = OBJECT_SCHEMA;
$$ = ast::ObjectType::Schema;
}
			| SERVER								{
$$ = ast::ObjectType::ForeignServer;
}
		;

/* object types attached to a table */
object_type_name_on_any_name:
			POLICY									{
$$ = ast::ObjectType::Policy;
}
			| RULE									{
// C:  $$ = OBJECT_RULE;
$$ = ast::ObjectType::Rule;
}
			| TRIGGER								{
// C:  $$ = OBJECT_TRIGGER;
$$ = ast::ObjectType::Trigger;
}
		;

any_name_list:
			any_name								{
// C:  $$ = list_make1($1);
let name: Vec<ast::Node> = $1;
$$ = vec![ast::Node::List(name)];
}
			| any_name_list ',' any_name			{
// C:  $$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
let name: Vec<ast::Node> = $3;
list.push(ast::Node::List(name));
$$ = list;
}
		;

any_name:	ColId						{
// C:  $$ = list_make1(makeString($1));
let name: String = $1;
$$ = vec![ast::Node::String(name)];
}
			| ColId attrs				{
// C:  $$ = lcons(makeString($1), $2);
let name: String = $1;
let mut parts: Vec<ast::Node> = vec![ast::Node::String(name)];
parts.extend($2);
$$ = parts;
}
		;

attrs:		'.' attr_name
					{
// C:  $$ = list_make1(makeString($2));
let name: String = $2;
$$ = vec![ast::Node::String(name)];
}
			| attrs '.' attr_name
					{
// C:  $$ = lappend($1, makeString($3));
let mut list: Vec<ast::Node> = $1;
let name: String = $3;
list.push(ast::Node::String(name));
$$ = list;
}
		;

type_name_list:
			Typename								{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_typnam(&mut yyframe, 1);
}
			| type_name_list ',' Typename			{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push_typnam(&mut yyframe, 1, 3);
}
		;

/*****************************************************************************
 *
 *		QUERY:
 *				truncate table relname1, relname2, ...
 *
 *****************************************************************************/

TruncateStmt:
			TRUNCATE opt_table relation_expr_list opt_restart_seqs opt_drop_behavior
				{

// C: 					TruncateStmt *n = makeNode(TruncateStmt);

// C: 					n->relations = $3;
// C: 					n->restart_seqs = $4;
// C: 					n->behavior = $5;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::truncate_stmt(&mut yyframe, 3, 4, 5);
}
		;

opt_restart_seqs:
			CONTINUE_P IDENTITY_P		{
// C:  $$ = false;
$$ = false;
}
			| RESTART IDENTITY_P		{
// C:  $$ = true;
$$ = true;
}
			| /* EMPTY */				{
// C:  $$ = false;
$$ = false;
}
		;

/*****************************************************************************
 *
 * COMMENT ON <object> IS <text>
 *
 *****************************************************************************/

CommentStmt:
			COMMENT ON object_type_any_name any_name IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = $3;
// C: 					n->object = (Node *) $4;
// C: 					n->comment = $6;
// C: 					$$ = (Node *) n;

let objtype = crate::dialect::pg::actions::objtype_at(&mut yyframe, 3);
$$ = crate::dialect::pg::actions::comment_any_name(&mut yyframe, objtype, 4, 6);
}
			| COMMENT ON COLUMN any_name IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = OBJECT_COLUMN;
// C: 					n->object = (Node *) $4;
// C: 					n->comment = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::comment_any_name(&mut yyframe, ast::ObjectType::Column, 4, 6);
}
			| COMMENT ON object_type_name name IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = $3;
// C: 					n->object = (Node *) makeString($4);
// C: 					n->comment = $6;
// C: 					$$ = (Node *) n;

let objtype = crate::dialect::pg::actions::objtype_at(&mut yyframe, 3);
$$ = crate::dialect::pg::actions::comment_name(&mut yyframe, objtype, 4, 6);
}
			| COMMENT ON TYPE_P Typename IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = OBJECT_TYPE;
// C: 					n->object = (Node *) $4;
// C: 					n->comment = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::comment_typnam(&mut yyframe, ast::ObjectType::Type, 4, 6);
}
			| COMMENT ON DOMAIN_P Typename IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = OBJECT_DOMAIN;
// C: 					n->object = (Node *) $4;
// C: 					n->comment = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::comment_typnam(&mut yyframe, ast::ObjectType::Domain, 4, 6);
}
			| COMMENT ON AGGREGATE aggregate_with_argtypes IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = OBJECT_AGGREGATE;
// C: 					n->object = (Node *) $4;
// C: 					n->comment = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::comment_node(&mut yyframe, ast::ObjectType::Aggregate, 4, 6);
}
			| COMMENT ON FUNCTION function_with_argtypes IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = OBJECT_FUNCTION;
// C: 					n->object = (Node *) $4;
// C: 					n->comment = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::comment_node(&mut yyframe, ast::ObjectType::Function, 4, 6);
}
			| COMMENT ON OPERATOR operator_with_argtypes IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = OBJECT_OPERATOR;
// C: 					n->object = (Node *) $4;
// C: 					n->comment = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::comment_node(&mut yyframe, ast::ObjectType::Operator, 4, 6);
}
			| COMMENT ON CONSTRAINT name ON any_name IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = OBJECT_TABCONSTRAINT;
// C: 					n->object = (Node *) lappend($6, makeString($4));
// C: 					n->comment = $8;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::comment_rel_subname(&mut yyframe, ast::ObjectType::TabConstraint, 4, 6, 8);
}
			| COMMENT ON CONSTRAINT name ON DOMAIN_P any_name IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = OBJECT_DOMCONSTRAINT;
// C: 					/*
// C: 					 * should use Typename not any_name in the production, but
// C: 					 * there's a shift/reduce conflict if we do that, so fix it
// C: 					 * up here.
// C: 					 */
// C: 					n->object = (Node *) list_make2(makeTypeNameFromNameList($7), makeString($4));
// C: 					n->comment = $9;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::comment_dom_constraint(&mut yyframe, 4, 7, 9);
}
			| COMMENT ON object_type_name_on_any_name name ON any_name IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = $3;
// C: 					n->object = (Node *) lappend($6, makeString($4));
// C: 					n->comment = $8;
// C: 					$$ = (Node *) n;

let objtype = crate::dialect::pg::actions::objtype_at(&mut yyframe, 3);
$$ = crate::dialect::pg::actions::comment_rel_subname(&mut yyframe, objtype, 4, 6, 8);
}
			| COMMENT ON PROCEDURE function_with_argtypes IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = OBJECT_PROCEDURE;
// C: 					n->object = (Node *) $4;
// C: 					n->comment = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::comment_node(&mut yyframe, ast::ObjectType::Procedure, 4, 6);
}
			| COMMENT ON ROUTINE function_with_argtypes IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = OBJECT_ROUTINE;
// C: 					n->object = (Node *) $4;
// C: 					n->comment = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::comment_node(&mut yyframe, ast::ObjectType::Routine, 4, 6);
}
			| COMMENT ON TRANSFORM FOR Typename LANGUAGE name IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = OBJECT_TRANSFORM;
// C: 					n->object = (Node *) list_make2($5, makeString($7));
// C: 					n->comment = $9;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::comment_transform(&mut yyframe, 5, 7, 9);
}
			| COMMENT ON OPERATOR CLASS any_name USING name IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = OBJECT_OPCLASS;
// C: 					n->object = (Node *) lcons(makeString($7), $5);
// C: 					n->comment = $9;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::comment_lcons(&mut yyframe, ast::ObjectType::OpClass, 7, 5, 9);
}
			| COMMENT ON OPERATOR FAMILY any_name USING name IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = OBJECT_OPFAMILY;
// C: 					n->object = (Node *) lcons(makeString($7), $5);
// C: 					n->comment = $9;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::comment_lcons(&mut yyframe, ast::ObjectType::OpFamily, 7, 5, 9);
}
			| COMMENT ON LARGE_P OBJECT_P NumericOnly IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = OBJECT_LARGEOBJECT;
// C: 					n->object = (Node *) $5;
// C: 					n->comment = $7;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::comment_node(&mut yyframe, ast::ObjectType::LargeObject, 5, 7);
}
			| COMMENT ON CAST '(' Typename AS Typename ')' IS comment_text
				{

// C: 					CommentStmt *n = makeNode(CommentStmt);

// C: 					n->objtype = OBJECT_CAST;
// C: 					n->object = (Node *) list_make2($5, $7);
// C: 					n->comment = $10;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::comment_cast(&mut yyframe, 5, 7, 10);
}
		;

comment_text:
			Sconst								{
// C:  $$ = $1;
$$ = crate::dialect::pg::actions::str_node(&mut yyframe, 1);
}
			| NULL_P							{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;


/*****************************************************************************
 *
 *  SECURITY LABEL [FOR <provider>] ON <object> IS <label>
 *
 *  As with COMMENT ON, <object> can refer to various types of database
 *  objects (e.g. TABLE, COLUMN, etc.).
 *
 *****************************************************************************/

SecLabelStmt:
			SECURITY LABEL opt_provider ON object_type_any_name any_name
			IS security_label
				{
let objtype = crate::dialect::pg::actions::objtype_at(&mut yyframe, 5);
$$ = match crate::dialect::pg::actions::sec_label(
    &mut yyframe,
    3,
    objtype,
    6,
    crate::dialect::pg::actions::SecLabelObject::List,
    8,
) {
    Some(n) => n,
    None => {
        // 对象类型白名单外的形态（FOREIGN TABLE/CONVERSION/STATISTICS/
        // EXTENSION/PUBLICATION/SUBSCRIPTION）本片未译：显式拒绝，不静默丢。
        yyerror(&yyflocs[(5) - 1], "SECURITY LABEL is not supported for this object type");
        YYERROR();
        ast::Node::Empty
    }
};
}
			| SECURITY LABEL opt_provider ON COLUMN any_name
			  IS security_label
				{
$$ = match crate::dialect::pg::actions::sec_label(
    &mut yyframe,
    3,
    ast::ObjectType::Column,
    6,
    crate::dialect::pg::actions::SecLabelObject::List,
    8,
) {
    Some(n) => n,
    None => {
        // 对象类型白名单外的形态（FOREIGN TABLE/CONVERSION/STATISTICS/
        // EXTENSION/PUBLICATION/SUBSCRIPTION）本片未译：显式拒绝，不静默丢。
        yyerror(&yyflocs[(1) - 1], "SECURITY LABEL is not supported for this object type");
        YYERROR();
        ast::Node::Empty
    }
};
}
			| SECURITY LABEL opt_provider ON object_type_name name
			  IS security_label
				{
let objtype = crate::dialect::pg::actions::objtype_at(&mut yyframe, 5);
$$ = match crate::dialect::pg::actions::sec_label(
    &mut yyframe,
    3,
    objtype,
    6,
    crate::dialect::pg::actions::SecLabelObject::Str,
    8,
) {
    Some(n) => n,
    None => {
        // 对象类型白名单外的形态（FOREIGN TABLE/CONVERSION/STATISTICS/
        // EXTENSION/PUBLICATION/SUBSCRIPTION）本片未译：显式拒绝，不静默丢。
        yyerror(&yyflocs[(5) - 1], "SECURITY LABEL is not supported for this object type");
        YYERROR();
        ast::Node::Empty
    }
};
}
			| SECURITY LABEL opt_provider ON TYPE_P Typename
			  IS security_label
				{
$$ = match crate::dialect::pg::actions::sec_label(
    &mut yyframe,
    3,
    ast::ObjectType::Type,
    6,
    crate::dialect::pg::actions::SecLabelObject::Typnam,
    8,
) {
    Some(n) => n,
    None => {
        // 对象类型白名单外的形态（FOREIGN TABLE/CONVERSION/STATISTICS/
        // EXTENSION/PUBLICATION/SUBSCRIPTION）本片未译：显式拒绝，不静默丢。
        yyerror(&yyflocs[(1) - 1], "SECURITY LABEL is not supported for this object type");
        YYERROR();
        ast::Node::Empty
    }
};
}
			| SECURITY LABEL opt_provider ON DOMAIN_P Typename
			  IS security_label
				{
$$ = match crate::dialect::pg::actions::sec_label(
    &mut yyframe,
    3,
    ast::ObjectType::Domain,
    6,
    crate::dialect::pg::actions::SecLabelObject::Typnam,
    8,
) {
    Some(n) => n,
    None => {
        // 对象类型白名单外的形态（FOREIGN TABLE/CONVERSION/STATISTICS/
        // EXTENSION/PUBLICATION/SUBSCRIPTION）本片未译：显式拒绝，不静默丢。
        yyerror(&yyflocs[(1) - 1], "SECURITY LABEL is not supported for this object type");
        YYERROR();
        ast::Node::Empty
    }
};
}
			| SECURITY LABEL opt_provider ON AGGREGATE aggregate_with_argtypes
			  IS security_label
				{
$$ = match crate::dialect::pg::actions::sec_label(
    &mut yyframe,
    3,
    ast::ObjectType::Aggregate,
    6,
    crate::dialect::pg::actions::SecLabelObject::Node,
    8,
) {
    Some(n) => n,
    None => {
        // 对象类型白名单外的形态（FOREIGN TABLE/CONVERSION/STATISTICS/
        // EXTENSION/PUBLICATION/SUBSCRIPTION）本片未译：显式拒绝，不静默丢。
        yyerror(&yyflocs[(1) - 1], "SECURITY LABEL is not supported for this object type");
        YYERROR();
        ast::Node::Empty
    }
};
}
			| SECURITY LABEL opt_provider ON FUNCTION function_with_argtypes
			  IS security_label
				{
$$ = match crate::dialect::pg::actions::sec_label(
    &mut yyframe,
    3,
    ast::ObjectType::Function,
    6,
    crate::dialect::pg::actions::SecLabelObject::Node,
    8,
) {
    Some(n) => n,
    None => {
        // 对象类型白名单外的形态（FOREIGN TABLE/CONVERSION/STATISTICS/
        // EXTENSION/PUBLICATION/SUBSCRIPTION）本片未译：显式拒绝，不静默丢。
        yyerror(&yyflocs[(1) - 1], "SECURITY LABEL is not supported for this object type");
        YYERROR();
        ast::Node::Empty
    }
};
}
			| SECURITY LABEL opt_provider ON LARGE_P OBJECT_P NumericOnly
			  IS security_label
				{
$$ = match crate::dialect::pg::actions::sec_label(
    &mut yyframe,
    3,
    ast::ObjectType::LargeObject,
    7,
    crate::dialect::pg::actions::SecLabelObject::Node,
    9,
) {
    Some(n) => n,
    None => {
        // 对象类型白名单外的形态（FOREIGN TABLE/CONVERSION/STATISTICS/
        // EXTENSION/PUBLICATION/SUBSCRIPTION）本片未译：显式拒绝，不静默丢。
        yyerror(&yyflocs[(1) - 1], "SECURITY LABEL is not supported for this object type");
        YYERROR();
        ast::Node::Empty
    }
};
}
			| SECURITY LABEL opt_provider ON PROCEDURE function_with_argtypes
			  IS security_label
				{
$$ = match crate::dialect::pg::actions::sec_label(
    &mut yyframe,
    3,
    ast::ObjectType::Procedure,
    6,
    crate::dialect::pg::actions::SecLabelObject::Node,
    8,
) {
    Some(n) => n,
    None => {
        // 对象类型白名单外的形态（FOREIGN TABLE/CONVERSION/STATISTICS/
        // EXTENSION/PUBLICATION/SUBSCRIPTION）本片未译：显式拒绝，不静默丢。
        yyerror(&yyflocs[(1) - 1], "SECURITY LABEL is not supported for this object type");
        YYERROR();
        ast::Node::Empty
    }
};
}
			| SECURITY LABEL opt_provider ON ROUTINE function_with_argtypes
			  IS security_label
				{
$$ = match crate::dialect::pg::actions::sec_label(
    &mut yyframe,
    3,
    ast::ObjectType::Routine,
    6,
    crate::dialect::pg::actions::SecLabelObject::Node,
    8,
) {
    Some(n) => n,
    None => {
        // 对象类型白名单外的形态（FOREIGN TABLE/CONVERSION/STATISTICS/
        // EXTENSION/PUBLICATION/SUBSCRIPTION）本片未译：显式拒绝，不静默丢。
        yyerror(&yyflocs[(1) - 1], "SECURITY LABEL is not supported for this object type");
        YYERROR();
        ast::Node::Empty
    }
};
}
		;

opt_provider:	FOR NonReservedWord_or_Sconst	{
$$ = crate::dialect::pg::actions::str_node(&mut yyframe, 2);
}
				| /* EMPTY */					{
$$ = ast::Node::Empty;
}
		;

security_label:	Sconst				{
$$ = crate::dialect::pg::actions::str_node(&mut yyframe, 1);
}
				| NULL_P			{
$$ = ast::Node::Empty;
}
		;

/*****************************************************************************
 *
 *		QUERY:
 *			fetch/move
 *
 *****************************************************************************/

FetchStmt:	FETCH fetch_args
				{

// C: 					FetchStmt *n = (FetchStmt *) $2;

// C: 					n->ismove = false;
// C: 					$$ = (Node *) n;

$$ = match crate::dialect::pg::actions::fetch_stmt(&mut yyframe, false, 2) {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(2) - 1], "FETCH internal form is not supported");
        YYERROR();
        ast::Node::Empty
    }
};
}
			| MOVE fetch_args
				{

// C: 					FetchStmt *n = (FetchStmt *) $2;

// C: 					n->ismove = true;
// C: 					$$ = (Node *) n;

$$ = match crate::dialect::pg::actions::fetch_stmt(&mut yyframe, true, 2) {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(2) - 1], "MOVE internal form is not supported");
        YYERROR();
        ast::Node::Empty
    }
};
}
		;

fetch_args:	cursor_name
				{

// C: 					FetchStmt *n = makeNode(FetchStmt);

// C: 					n->portalname = $1;
// C: 					n->direction = FETCH_FORWARD;
// C: 					n->howMany = 1;
// C: 					$$ = (Node *) n;

let mut n = ast::FetchStmt::default();
n.portalname = $1;
n.direction = ast::FetchDirection::Forward;
n.how_many = 1;
$$ = ast::Node::FetchStmt(Box::new(n));
}
			| from_in cursor_name
				{

// C: 					FetchStmt *n = makeNode(FetchStmt);

// C: 					n->portalname = $2;
// C: 					n->direction = FETCH_FORWARD;
// C: 					n->howMany = 1;
// C: 					$$ = (Node *) n;

let mut n = ast::FetchStmt::default();
n.portalname = $2;
n.direction = ast::FetchDirection::Forward;
n.how_many = 1;
$$ = ast::Node::FetchStmt(Box::new(n));
}
			| NEXT opt_from_in cursor_name
				{

// C: 					FetchStmt *n = makeNode(FetchStmt);

// C: 					n->portalname = $3;
// C: 					n->direction = FETCH_FORWARD;
// C: 					n->howMany = 1;
// C: 					$$ = (Node *) n;

let mut n = ast::FetchStmt::default();
n.portalname = $3;
n.direction = ast::FetchDirection::Forward;
n.how_many = 1;
$$ = ast::Node::FetchStmt(Box::new(n));
}
			| PRIOR opt_from_in cursor_name
				{

// C: 					FetchStmt *n = makeNode(FetchStmt);

// C: 					n->portalname = $3;
// C: 					n->direction = FETCH_BACKWARD;
// C: 					n->howMany = 1;
// C: 					$$ = (Node *) n;

let mut n = ast::FetchStmt::default();
n.portalname = $3;
n.direction = ast::FetchDirection::Backward;
n.how_many = 1;
$$ = ast::Node::FetchStmt(Box::new(n));
}
			| FIRST_P opt_from_in cursor_name
				{

// C: 					FetchStmt *n = makeNode(FetchStmt);

// C: 					n->portalname = $3;
// C: 					n->direction = FETCH_ABSOLUTE;
// C: 					n->howMany = 1;
// C: 					$$ = (Node *) n;

let mut n = ast::FetchStmt::default();
n.portalname = $3;
n.direction = ast::FetchDirection::Absolute;
n.how_many = 1;
$$ = ast::Node::FetchStmt(Box::new(n));
}
			| LAST_P opt_from_in cursor_name
				{

// C: 					FetchStmt *n = makeNode(FetchStmt);

// C: 					n->portalname = $3;
// C: 					n->direction = FETCH_ABSOLUTE;
// C: 					n->howMany = -1;
// C: 					$$ = (Node *) n;

let mut n = ast::FetchStmt::default();
n.portalname = $3;
n.direction = ast::FetchDirection::Absolute;
n.how_many = -1;
$$ = ast::Node::FetchStmt(Box::new(n));
}
			| ABSOLUTE_P SignedIconst opt_from_in cursor_name
				{

// C: 					FetchStmt *n = makeNode(FetchStmt);

// C: 					n->portalname = $4;
// C: 					n->direction = FETCH_ABSOLUTE;
// C: 					n->howMany = $2;
// C: 					$$ = (Node *) n;

let mut n = ast::FetchStmt::default();
n.portalname = $4;
n.direction = ast::FetchDirection::Absolute;
n.how_many = $2;
$$ = ast::Node::FetchStmt(Box::new(n));
}
			| RELATIVE_P SignedIconst opt_from_in cursor_name
				{

// C: 					FetchStmt *n = makeNode(FetchStmt);

// C: 					n->portalname = $4;
// C: 					n->direction = FETCH_RELATIVE;
// C: 					n->howMany = $2;
// C: 					$$ = (Node *) n;

let mut n = ast::FetchStmt::default();
n.portalname = $4;
n.direction = ast::FetchDirection::Relative;
n.how_many = $2;
$$ = ast::Node::FetchStmt(Box::new(n));
}
			| SignedIconst opt_from_in cursor_name
				{

// C: 					FetchStmt *n = makeNode(FetchStmt);

// C: 					n->portalname = $3;
// C: 					n->direction = FETCH_FORWARD;
// C: 					n->howMany = $1;
// C: 					$$ = (Node *) n;

let mut n = ast::FetchStmt::default();
n.portalname = $3;
n.direction = ast::FetchDirection::Forward;
n.how_many = $1;
$$ = ast::Node::FetchStmt(Box::new(n));
}
			| ALL opt_from_in cursor_name
				{

// C: 					FetchStmt *n = makeNode(FetchStmt);

// C: 					n->portalname = $3;
// C: 					n->direction = FETCH_FORWARD;
// C: 					n->howMany = FETCH_ALL;
// C: 					$$ = (Node *) n;

let mut n = ast::FetchStmt::default();
n.portalname = $3;
n.direction = ast::FetchDirection::Forward;
n.how_many = ast::FETCH_ALL;
$$ = ast::Node::FetchStmt(Box::new(n));
}
			| FORWARD opt_from_in cursor_name
				{

// C: 					FetchStmt *n = makeNode(FetchStmt);

// C: 					n->portalname = $3;
// C: 					n->direction = FETCH_FORWARD;
// C: 					n->howMany = 1;
// C: 					$$ = (Node *) n;

let mut n = ast::FetchStmt::default();
n.portalname = $3;
n.direction = ast::FetchDirection::Forward;
n.how_many = 1;
$$ = ast::Node::FetchStmt(Box::new(n));
}
			| FORWARD SignedIconst opt_from_in cursor_name
				{

// C: 					FetchStmt *n = makeNode(FetchStmt);

// C: 					n->portalname = $4;
// C: 					n->direction = FETCH_FORWARD;
// C: 					n->howMany = $2;
// C: 					$$ = (Node *) n;

let mut n = ast::FetchStmt::default();
n.portalname = $4;
n.direction = ast::FetchDirection::Forward;
n.how_many = $2;
$$ = ast::Node::FetchStmt(Box::new(n));
}
			| FORWARD ALL opt_from_in cursor_name
				{

// C: 					FetchStmt *n = makeNode(FetchStmt);

// C: 					n->portalname = $4;
// C: 					n->direction = FETCH_FORWARD;
// C: 					n->howMany = FETCH_ALL;
// C: 					$$ = (Node *) n;

let mut n = ast::FetchStmt::default();
n.portalname = $4;
n.direction = ast::FetchDirection::Forward;
n.how_many = ast::FETCH_ALL;
$$ = ast::Node::FetchStmt(Box::new(n));
}
			| BACKWARD opt_from_in cursor_name
				{

// C: 					FetchStmt *n = makeNode(FetchStmt);

// C: 					n->portalname = $3;
// C: 					n->direction = FETCH_BACKWARD;
// C: 					n->howMany = 1;
// C: 					$$ = (Node *) n;

let mut n = ast::FetchStmt::default();
n.portalname = $3;
n.direction = ast::FetchDirection::Backward;
n.how_many = 1;
$$ = ast::Node::FetchStmt(Box::new(n));
}
			| BACKWARD SignedIconst opt_from_in cursor_name
				{

// C: 					FetchStmt *n = makeNode(FetchStmt);

// C: 					n->portalname = $4;
// C: 					n->direction = FETCH_BACKWARD;
// C: 					n->howMany = $2;
// C: 					$$ = (Node *) n;

let mut n = ast::FetchStmt::default();
n.portalname = $4;
n.direction = ast::FetchDirection::Backward;
n.how_many = $2;
$$ = ast::Node::FetchStmt(Box::new(n));
}
			| BACKWARD ALL opt_from_in cursor_name
				{

// C: 					FetchStmt *n = makeNode(FetchStmt);

// C: 					n->portalname = $4;
// C: 					n->direction = FETCH_BACKWARD;
// C: 					n->howMany = FETCH_ALL;
// C: 					$$ = (Node *) n;

let mut n = ast::FetchStmt::default();
n.portalname = $4;
n.direction = ast::FetchDirection::Backward;
n.how_many = ast::FETCH_ALL;
$$ = ast::Node::FetchStmt(Box::new(n));
}
		;

from_in:	FROM
			| IN_P
		;

opt_from_in:	from_in
			| /* EMPTY */
		;


/*****************************************************************************
 *
 * GRANT and REVOKE statements
 *
 *****************************************************************************/

GrantStmt:	GRANT privileges ON privilege_target TO grantee_list
			opt_grant_grant_option opt_granted_by
				{
$$ = crate::dialect::pg::actions::grant_stmt(&mut yyframe, true, false, Some(7), 2, 4, 6, Some(8), None, false);
}
		;

RevokeStmt:
			REVOKE privileges ON privilege_target
			FROM grantee_list opt_granted_by opt_drop_behavior
				{
$$ = crate::dialect::pg::actions::grant_stmt(&mut yyframe, false, false, None, 2, 4, 6, Some(7), Some(8), false);
}
			| REVOKE GRANT OPTION FOR privileges ON privilege_target
			FROM grantee_list opt_granted_by opt_drop_behavior
				{
$$ = crate::dialect::pg::actions::grant_stmt(&mut yyframe, false, true, None, 5, 7, 9, Some(10), Some(11), false);
}
		;


/*
 * Privilege names are represented as strings; the validity of the privilege
 * names gets checked at execution.  This is a bit annoying but we have little
 * choice because of the syntactic conflict with lists of role names in
 * GRANT/REVOKE.  What's more, we have to call out in the "privilege"
 * production any reserved keywords that need to be usable as privilege names.
 */

/* either ALL [PRIVILEGES] or a list of individual privileges */
privileges: privilege_list
				{
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 1);
}
			| ALL
				{
$$ = Vec::new();
}
			| ALL PRIVILEGES
				{
$$ = Vec::new();
}
			| ALL '(' columnList ')'
				{
$$ = vec![crate::dialect::pg::actions::privilege_all_cols(&mut yyframe, 3)];
}
			| ALL PRIVILEGES '(' columnList ')'
				{
$$ = vec![crate::dialect::pg::actions::privilege_all_cols(&mut yyframe, 4)];
}
		;

privilege_list:	privilege							{
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| privilege_list ',' privilege			{
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

privilege:	SELECT opt_column_list
			{
$$ = crate::dialect::pg::actions::privilege(&mut yyframe, 1, true, Some(2));
}
		| REFERENCES opt_column_list
			{
$$ = crate::dialect::pg::actions::privilege(&mut yyframe, 1, true, Some(2));
}
		| CREATE opt_column_list
			{
$$ = crate::dialect::pg::actions::privilege(&mut yyframe, 1, true, Some(2));
}
		| ALTER SYSTEM_P
			{
$$ = crate::dialect::pg::actions::privilege_alter_system();
}
		| ColId opt_column_list
			{
$$ = crate::dialect::pg::actions::privilege(&mut yyframe, 1, false, Some(2));
}
		;

parameter_name_list:
		parameter_name
			{
$$ = vec![crate::dialect::pg::actions::str_node(&mut yyframe, 1)];
}
		| parameter_name_list ',' parameter_name
			{
$$ = crate::dialect::pg::actions::list_push_str(&mut yyframe, 1, 3);
}
		;

parameter_name:
		ColId
			{
$$ = crate::dialect::pg::actions::take_str(&mut yyframe, 1);
}
		| parameter_name '.' ColId
			{
$$ = crate::dialect::pg::actions::parameter_name_qual(&mut yyframe, 1, 3);
}
		;


/* Don't bother trying to fold the first two rules into one using
 * opt_table.  You're going to get conflicts.
 */
privilege_target:
			qualified_name_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::Object, ast::ObjectType::Table, Some(1));
}
			| TABLE qualified_name_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::Object, ast::ObjectType::Table, Some(2));
}
			| SEQUENCE qualified_name_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::Object, ast::ObjectType::Sequence, Some(2));
}
			| FOREIGN DATA_P WRAPPER name_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::Object, ast::ObjectType::Fdw, Some(4));
}
			| FOREIGN SERVER name_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::Object, ast::ObjectType::ForeignServer, Some(3));
}
			| FUNCTION function_with_argtypes_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::Object, ast::ObjectType::Function, Some(2));
}
			| PROCEDURE function_with_argtypes_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::Object, ast::ObjectType::Procedure, Some(2));
}
			| ROUTINE function_with_argtypes_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::Object, ast::ObjectType::Routine, Some(2));
}
			| DATABASE name_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::Object, ast::ObjectType::Database, Some(2));
}
			| DOMAIN_P any_name_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::Object, ast::ObjectType::Domain, Some(2));
}
			| LANGUAGE name_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::Object, ast::ObjectType::Language, Some(2));
}
			| LARGE_P OBJECT_P NumericOnly_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::Object, ast::ObjectType::LargeObject, Some(3));
}
			| PARAMETER parameter_name_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::Object, ast::ObjectType::ParameterAcl, Some(2));
}
			| SCHEMA name_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::Object, ast::ObjectType::Schema, Some(2));
}
			| TABLESPACE name_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::Object, ast::ObjectType::Tablespace, Some(2));
}
			| TYPE_P any_name_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::Object, ast::ObjectType::Type, Some(2));
}
			| ALL TABLES IN_P SCHEMA name_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::AllInSchema, ast::ObjectType::Table, Some(5));
}
			| ALL SEQUENCES IN_P SCHEMA name_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::AllInSchema, ast::ObjectType::Sequence, Some(5));
}
			| ALL FUNCTIONS IN_P SCHEMA name_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::AllInSchema, ast::ObjectType::Function, Some(5));
}
			| ALL PROCEDURES IN_P SCHEMA name_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::AllInSchema, ast::ObjectType::Procedure, Some(5));
}
			| ALL ROUTINES IN_P SCHEMA name_list
				{
$$ = crate::dialect::pg::actions::priv_target(&mut yyframe, ast::GrantTargetType::AllInSchema, ast::ObjectType::Routine, Some(5));
}
		;


grantee_list:
			grantee									{
$$ = crate::dialect::pg::actions::grantee_list1(&mut yyframe, 1);
}
			| grantee_list ',' grantee				{
$$ = crate::dialect::pg::actions::grantee_list_push(&mut yyframe, 1, 3);
}
		;

grantee:
			RoleSpec								{
$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 1);
}
			| GROUP_P RoleSpec						{
$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 2);
}
		;


opt_grant_grant_option:
			WITH GRANT OPTION {
$$ = true;
}
			| /*EMPTY*/ {
$$ = false;
}
		;

/*****************************************************************************
 *
 * GRANT and REVOKE ROLE statements
 *
 *****************************************************************************/

GrantRoleStmt:
			GRANT privilege_list TO role_list opt_granted_by
				{
$$ = crate::dialect::pg::actions::grant_role_stmt(&mut yyframe, true, 2, 4, None, None, -1, Some(5), None);
}
		  | GRANT privilege_list TO role_list WITH grant_role_opt_list opt_granted_by
				{
$$ = crate::dialect::pg::actions::grant_role_stmt(&mut yyframe, true, 2, 4, Some(6), None, -1, Some(7), None);
}
		;

RevokeRoleStmt:
			REVOKE privilege_list FROM role_list opt_granted_by opt_drop_behavior
				{
$$ = crate::dialect::pg::actions::grant_role_stmt(&mut yyframe, false, 2, 4, None, None, -1, Some(5), Some(6));
}
			| REVOKE ColId OPTION FOR privilege_list FROM role_list opt_granted_by opt_drop_behavior
				{
$$ = crate::dialect::pg::actions::grant_role_stmt(&mut yyframe, false, 5, 7, None, Some(2), yyflocs[(2) - 1].first as i32, Some(8), Some(9));
}
		;

grant_role_opt_list:
			grant_role_opt_list ',' grant_role_opt	{
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
			| grant_role_opt						{
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
		;

grant_role_opt:
		ColLabel grant_role_opt_value
			{
$$ = crate::dialect::pg::actions::grant_role_opt(&mut yyframe, 1, 2, yyflocs[(1) - 1].first as i32);
}
		;

grant_role_opt_value:
		OPTION			{
$$ = ast::make_boolean(true);
}
		| TRUE_P		{
$$ = ast::make_boolean(true);
}
		| FALSE_P		{
$$ = ast::make_boolean(false);
}
		;

opt_granted_by: GRANTED BY RoleSpec						{
$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 3);
}
			| /*EMPTY*/									{
$$ = ast::Node::Empty;
}
		;

/*****************************************************************************
 *
 * ALTER DEFAULT PRIVILEGES statement
 *
 *****************************************************************************/

AlterDefaultPrivilegesStmt:
			ALTER DEFAULT PRIVILEGES DefACLOptionList DefACLAction
				{
$$ = crate::dialect::pg::actions::alter_default_privileges(&mut yyframe, 4, 5);
}
		;

DefACLOptionList:
			DefACLOptionList DefACLOption			{
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
			| /* EMPTY */							{
$$ = Vec::new();
}
		;

DefACLOption:
			IN_P SCHEMA name_list
				{
$$ = crate::dialect::pg::actions::def_elem_list(&mut yyframe, "schemas", 3, yyflocs[(1) - 1].first as i32);
}
			| FOR ROLE role_list
				{
$$ = crate::dialect::pg::actions::def_elem_list(&mut yyframe, "roles", 3, yyflocs[(1) - 1].first as i32);
}
			| FOR USER role_list
				{
$$ = crate::dialect::pg::actions::def_elem_list(&mut yyframe, "roles", 3, yyflocs[(1) - 1].first as i32);
}
		;

/*
 * This should match GRANT/REVOKE, except that individual target objects
 * are not mentioned and we only allow a subset of object types.
 */
DefACLAction:
			GRANT privileges ON defacl_privilege_target TO grantee_list
			opt_grant_grant_option
				{
$$ = crate::dialect::pg::actions::grant_stmt(&mut yyframe, true, false, Some(7), 2, 4, 6, None, None, true);
}
			| REVOKE privileges ON defacl_privilege_target
			FROM grantee_list opt_drop_behavior
				{
$$ = crate::dialect::pg::actions::grant_stmt(&mut yyframe, false, false, None, 2, 4, 6, None, Some(7), true);
}
			| REVOKE GRANT OPTION FOR privileges ON defacl_privilege_target
			FROM grantee_list opt_drop_behavior
				{
$$ = crate::dialect::pg::actions::grant_stmt(&mut yyframe, false, true, None, 5, 7, 9, None, Some(10), true);
}
		;

defacl_privilege_target:
			TABLES			{
$$ = ast::ObjectType::Table;
}
			| FUNCTIONS		{
$$ = ast::ObjectType::Function;
}
			| ROUTINES		{
$$ = ast::ObjectType::Function;
}
			| SEQUENCES		{
$$ = ast::ObjectType::Sequence;
}
			| TYPES_P		{
$$ = ast::ObjectType::Type;
}
			| SCHEMAS		{
$$ = ast::ObjectType::Schema;
}
		;


/*****************************************************************************
 *
 *		QUERY: CREATE INDEX
 *
 * Note: we cannot put TABLESPACE clause after WHERE clause unless we are
 * willing to make TABLESPACE a fully reserved word.
 *****************************************************************************/

IndexStmt:	CREATE opt_unique INDEX opt_concurrently opt_single_name
			ON relation_expr access_method_clause '(' index_params ')'
			opt_include opt_unique_null_treatment opt_reloptions OptTableSpace where_clause
				{

// C: 					IndexStmt *n = makeNode(IndexStmt);

// C: 					n->unique = $2;
// C: 					n->concurrent = $4;
// C: 					n->idxname = $5;
// C: 					n->relation = $7;
// C: 					n->accessMethod = $8;
// C: 					n->indexParams = $10;
// C: 					n->indexIncludingParams = $12;
// C: 					n->nulls_not_distinct = !$13;
// C: 					n->options = $14;
// C: 					n->tableSpace = $15;
// C: 					n->whereClause = $16;
// C: 					n->excludeOpNames = NIL;
// C: 					n->idxcomment = NULL;
// C: 					n->indexOid = InvalidOid;
// C: 					n->oldNumber = InvalidRelFileNumber;
// C: 					n->oldCreateSubid = InvalidSubTransactionId;
// C: 					n->oldFirstRelfilelocatorSubid = InvalidSubTransactionId;
// C: 					n->primary = false;
// C: 					n->isconstraint = false;
// C: 					n->deferrable = false;
// C: 					n->initdeferred = false;
// C: 					n->transformed = false;
// C: 					n->if_not_exists = false;
// C: 					n->reset_default_tblspc = false;
// C: 					$$ = (Node *) n;
let idxname: String = $5;
let access_method: String = $8;
let nulls_distinct: bool = $13;
let table_space: String = $15;
let where_clause: ast::Node = $16;
let params = match ast::index_elems_from_nodes($10) {
    Some(p) => p,
    None => {
        yyerror(&yyflocs[(10) - 1], "index element is not supported");
        YYERROR();
        Vec::new()
    }
};
let including = match ast::index_elems_from_nodes($12) {
    Some(p) => p,
    None => {
        yyerror(&yyflocs[(12) - 1], "index INCLUDE element is not supported");
        YYERROR();
        Vec::new()
    }
};
let mut n = ast::IndexStmt::default();
n.unique = $2;
n.concurrent = $4;
n.idxname = if idxname.is_empty() { None } else { Some(idxname) };
n.relation = *$7;
n.access_method = Some(access_method);
n.index_params = params;
n.index_including_params = including;
n.nulls_not_distinct = !nulls_distinct;
n.options = $14;
n.table_space = if table_space.is_empty() { None } else { Some(table_space) };
n.where_clause = Box::new(where_clause);
n.exclude_op_names = Vec::new();
n.idxcomment = None;
n.index_oid = 0;
n.old_number = 0;
n.old_create_subid = 0;
n.old_first_relfilelocator_subid = 0;
n.primary = false;
n.isconstraint = false;
n.deferrable = false;
n.initdeferred = false;
n.transformed = false;
n.if_not_exists = false;
n.reset_default_tblspc = false;
$$ = ast::Node::IndexStmt(Box::new(n));
}
			| CREATE opt_unique INDEX opt_concurrently IF_P NOT EXISTS name
			ON relation_expr access_method_clause '(' index_params ')'
			opt_include opt_unique_null_treatment opt_reloptions OptTableSpace where_clause
				{

// C: 					IndexStmt *n = makeNode(IndexStmt);

// C: 					n->unique = $2;
// C: 					n->concurrent = $4;
// C: 					n->idxname = $8;
// C: 					n->relation = $10;
// C: 					n->accessMethod = $11;
// C: 					n->indexParams = $13;
// C: 					n->indexIncludingParams = $15;
// C: 					n->nulls_not_distinct = !$16;
// C: 					n->options = $17;
// C: 					n->tableSpace = $18;
// C: 					n->whereClause = $19;
// C: 					n->excludeOpNames = NIL;
// C: 					n->idxcomment = NULL;
// C: 					n->indexOid = InvalidOid;
// C: 					n->oldNumber = InvalidRelFileNumber;
// C: 					n->oldCreateSubid = InvalidSubTransactionId;
// C: 					n->oldFirstRelfilelocatorSubid = InvalidSubTransactionId;
// C: 					n->primary = false;
// C: 					n->isconstraint = false;
// C: 					n->deferrable = false;
// C: 					n->initdeferred = false;
// C: 					n->transformed = false;
// C: 					n->if_not_exists = true;
// C: 					n->reset_default_tblspc = false;
// C: 					$$ = (Node *) n;
let idxname: String = $8;
let access_method: String = $11;
let nulls_distinct: bool = $16;
let table_space: String = $18;
let where_clause: ast::Node = $19;
let params = match ast::index_elems_from_nodes($13) {
    Some(p) => p,
    None => {
        yyerror(&yyflocs[(13) - 1], "index element is not supported");
        YYERROR();
        Vec::new()
    }
};
let including = match ast::index_elems_from_nodes($15) {
    Some(p) => p,
    None => {
        yyerror(&yyflocs[(15) - 1], "index INCLUDE element is not supported");
        YYERROR();
        Vec::new()
    }
};
let mut n = ast::IndexStmt::default();
n.unique = $2;
n.concurrent = $4;
n.idxname = if idxname.is_empty() { None } else { Some(idxname) };
n.relation = *$10;
n.access_method = Some(access_method);
n.index_params = params;
n.index_including_params = including;
n.nulls_not_distinct = !nulls_distinct;
n.options = $17;
n.table_space = if table_space.is_empty() { None } else { Some(table_space) };
n.where_clause = Box::new(where_clause);
n.exclude_op_names = Vec::new();
n.idxcomment = None;
n.index_oid = 0;
n.old_number = 0;
n.old_create_subid = 0;
n.old_first_relfilelocator_subid = 0;
n.primary = false;
n.isconstraint = false;
n.deferrable = false;
n.initdeferred = false;
n.transformed = false;
n.if_not_exists = true;
n.reset_default_tblspc = false;
$$ = ast::Node::IndexStmt(Box::new(n));
}
		;

opt_unique:
			UNIQUE									{
// C:  $$ = true;
$$ = true;
}
			| /*EMPTY*/								{
// C:  $$ = false;
$$ = false;
}
		;

access_method_clause:
			USING name								{
// C:  $$ = $2;
$$ = $2;
}
			| /*EMPTY*/								{
// C:  $$ = DEFAULT_INDEX_TYPE;
$$ = String::from("btree");
}
		;

index_params:	index_elem							{
// C:  $$ = list_make1($1);
$$ = vec![ast::Node::IndexElem($1)];
}
			| index_params ',' index_elem			{
// C:  $$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
list.push(ast::Node::IndexElem($3));
$$ = list;
}
		;


index_elem_options:
	opt_collate opt_qualified_name opt_asc_desc opt_nulls_order
		{

// C: 			$$ = makeNode(IndexElem);
// C: 			$$->name = NULL;
// C: 			$$->expr = NULL;
// C: 			$$->indexcolname = NULL;
// C: 			$$->collation = $1;
// C: 			$$->opclass = $2;
// C: 			$$->opclassopts = NIL;
// C: 			$$->ordering = $3;
// C: 			$$->nulls_ordering = $4;
let ordering_code: i64 = $3;
let nulls_code: i64 = $4;
let mut e = Box::<ast::IndexElem>::default();
e.name = None;
e.expr = Box::new(ast::Node::Empty);
e.indexcolname = None;
e.collation = $1;
e.opclass = $2;
e.opclassopts = Vec::new();
e.ordering = ast::SortByDir::from_code(ordering_code);
e.nulls_ordering = ast::SortByNulls::from_code(nulls_code);
$$ = e;
}
	| opt_collate any_name reloptions opt_asc_desc opt_nulls_order
		{

// C: 			$$ = makeNode(IndexElem);
// C: 			$$->name = NULL;
// C: 			$$->expr = NULL;
// C: 			$$->indexcolname = NULL;
// C: 			$$->collation = $1;
// C: 			$$->opclass = $2;
// C: 			$$->opclassopts = $3;
// C: 			$$->ordering = $4;
// C: 			$$->nulls_ordering = $5;
$$ = crate::dialect::pg::actions::index_elem_options_with_opts(&mut yyframe, 1, 2, 3, 4, 5);
}
	;

/*
 * Index attributes can be either simple column references, or arbitrary
 * expressions in parens.  For backwards-compatibility reasons, we allow
 * an expression that's just a function call to be written without parens.
 */
index_elem: ColId index_elem_options
				{

// C: 					$$ = $2;
// C: 					$$->name = $1;
let mut e = $2;
e.name = Some($1);
$$ = e;
}
			| func_expr_windowless index_elem_options
				{

// C: 					$$ = $2;
// C: 					$$->expr = $1;
let expr: ast::Node = $1;
let mut e = $2;
e.expr = Box::new(expr);
$$ = e;
}
			| '(' a_expr ')' index_elem_options
				{

// C: 					$$ = $4;
// C: 					$$->expr = $2;
let expr: ast::Node = $2;
let mut e = $4;
e.expr = Box::new(expr);
$$ = e;
}
		;

opt_include:		INCLUDE '(' index_including_params ')'			{
// C:  $$ = $3;
$$ = $3;
}
			 |		/* EMPTY */						{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

index_including_params:	index_elem						{
// C:  $$ = list_make1($1);
$$ = vec![ast::Node::IndexElem($1)];
}
			| index_including_params ',' index_elem		{
// C:  $$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
list.push(ast::Node::IndexElem($3));
$$ = list;
}
		;

opt_collate: COLLATE any_name						{
// C:  $$ = $2;
$$ = $2;
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;


opt_asc_desc: ASC							{
// C:  $$ = SORTBY_ASC;
$$ = ast::SortByDir::Asc.code();
}
			| DESC							{
// C:  $$ = SORTBY_DESC;
$$ = ast::SortByDir::Desc.code();
}
			| /*EMPTY*/						{
// C:  $$ = SORTBY_DEFAULT;
$$ = ast::SortByDir::Default.code();
}
		;

opt_nulls_order: NULLS_LA FIRST_P			{
// C:  $$ = SORTBY_NULLS_FIRST;
$$ = ast::SortByNulls::First.code();
}
			| NULLS_LA LAST_P				{
// C:  $$ = SORTBY_NULLS_LAST;
$$ = ast::SortByNulls::Last.code();
}
			| /*EMPTY*/						{
// C:  $$ = SORTBY_NULLS_DEFAULT;
$$ = ast::SortByNulls::Default.code();
}
		;


/*****************************************************************************
 *
 *		QUERY:
 *				create [or replace] function <fname>
 *						[(<type-1> { , <type-n>})]
 *						returns <type-r>
 *						as <filename or code in language as appropriate>
 *						language <lang> [with parameters]
 *
 *****************************************************************************/

CreateFunctionStmt:
			CREATE opt_or_replace FUNCTION func_name func_args_with_defaults
			RETURNS func_return opt_createfunc_opt_list opt_routine_body
				{

// C: 					CreateFunctionStmt *n = makeNode(CreateFunctionStmt);

// C: 					n->is_procedure = false;
// C: 					n->replace = $2;
// C: 					n->funcname = $4;
// C: 					n->parameters = $5;
// C: 					n->returnType = $7;
// C: 					n->options = $8;
// C: 					n->sql_body = $9;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_function(&mut yyframe, 2, 4, 5, Some(7), 8, 9, false);
}
			| CREATE opt_or_replace FUNCTION func_name func_args_with_defaults
			  RETURNS TABLE '(' table_func_column_list ')' opt_createfunc_opt_list opt_routine_body
				{

// C: 					CreateFunctionStmt *n = makeNode(CreateFunctionStmt);

// C: 					n->is_procedure = false;
// C: 					n->replace = $2;
// C: 					n->funcname = $4;
// C: 					n->parameters = mergeTableFuncParameters($5, $9);
// C: 					n->returnType = TableFuncTypeName($9);
// C: 					n->returnType->location = @7;
// C: 					n->options = $11;
// C: 					n->sql_body = $12;
// C: 					$$ = (Node *) n;

match crate::dialect::pg::actions::create_table_function(&mut yyframe, 2, 4, 5, 9, 11, 12, @7.first as i32) {
    Ok(n) => { $$ = n; }
    Err(msg) => { yyerror(&yyflocs[(5) - 1], msg); YYERROR(); $$ = ast::Node::Empty; }
}
}
			| CREATE opt_or_replace FUNCTION func_name func_args_with_defaults
			  opt_createfunc_opt_list opt_routine_body
				{

// C: 					CreateFunctionStmt *n = makeNode(CreateFunctionStmt);

// C: 					n->is_procedure = false;
// C: 					n->replace = $2;
// C: 					n->funcname = $4;
// C: 					n->parameters = $5;
// C: 					n->returnType = NULL;
// C: 					n->options = $6;
// C: 					n->sql_body = $7;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_function(&mut yyframe, 2, 4, 5, None, 6, 7, false);
}
			| CREATE opt_or_replace PROCEDURE func_name func_args_with_defaults
			  opt_createfunc_opt_list opt_routine_body
				{

// C: 					CreateFunctionStmt *n = makeNode(CreateFunctionStmt);

// C: 					n->is_procedure = true;
// C: 					n->replace = $2;
// C: 					n->funcname = $4;
// C: 					n->parameters = $5;
// C: 					n->returnType = NULL;
// C: 					n->options = $6;
// C: 					n->sql_body = $7;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_function(&mut yyframe, 2, 4, 5, None, 6, 7, true);
}
		;

opt_or_replace:
			OR REPLACE								{
// C:  $$ = true;
$$ = true;
}
			| /*EMPTY*/								{
// C:  $$ = false;
$$ = false;
}
		;

func_args:	'(' func_args_list ')'					{
// C:  $$ = $2;
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 2);
}
			| '(' ')'								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

func_args_list:
			func_arg								{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| func_args_list ',' func_arg			{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

function_with_argtypes_list:
			function_with_argtypes					{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| function_with_argtypes_list ',' function_with_argtypes
													{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

function_with_argtypes:
			func_name func_args
				{

// C: 					ObjectWithArgs *n = makeNode(ObjectWithArgs);

// C: 					n->objname = $1;
// C: 					n->objargs = extractArgTypes($2);
// C: 					n->objfuncargs = $2;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::func_with_argtypes(&mut yyframe, 1, 2);
}
			/*
			 * Because of reduce/reduce conflicts, we can't use func_name
			 * below, but we can write it out the long way, which actually
			 * allows more cases.
			 */
			| type_func_name_keyword
				{

// C: 					ObjectWithArgs *n = makeNode(ObjectWithArgs);

// C: 					n->objname = list_make1(makeString(pstrdup($1)));
// C: 					n->args_unspecified = true;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::func_with_argtypes_name(&mut yyframe, 1, true);
}
			| ColId
				{

// C: 					ObjectWithArgs *n = makeNode(ObjectWithArgs);

// C: 					n->objname = list_make1(makeString($1));
// C: 					n->args_unspecified = true;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::func_with_argtypes_name(&mut yyframe, 1, false);
}
			| ColId indirection
				{

// C: 					ObjectWithArgs *n = makeNode(ObjectWithArgs);

// C: 					n->objname = check_func_name(lcons(makeString($1), $2),
// C: 												  yyscanner);
// C: 					n->args_unspecified = true;
// C: 					$$ = n;

match crate::dialect::pg::actions::func_with_argtypes_ind(&mut yyframe, 1, 2) {
    Ok(n) => { $$ = n; }
    Err(msg) => { yyerror(&yyflocs[(2) - 1], msg); YYERROR(); $$ = ast::Node::Empty; }
}
}
		;

/*
 * func_args_with_defaults is separate because we only want to accept
 * defaults in CREATE FUNCTION, not in ALTER etc.
 */
func_args_with_defaults:
		'(' func_args_with_defaults_list ')'		{
// C:  $$ = $2;
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 2);
}
		| '(' ')'									{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

func_args_with_defaults_list:
		func_arg_with_default						{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
		| func_args_with_defaults_list ',' func_arg_with_default
													{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

/*
 * The style with arg_class first is SQL99 standard, but Oracle puts
 * param_name first; accept both since it's likely people will try both
 * anyway.  Don't bother trying to save productions by letting arg_class
 * have an empty alternative ... you'll get shift/reduce conflicts.
 *
 * We can catch over-specified arguments here if we want to,
 * but for now better to silently swallow typmod, etc.
 * - thomas 2000-03-22
 */
func_arg:
			arg_class param_name func_type
				{

// C: 					FunctionParameter *n = makeNode(FunctionParameter);

// C: 					n->name = $2;
// C: 					n->argType = $3;
// C: 					n->mode = $1;
// C: 					n->defexpr = NULL;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::func_arg(&mut yyframe, Some(1), Some(2), 3);
}
			| param_name arg_class func_type
				{

// C: 					FunctionParameter *n = makeNode(FunctionParameter);

// C: 					n->name = $1;
// C: 					n->argType = $3;
// C: 					n->mode = $2;
// C: 					n->defexpr = NULL;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::func_arg(&mut yyframe, Some(2), Some(1), 3);
}
			| param_name func_type
				{

// C: 					FunctionParameter *n = makeNode(FunctionParameter);

// C: 					n->name = $1;
// C: 					n->argType = $2;
// C: 					n->mode = FUNC_PARAM_DEFAULT;
// C: 					n->defexpr = NULL;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::func_arg(&mut yyframe, None, Some(1), 2);
}
			| arg_class func_type
				{

// C: 					FunctionParameter *n = makeNode(FunctionParameter);

// C: 					n->name = NULL;
// C: 					n->argType = $2;
// C: 					n->mode = $1;
// C: 					n->defexpr = NULL;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::func_arg(&mut yyframe, Some(1), None, 2);
}
			| func_type
				{

// C: 					FunctionParameter *n = makeNode(FunctionParameter);

// C: 					n->name = NULL;
// C: 					n->argType = $1;
// C: 					n->mode = FUNC_PARAM_DEFAULT;
// C: 					n->defexpr = NULL;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::func_arg(&mut yyframe, None, None, 1);
}
		;

/* INOUT is SQL99 standard, IN OUT is for Oracle compatibility */
arg_class:	IN_P								{
// C:  $$ = FUNC_PARAM_IN;
$$ = ast::FunctionParameterMode::In.code();
}
			| OUT_P								{
// C:  $$ = FUNC_PARAM_OUT;
$$ = ast::FunctionParameterMode::Out.code();
}
			| INOUT								{
// C:  $$ = FUNC_PARAM_INOUT;
$$ = ast::FunctionParameterMode::InOut.code();
}
			| IN_P OUT_P						{
// C:  $$ = FUNC_PARAM_INOUT;
$$ = ast::FunctionParameterMode::InOut.code();
}
			| VARIADIC							{
// C:  $$ = FUNC_PARAM_VARIADIC;
$$ = ast::FunctionParameterMode::Variadic.code();
}
		;

/*
 * Ideally param_name should be ColId, but that causes too many conflicts.
 */
param_name:	type_function_name
		;

func_return:
			func_type
				{

// C: 					/* We can catch over-specified results here if we want to,
// C: 					 * but for now better to silently swallow typmod, etc.
// C: 					 * - thomas 2000-03-22
// C: 					 */
// C: 					$$ = $1;

$$ = crate::dialect::pg::actions::take_typnam(&mut yyframe, 1);
}
		;

/*
 * We would like to make the %TYPE productions here be ColId attrs etc,
 * but that causes reduce/reduce conflicts.  type_function_name
 * is next best choice.
 */
func_type:	Typename								{
// C:  $$ = $1;
$$ = crate::dialect::pg::actions::take_typnam(&mut yyframe, 1);
}
			| type_function_name attrs '%' TYPE_P
				{

// C: 					$$ = makeTypeNameFromNameList(lcons(makeString($1), $2));
// C: 					$$->pct_type = true;
// C: 					$$->location = @1;

$$ = crate::dialect::pg::actions::func_type_pct(&mut yyframe, 1, 2, false, @1.first as i32);
}
			| SETOF type_function_name attrs '%' TYPE_P
				{

// C: 					$$ = makeTypeNameFromNameList(lcons(makeString($2), $3));
// C: 					$$->pct_type = true;
// C: 					$$->setof = true;
// C: 					$$->location = @2;

$$ = crate::dialect::pg::actions::func_type_pct(&mut yyframe, 2, 3, true, @2.first as i32);
}
		;

func_arg_with_default:
		func_arg
				{

// C: 					$$ = $1;

$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 1);
}
		| func_arg DEFAULT a_expr
				{

// C: 					$$ = $1;
// C: 					$$->defexpr = $3;

$$ = crate::dialect::pg::actions::func_arg_with_default(&mut yyframe, 1, 3);
}
		| func_arg '=' a_expr
				{

// C: 					$$ = $1;
// C: 					$$->defexpr = $3;

$$ = crate::dialect::pg::actions::func_arg_with_default(&mut yyframe, 1, 3);
}
		;

/* Aggregate args can be most things that function args can be */
aggr_arg:	func_arg
				{

// C: 					if (!($1->mode == FUNC_PARAM_DEFAULT ||
// C: 						  $1->mode == FUNC_PARAM_IN ||
// C: 						  $1->mode == FUNC_PARAM_VARIADIC))
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_FEATURE_NOT_SUPPORTED),
// C: 								 errmsg("aggregates cannot have output arguments"),
// C: 								 parser_errposition(@1)));
// C: 					$$ = $1;

match crate::dialect::pg::actions::aggr_arg(&mut yyframe, 1) {
    Ok(n) => { $$ = n; }
    Err(msg) => { yyerror(&yyflocs[(1) - 1], msg); YYERROR(); $$ = ast::Node::Empty; }
}
}
		;

/*
 * The SQL standard offers no guidance on how to declare aggregate argument
 * lists, since it doesn't have CREATE AGGREGATE etc.  We accept these cases:
 *
 * (*)									- normal agg with no args
 * (aggr_arg,...)						- normal agg with args
 * (ORDER BY aggr_arg,...)				- ordered-set agg with no direct args
 * (aggr_arg,... ORDER BY aggr_arg,...)	- ordered-set agg with direct args
 *
 * The zero-argument case is spelled with '*' for consistency with COUNT(*).
 *
 * An additional restriction is that if the direct-args list ends in a
 * VARIADIC item, the ordered-args list must contain exactly one item that
 * is also VARIADIC with the same type.  This allows us to collapse the two
 * VARIADIC items into one, which is necessary to represent the aggregate in
 * pg_proc.  We check this at the grammar stage so that we can return a list
 * in which the second VARIADIC item is already discarded, avoiding extra work
 * in cases such as DROP AGGREGATE.
 *
 * The return value of this production is a two-element list, in which the
 * first item is a sublist of FunctionParameter nodes (with any duplicate
 * VARIADIC item already dropped, as per above) and the second is an Integer
 * node, containing -1 if there was no ORDER BY and otherwise the number
 * of argument declarations before the ORDER BY.  (If this number is equal
 * to the first sublist's length, then we dropped a duplicate VARIADIC item.)
 * This representation is passed as-is to CREATE AGGREGATE; for operations
 * on existing aggregates, we can just apply extractArgTypes to the first
 * sublist.
 */
aggr_args:	'(' '*' ')'
				{

// C: 					$$ = list_make2(NIL, makeInteger(-1));

$$ = crate::dialect::pg::actions::aggr_args_star();
}
			| '(' aggr_args_list ')'
				{

// C: 					$$ = list_make2($2, makeInteger(-1));

$$ = crate::dialect::pg::actions::aggr_args_plain(&mut yyframe, 2);
}
			| '(' ORDER BY aggr_args_list ')'
				{

// C: 					$$ = list_make2($4, makeInteger(0));

$$ = crate::dialect::pg::actions::aggr_args_ordered_only(&mut yyframe, 4);
}
			| '(' aggr_args_list ORDER BY aggr_args_list ')'
				{

// C: 					/* this is the only case requiring consistency checking */
// C: 					$$ = makeOrderedSetArgs($2, $5, yyscanner);

match crate::dialect::pg::actions::make_ordered_set_args(&mut yyframe, 2, 5) {
    Ok(l) => { $$ = l; }
    Err(msg) => { yyerror(&yyflocs[(5) - 1], msg); YYERROR(); $$ = Vec::new(); }
}
}
		;

aggr_args_list:
			aggr_arg								{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| aggr_args_list ',' aggr_arg			{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

aggregate_with_argtypes:
			func_name aggr_args
				{

// C: 					ObjectWithArgs *n = makeNode(ObjectWithArgs);

// C: 					n->objname = $1;
// C: 					n->objargs = extractAggrArgTypes($2);
// C: 					n->objfuncargs = (List *) linitial($2);
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::aggr_with_argtypes(&mut yyframe, 1, 2);
}
		;

aggregate_with_argtypes_list:
			aggregate_with_argtypes					{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| aggregate_with_argtypes_list ',' aggregate_with_argtypes
													{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

opt_createfunc_opt_list:
			createfunc_opt_list
			| /*EMPTY*/ {
// C:  $$ = NIL;
$$ = Vec::new();
}
	;

createfunc_opt_list:
			/* Must be at least one to prevent conflict */
			createfunc_opt_item						{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| createfunc_opt_list createfunc_opt_item {
// C:  $$ = lappend($1, $2);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
	;

/*
 * Options common to both CREATE FUNCTION and ALTER FUNCTION
 */
common_func_opt_item:
			CALLED ON NULL_P INPUT_P
				{

// C: 					$$ = makeDefElem("strict", (Node *) makeBoolean(false), @1);

$$ = crate::dialect::pg::actions::copy_bool_option("strict", false, @1.first as i32);
}
			| RETURNS NULL_P ON NULL_P INPUT_P
				{

// C: 					$$ = makeDefElem("strict", (Node *) makeBoolean(true), @1);

$$ = crate::dialect::pg::actions::copy_bool_option("strict", true, @1.first as i32);
}
			| STRICT_P
				{

// C: 					$$ = makeDefElem("strict", (Node *) makeBoolean(true), @1);

$$ = crate::dialect::pg::actions::copy_bool_option("strict", true, @1.first as i32);
}
			| IMMUTABLE
				{

// C: 					$$ = makeDefElem("volatility", (Node *) makeString("immutable"), @1);

$$ = crate::dialect::pg::actions::copy_flag_option("volatility", "immutable", @1.first as i32);
}
			| STABLE
				{

// C: 					$$ = makeDefElem("volatility", (Node *) makeString("stable"), @1);

$$ = crate::dialect::pg::actions::copy_flag_option("volatility", "stable", @1.first as i32);
}
			| VOLATILE
				{

// C: 					$$ = makeDefElem("volatility", (Node *) makeString("volatile"), @1);

$$ = crate::dialect::pg::actions::copy_flag_option("volatility", "volatile", @1.first as i32);
}
			| EXTERNAL SECURITY DEFINER
				{

// C: 					$$ = makeDefElem("security", (Node *) makeBoolean(true), @1);

$$ = crate::dialect::pg::actions::copy_bool_option("security", true, @1.first as i32);
}
			| EXTERNAL SECURITY INVOKER
				{

// C: 					$$ = makeDefElem("security", (Node *) makeBoolean(false), @1);

$$ = crate::dialect::pg::actions::copy_bool_option("security", false, @1.first as i32);
}
			| SECURITY DEFINER
				{

// C: 					$$ = makeDefElem("security", (Node *) makeBoolean(true), @1);

$$ = crate::dialect::pg::actions::copy_bool_option("security", true, @1.first as i32);
}
			| SECURITY INVOKER
				{

// C: 					$$ = makeDefElem("security", (Node *) makeBoolean(false), @1);

$$ = crate::dialect::pg::actions::copy_bool_option("security", false, @1.first as i32);
}
			| LEAKPROOF
				{

// C: 					$$ = makeDefElem("leakproof", (Node *) makeBoolean(true), @1);

$$ = crate::dialect::pg::actions::copy_bool_option("leakproof", true, @1.first as i32);
}
			| NOT LEAKPROOF
				{

// C: 					$$ = makeDefElem("leakproof", (Node *) makeBoolean(false), @1);

$$ = crate::dialect::pg::actions::copy_bool_option("leakproof", false, @1.first as i32);
}
			| COST NumericOnly
				{

// C: 					$$ = makeDefElem("cost", (Node *) $2, @1);

$$ = crate::dialect::pg::actions::seq_opt_elem_node(&mut yyframe, "cost", 2, @1.first as i32);
}
			| ROWS NumericOnly
				{

// C: 					$$ = makeDefElem("rows", (Node *) $2, @1);

$$ = crate::dialect::pg::actions::seq_opt_elem_node(&mut yyframe, "rows", 2, @1.first as i32);
}
			| SUPPORT any_name
				{

// C: 					$$ = makeDefElem("support", (Node *) $2, @1);

$$ = crate::dialect::pg::actions::copy_list_option_at(&mut yyframe, "support", 2, @1.first as i32);
}
			| FunctionSetResetClause
				{

// C: 					/* we abuse the normal content of a DefElem here */
// C: 					$$ = makeDefElem("set", (Node *) $1, @1);

$$ = crate::dialect::pg::actions::seq_opt_elem_node(&mut yyframe, "set", 1, @1.first as i32);
}
			| PARALLEL ColId
				{

// C: 					$$ = makeDefElem("parallel", (Node *) makeString($2), @1);

$$ = crate::dialect::pg::actions::copy_str_option(&mut yyframe, 2, "parallel", @1.first as i32);
}
		;

createfunc_opt_item:
			AS func_as
				{

// C: 					$$ = makeDefElem("as", (Node *) $2, @1);

$$ = crate::dialect::pg::actions::copy_list_option_at(&mut yyframe, "as", 2, @1.first as i32);
}
			| LANGUAGE NonReservedWord_or_Sconst
				{

// C: 					$$ = makeDefElem("language", (Node *) makeString($2), @1);

$$ = crate::dialect::pg::actions::copy_str_option(&mut yyframe, 2, "language", @1.first as i32);
}
			| TRANSFORM transform_type_list
				{

// C: 					$$ = makeDefElem("transform", (Node *) $2, @1);

$$ = crate::dialect::pg::actions::copy_list_option_at(&mut yyframe, "transform", 2, @1.first as i32);
}
			| WINDOW
				{

// C: 					$$ = makeDefElem("window", (Node *) makeBoolean(true), @1);

$$ = crate::dialect::pg::actions::copy_bool_option("window", true, @1.first as i32);
}
			| common_func_opt_item
				{

// C: 					$$ = $1;

$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 1);
}
		;

func_as:	Sconst						{
// C:  $$ = list_make1(makeString($1));
$$ = crate::dialect::pg::actions::func_as_1(&mut yyframe, 1);
}
			| Sconst ',' Sconst
				{

// C: 					$$ = list_make2(makeString($1), makeString($3));

$$ = crate::dialect::pg::actions::func_as_2(&mut yyframe, 1, 3);
}
		;

ReturnStmt:	RETURN a_expr
				{

// C: 					ReturnStmt *r = makeNode(ReturnStmt);

// C: 					r->returnval = (Node *) $2;
// C: 					$$ = (Node *) r;

$$ = crate::dialect::pg::actions::return_stmt(&mut yyframe, 2);
}
		;

opt_routine_body:
			ReturnStmt
				{

// C: 					$$ = $1;

$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 1);
}
			| BEGIN_P ATOMIC routine_body_stmt_list END_P
				{

// C: 					/*
// C: 					 * A compound statement is stored as a single-item list
// C: 					 * containing the list of statements as its member.  That
// C: 					 * way, the parse analysis code can tell apart an empty
// C: 					 * body from no body at all.
// C: 					 */
// C: 					$$ = (Node *) list_make1($3);

$$ = crate::dialect::pg::actions::routine_body_compound(&mut yyframe, 3);
}
			| /*EMPTY*/
				{

// C: 					$$ = NULL;

$$ = ast::Node::Empty;
}
		;

routine_body_stmt_list:
			routine_body_stmt_list routine_body_stmt ';'
				{

// C: 					/* As in stmtmulti, discard empty statements */
// C: 					if ($2 != NULL)
// C: 						$$ = lappend($1, $2);
// C: 					else
// C: 						$$ = $1;

$$ = crate::dialect::pg::actions::routine_body_push(&mut yyframe, 1, 2);
}
			| /*EMPTY*/
				{

// C: 					$$ = NIL;

$$ = Vec::new();
}
		;

routine_body_stmt:
			stmt
			| ReturnStmt
		;

transform_type_list:
			FOR TYPE_P Typename {
// C:  $$ = list_make1($3);
$$ = crate::dialect::pg::actions::list1_typnam(&mut yyframe, 3);
}
			| transform_type_list ',' FOR TYPE_P Typename {
// C:  $$ = lappend($1, $5);
$$ = crate::dialect::pg::actions::list_push_typnam(&mut yyframe, 1, 5);
}
		;

opt_definition:
			WITH definition							{
// C:  $$ = $2;
/* 第二十九片起直译（PUBLICATION/SUBSCRIPTION 的 WITH (opts) 复用通道）；
 * 约束侧（UNIQUE/PRIMARY KEY/EXCLUDE 共享本规则）由各约束动作
 * 以上游同文案精确拒绝（WITH storage parameters）。 */
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 2);
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

table_func_column:	param_name func_type
				{

// C: 					FunctionParameter *n = makeNode(FunctionParameter);

// C: 					n->name = $1;
// C: 					n->argType = $2;
// C: 					n->mode = FUNC_PARAM_TABLE;
// C: 					n->defexpr = NULL;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::table_func_column(&mut yyframe, 1, 2);
}
		;

table_func_column_list:
			table_func_column
				{

// C: 					$$ = list_make1($1);

$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| table_func_column_list ',' table_func_column
				{

// C: 					$$ = lappend($1, $3);

$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

/*****************************************************************************
 * ALTER FUNCTION / ALTER PROCEDURE / ALTER ROUTINE
 *
 * RENAME and OWNER subcommands are already provided by the generic
 * ALTER infrastructure, here we just specify alterations that can
 * only be applied to functions.
 *
 *****************************************************************************/
AlterFunctionStmt:
			ALTER FUNCTION function_with_argtypes alterfunc_opt_list opt_restrict
				{

// C: 					AlterFunctionStmt *n = makeNode(AlterFunctionStmt);

// C: 					n->objtype = OBJECT_FUNCTION;
// C: 					n->func = $3;
// C: 					n->actions = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_function(&mut yyframe, ast::ObjectType::Function, 3, 4);
}
			| ALTER PROCEDURE function_with_argtypes alterfunc_opt_list opt_restrict
				{

// C: 					AlterFunctionStmt *n = makeNode(AlterFunctionStmt);

// C: 					n->objtype = OBJECT_PROCEDURE;
// C: 					n->func = $3;
// C: 					n->actions = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_function(&mut yyframe, ast::ObjectType::Procedure, 3, 4);
}
			| ALTER ROUTINE function_with_argtypes alterfunc_opt_list opt_restrict
				{

// C: 					AlterFunctionStmt *n = makeNode(AlterFunctionStmt);

// C: 					n->objtype = OBJECT_ROUTINE;
// C: 					n->func = $3;
// C: 					n->actions = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_function(&mut yyframe, ast::ObjectType::Routine, 3, 4);
}
		;

alterfunc_opt_list:
			/* At least one option must be specified */
			common_func_opt_item					{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| alterfunc_opt_list common_func_opt_item {
// C:  $$ = lappend($1, $2);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
		;

/* Ignored, merely for SQL compliance */
opt_restrict:
			RESTRICT
			| /* EMPTY */
		;


/*****************************************************************************
 *
 *		QUERY:
 *
 *		DROP FUNCTION funcname (arg1, arg2, ...) [ RESTRICT | CASCADE ]
 *		DROP PROCEDURE procname (arg1, arg2, ...) [ RESTRICT | CASCADE ]
 *		DROP ROUTINE routname (arg1, arg2, ...) [ RESTRICT | CASCADE ]
 *		DROP AGGREGATE aggname (arg1, ...) [ RESTRICT | CASCADE ]
 *		DROP OPERATOR opname (leftoperand_typ, rightoperand_typ) [ RESTRICT | CASCADE ]
 *
 *****************************************************************************/

RemoveFuncStmt:
			DROP FUNCTION function_with_argtypes_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_FUNCTION;
// C: 					n->objects = $3;
// C: 					n->behavior = $4;
// C: 					n->missing_ok = false;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_objwithargs(&mut yyframe, ast::ObjectType::Function, 3, 4, false);
}
			| DROP FUNCTION IF_P EXISTS function_with_argtypes_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_FUNCTION;
// C: 					n->objects = $5;
// C: 					n->behavior = $6;
// C: 					n->missing_ok = true;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_objwithargs(&mut yyframe, ast::ObjectType::Function, 5, 6, true);
}
			| DROP PROCEDURE function_with_argtypes_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_PROCEDURE;
// C: 					n->objects = $3;
// C: 					n->behavior = $4;
// C: 					n->missing_ok = false;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_objwithargs(&mut yyframe, ast::ObjectType::Procedure, 3, 4, false);
}
			| DROP PROCEDURE IF_P EXISTS function_with_argtypes_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_PROCEDURE;
// C: 					n->objects = $5;
// C: 					n->behavior = $6;
// C: 					n->missing_ok = true;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_objwithargs(&mut yyframe, ast::ObjectType::Procedure, 5, 6, true);
}
			| DROP ROUTINE function_with_argtypes_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_ROUTINE;
// C: 					n->objects = $3;
// C: 					n->behavior = $4;
// C: 					n->missing_ok = false;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_objwithargs(&mut yyframe, ast::ObjectType::Routine, 3, 4, false);
}
			| DROP ROUTINE IF_P EXISTS function_with_argtypes_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_ROUTINE;
// C: 					n->objects = $5;
// C: 					n->behavior = $6;
// C: 					n->missing_ok = true;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_objwithargs(&mut yyframe, ast::ObjectType::Routine, 5, 6, true);
}
		;

RemoveAggrStmt:
			DROP AGGREGATE aggregate_with_argtypes_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_AGGREGATE;
// C: 					n->objects = $3;
// C: 					n->behavior = $4;
// C: 					n->missing_ok = false;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_objwithargs(&mut yyframe, ast::ObjectType::Aggregate, 3, 4, false);
}
			| DROP AGGREGATE IF_P EXISTS aggregate_with_argtypes_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_AGGREGATE;
// C: 					n->objects = $5;
// C: 					n->behavior = $6;
// C: 					n->missing_ok = true;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_objwithargs(&mut yyframe, ast::ObjectType::Aggregate, 5, 6, true);
}
		;

RemoveOperStmt:
			DROP OPERATOR operator_with_argtypes_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_OPERATOR;
// C: 					n->objects = $3;
// C: 					n->behavior = $4;
// C: 					n->missing_ok = false;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_objwithargs(&mut yyframe, ast::ObjectType::Operator, 3, 4, false);
}
			| DROP OPERATOR IF_P EXISTS operator_with_argtypes_list opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_OPERATOR;
// C: 					n->objects = $5;
// C: 					n->behavior = $6;
// C: 					n->missing_ok = true;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_objwithargs(&mut yyframe, ast::ObjectType::Operator, 5, 6, true);
}
		;

oper_argtypes:
			'(' Typename ')'
				{

// C: 				   ereport(ERROR,
// C: 						   (errcode(ERRCODE_SYNTAX_ERROR),
// C: 							errmsg("missing argument"),
// C: 							errhint("Use NONE to denote the missing argument of a unary operator."),
// C: 							parser_errposition(@3)));

yyerror(&yyflocs[(3) - 1], "missing argument");
YYERROR();
$$ = Vec::new();
}
			| '(' Typename ',' Typename ')'
					{
// C:  $$ = list_make2($2, $4);
$$ = crate::dialect::pg::actions::oper_argtypes(&mut yyframe, Some(2), Some(4));
}
			| '(' NONE ',' Typename ')'					/* left unary */
					{
// C:  $$ = list_make2(NULL, $4);
$$ = crate::dialect::pg::actions::oper_argtypes(&mut yyframe, None, Some(4));
}
			| '(' Typename ',' NONE ')'					/* right unary */
					{
// C:  $$ = list_make2($2, NULL);
$$ = crate::dialect::pg::actions::oper_argtypes(&mut yyframe, Some(2), None);
}
		;

any_operator:
			all_Op
					{
// C:  $$ = list_make1(makeString($1));
// 第十七片起直译（限定/非限定运算符名列表；消费方为 subquery_Op 与
// 本规则递归）。
$$ = vec![ast::Node::String($1)];
}
			| ColId '.' any_operator
					{
// C:  $$ = lcons(makeString($1), $3);
// 前缀限定段（schema.op）。
let mut list = $3;
list.insert(0, ast::Node::String($1));
$$ = list;
}
		;

operator_with_argtypes_list:
			operator_with_argtypes					{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| operator_with_argtypes_list ',' operator_with_argtypes
													{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

operator_with_argtypes:
			any_operator oper_argtypes
				{

// C: 					ObjectWithArgs *n = makeNode(ObjectWithArgs);

// C: 					n->objname = $1;
// C: 					n->objargs = $2;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::oper_with_argtypes(&mut yyframe, 1, 2);
}
		;

/*****************************************************************************
 *
 *		DO <anonymous code block> [ LANGUAGE language ]
 *
 * We use a DefElem list for future extensibility, and to allow flexibility
 * in the clause order.
 *
 *****************************************************************************/

DoStmt: DO dostmt_opt_list
				{

// C: 					DoStmt *n = makeNode(DoStmt);

// C: 					n->args = $2;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::do_stmt(&mut yyframe, 2);
}
		;

dostmt_opt_list:
			dostmt_opt_item							{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| dostmt_opt_list dostmt_opt_item	{
// C:  $$ = lappend($1, $2);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
		;

dostmt_opt_item:
			Sconst
				{

// C: 					$$ = makeDefElem("as", (Node *) makeString($1), @1);

$$ = crate::dialect::pg::actions::copy_str_option(&mut yyframe, 1, "as", @1.first as i32);
}
			| LANGUAGE NonReservedWord_or_Sconst
				{

// C: 					$$ = makeDefElem("language", (Node *) makeString($2), @1);

$$ = crate::dialect::pg::actions::copy_str_option(&mut yyframe, 2, "language", @1.first as i32);
}
		;

/*****************************************************************************
 *
 *		CREATE CAST / DROP CAST
 *
 *****************************************************************************/

CreateCastStmt: CREATE CAST '(' Typename AS Typename ')'
					WITH FUNCTION function_with_argtypes cast_context
				{

// C: 					CreateCastStmt *n = makeNode(CreateCastStmt);

// C: 					n->sourcetype = $4;
// C: 					n->targettype = $6;
// C: 					n->func = $10;
// C: 					n->context = (CoercionContext) $11;
// C: 					n->inout = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_cast(&mut yyframe, 4, 6, Some(10), 11, false);
}
			| CREATE CAST '(' Typename AS Typename ')'
					WITHOUT FUNCTION cast_context
				{

// C: 					CreateCastStmt *n = makeNode(CreateCastStmt);

// C: 					n->sourcetype = $4;
// C: 					n->targettype = $6;
// C: 					n->func = NULL;
// C: 					n->context = (CoercionContext) $10;
// C: 					n->inout = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_cast(&mut yyframe, 4, 6, None, 10, false);
}
			| CREATE CAST '(' Typename AS Typename ')'
					WITH INOUT cast_context
				{

// C: 					CreateCastStmt *n = makeNode(CreateCastStmt);

// C: 					n->sourcetype = $4;
// C: 					n->targettype = $6;
// C: 					n->func = NULL;
// C: 					n->context = (CoercionContext) $10;
// C: 					n->inout = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_cast(&mut yyframe, 4, 6, None, 10, true);
}
		;

cast_context:  AS IMPLICIT_P					{
// C:  $$ = COERCION_IMPLICIT;
$$ = ast::CoercionContext::Implicit.code();
}
		| AS ASSIGNMENT							{
// C:  $$ = COERCION_ASSIGNMENT;
$$ = ast::CoercionContext::Assignment.code();
}
		| /*EMPTY*/								{
// C:  $$ = COERCION_EXPLICIT;
$$ = ast::CoercionContext::Explicit.code();
}
		;


DropCastStmt: DROP CAST opt_if_exists '(' Typename AS Typename ')' opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_CAST;
// C: 					n->objects = list_make1(list_make2($5, $7));
// C: 					n->behavior = $9;
// C: 					n->missing_ok = $3;
// C: 					n->concurrent = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_cast(&mut yyframe, 3, 5, 7, 9);
}
		;

opt_if_exists: IF_P EXISTS						{
// C:  $$ = true;
$$ = true;
}
		| /*EMPTY*/								{
// C:  $$ = false;
$$ = false;
}
		;


/*****************************************************************************
 *
 *		CREATE TRANSFORM / DROP TRANSFORM
 *
 *****************************************************************************/

CreateTransformStmt: CREATE opt_or_replace TRANSFORM FOR Typename LANGUAGE name '(' transform_element_list ')'
				{

// C: 					CreateTransformStmt *n = makeNode(CreateTransformStmt);

// C: 					n->replace = $2;
// C: 					n->type_name = $5;
// C: 					n->lang = $7;
// C: 					n->fromsql = linitial($9);
// C: 					n->tosql = lsecond($9);
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_transform(&mut yyframe, 2, 5, 7, 9);
}
		;

transform_element_list: FROM SQL_P WITH FUNCTION function_with_argtypes ',' TO SQL_P WITH FUNCTION function_with_argtypes
				{

// C: 					$$ = list_make2($5, $11);

$$ = crate::dialect::pg::actions::transform_elements(&mut yyframe, Some(5), Some(11));
}
				| TO SQL_P WITH FUNCTION function_with_argtypes ',' FROM SQL_P WITH FUNCTION function_with_argtypes
				{

// C: 					$$ = list_make2($11, $5);

$$ = crate::dialect::pg::actions::transform_elements(&mut yyframe, Some(11), Some(5));
}
				| FROM SQL_P WITH FUNCTION function_with_argtypes
				{

// C: 					$$ = list_make2($5, NULL);

$$ = crate::dialect::pg::actions::transform_elements(&mut yyframe, Some(5), None);
}
				| TO SQL_P WITH FUNCTION function_with_argtypes
				{

// C: 					$$ = list_make2(NULL, $5);

$$ = crate::dialect::pg::actions::transform_elements(&mut yyframe, None, Some(5));
}
		;


DropTransformStmt: DROP TRANSFORM opt_if_exists FOR Typename LANGUAGE name opt_drop_behavior
				{

// C: 					DropStmt *n = makeNode(DropStmt);

// C: 					n->removeType = OBJECT_TRANSFORM;
// C: 					n->objects = list_make1(list_make2($5, makeString($7)));
// C: 					n->behavior = $8;
// C: 					n->missing_ok = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_transform(&mut yyframe, 3, 5, 7, 8);
}
		;


/*****************************************************************************
 *
 *		QUERY:
 *
 *		REINDEX [ (options) ] {INDEX | TABLE | SCHEMA} [CONCURRENTLY] <name>
 *		REINDEX [ (options) ] {DATABASE | SYSTEM} [CONCURRENTLY] [<name>]
 *****************************************************************************/

ReindexStmt:
			REINDEX opt_reindex_option_list reindex_target_relation opt_concurrently qualified_name
				{

// C: 					ReindexStmt *n = makeNode(ReindexStmt);

// C: 					n->kind = $3;
// C: 					n->relation = $5;
// C: 					n->name = NULL;
// C: 					n->params = $2;
// C: 					if ($4)
// C: 						n->params = lappend(n->params,
// C: 											makeDefElem("concurrently", NULL, @4));
// C: 					$$ = (Node *) n;

let params = crate::dialect::pg::actions::reindex_params(&mut yyframe, 2, 4, yyflocs[(4) - 1].first as i32);
$$ = crate::dialect::pg::actions::reindex(&mut yyframe, 3, Some(5), None, params);
}
			| REINDEX opt_reindex_option_list SCHEMA opt_concurrently name
				{

// C: 					ReindexStmt *n = makeNode(ReindexStmt);

// C: 					n->kind = REINDEX_OBJECT_SCHEMA;
// C: 					n->relation = NULL;
// C: 					n->name = $5;
// C: 					n->params = $2;
// C: 					if ($4)
// C: 						n->params = lappend(n->params,
// C: 											makeDefElem("concurrently", NULL, @4));
// C: 					$$ = (Node *) n;

let params = crate::dialect::pg::actions::reindex_params(&mut yyframe, 2, 4, yyflocs[(4) - 1].first as i32);
$$ = crate::dialect::pg::actions::reindex_schema(&mut yyframe, 5, params);
}
			| REINDEX opt_reindex_option_list reindex_target_all opt_concurrently opt_single_name
				{

// C: 					ReindexStmt *n = makeNode(ReindexStmt);

// C: 					n->kind = $3;
// C: 					n->relation = NULL;
// C: 					n->name = $5;
// C: 					n->params = $2;
// C: 					if ($4)
// C: 						n->params = lappend(n->params,
// C: 											makeDefElem("concurrently", NULL, @4));
// C: 					$$ = (Node *) n;

let params = crate::dialect::pg::actions::reindex_params(&mut yyframe, 2, 4, yyflocs[(4) - 1].first as i32);
$$ = crate::dialect::pg::actions::reindex(&mut yyframe, 3, None, Some(5), params);
}
		;
reindex_target_relation:
			INDEX					{
// C:  $$ = REINDEX_OBJECT_INDEX;
$$ = ast::ReindexObjectType::Index.code();
}
			| TABLE					{
// C:  $$ = REINDEX_OBJECT_TABLE;
$$ = ast::ReindexObjectType::Table.code();
}
		;
reindex_target_all:
			SYSTEM_P				{
// C:  $$ = REINDEX_OBJECT_SYSTEM;
$$ = ast::ReindexObjectType::System.code();
}
			| DATABASE				{
// C:  $$ = REINDEX_OBJECT_DATABASE;
$$ = ast::ReindexObjectType::Database.code();
}
		;
opt_reindex_option_list:
			'(' utility_option_list ')'				{
// C:  $$ = $2;
$$ = $2;
}
			| /* EMPTY */							{
// C:  $$ = NULL;
$$ = Vec::new();
}
		;

/*****************************************************************************
 *
 * ALTER TABLESPACE
 *
 *****************************************************************************/

AlterTblSpcStmt:
			ALTER TABLESPACE name SET reloptions
				{

// C: 					AlterTableSpaceOptionsStmt *n =
// C: 						makeNode(AlterTableSpaceOptionsStmt);

// C: 					n->tablespacename = $3;
// C: 					n->options = $5;
// C: 					n->isReset = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_tablespace_options(&mut yyframe, 3, 5, false);
}
			| ALTER TABLESPACE name RESET reloptions
				{

// C: 					AlterTableSpaceOptionsStmt *n =
// C: 						makeNode(AlterTableSpaceOptionsStmt);

// C: 					n->tablespacename = $3;
// C: 					n->options = $5;
// C: 					n->isReset = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_tablespace_options(&mut yyframe, 3, 5, true);
}
		;

/*****************************************************************************
 *
 * ALTER THING name RENAME TO newname
 *
 *****************************************************************************/

RenameStmt: ALTER AGGREGATE aggregate_with_argtypes RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_AGGREGATE;
// C: 					n->object = (Node *) $3;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_args(&mut yyframe, ast::ObjectType::Aggregate, 3, 6);
}
			| ALTER COLLATION any_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_COLLATION;
// C: 					n->object = (Node *) $3;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_any_name(&mut yyframe, ast::ObjectType::Collation, 3, 6);
}
			| ALTER CONVERSION_P any_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_CONVERSION;
// C: 					n->object = (Node *) $3;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_any_name(&mut yyframe, ast::ObjectType::Conversion, 3, 6);
}
			| ALTER DATABASE name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_DATABASE;
// C: 					n->subname = $3;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_subname(&mut yyframe, ast::ObjectType::Database, 3, 6);
}
			| ALTER DOMAIN_P any_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_DOMAIN;
// C: 					n->object = (Node *) $3;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_any_name(&mut yyframe, ast::ObjectType::Domain, 3, 6);
}
			| ALTER DOMAIN_P any_name RENAME CONSTRAINT name TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_DOMCONSTRAINT;
// C: 					n->object = (Node *) $3;
// C: 					n->subname = $6;
// C: 					n->newname = $8;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_dom_constraint(&mut yyframe, 3, 6, 8);
}
			| ALTER FOREIGN DATA_P WRAPPER name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_FDW;
// C: 					n->object = (Node *) makeString($5);
// C: 					n->newname = $8;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_string(&mut yyframe, ast::ObjectType::Fdw, 5, 8);
}
			| ALTER FUNCTION function_with_argtypes RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_FUNCTION;
// C: 					n->object = (Node *) $3;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_args(&mut yyframe, ast::ObjectType::Function, 3, 6);
}
			| ALTER GROUP_P RoleId RENAME TO RoleId
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_ROLE;
// C: 					n->subname = $3;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::role_rename(&mut yyframe, 3, 6);
}
			| ALTER opt_procedural LANGUAGE name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_LANGUAGE;
// C: 					n->object = (Node *) makeString($4);
// C: 					n->newname = $7;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_string(&mut yyframe, ast::ObjectType::Language, 4, 7);
}
			| ALTER OPERATOR CLASS any_name USING name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_OPCLASS;
// C: 					n->object = (Node *) lcons(makeString($6), $4);
// C: 					n->newname = $9;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_lcons(&mut yyframe, ast::ObjectType::OpClass, 6, 4, 9);
}
			| ALTER OPERATOR FAMILY any_name USING name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_OPFAMILY;
// C: 					n->object = (Node *) lcons(makeString($6), $4);
// C: 					n->newname = $9;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_lcons(&mut yyframe, ast::ObjectType::OpFamily, 6, 4, 9);
}
			| ALTER POLICY name ON qualified_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_POLICY;
// C: 					n->relation = $5;
// C: 					n->subname = $3;
// C: 					n->newname = $8;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_rel_subname(&mut yyframe, ast::ObjectType::Policy, 3, 5, 8, false);
}
			| ALTER POLICY IF_P EXISTS name ON qualified_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_POLICY;
// C: 					n->relation = $7;
// C: 					n->subname = $5;
// C: 					n->newname = $10;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_rel_subname(&mut yyframe, ast::ObjectType::Policy, 5, 7, 10, true);
}
			| ALTER PROCEDURE function_with_argtypes RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_PROCEDURE;
// C: 					n->object = (Node *) $3;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_args(&mut yyframe, ast::ObjectType::Procedure, 3, 6);
}
			| ALTER PUBLICATION name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_PUBLICATION;
// C: 					n->object = (Node *) makeString($3);
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_string(&mut yyframe, ast::ObjectType::Publication, 3, 6);
}
			| ALTER ROUTINE function_with_argtypes RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_ROUTINE;
// C: 					n->object = (Node *) $3;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_args(&mut yyframe, ast::ObjectType::Routine, 3, 6);
}
			| ALTER SCHEMA name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_SCHEMA;
// C: 					n->subname = $3;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_subname(&mut yyframe, ast::ObjectType::Schema, 3, 6);
}
			| ALTER SERVER name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_FOREIGN_SERVER;
// C: 					n->object = (Node *) makeString($3);
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_string(&mut yyframe, ast::ObjectType::ForeignServer, 3, 6);
}
			| ALTER SUBSCRIPTION name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_SUBSCRIPTION;
// C: 					n->object = (Node *) makeString($3);
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_string(&mut yyframe, ast::ObjectType::Subscription, 3, 6);
}
			| ALTER TABLE relation_expr RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_TABLE;
// C: 					n->relation = $3;
// C: 					n->subname = NULL;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;
let mut n = ast::RenameStmt::default();
n.rename_type = ast::ObjectType::Table;
n.relation_type = ast::ObjectType::Table;
n.relation = *$3;
n.subname = None;
n.newname = $6;
n.missing_ok = false;
$$ = ast::Node::RenameStmt(Box::new(n));
}
			| ALTER TABLE IF_P EXISTS relation_expr RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_TABLE;
// C: 					n->relation = $5;
// C: 					n->subname = NULL;
// C: 					n->newname = $8;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;
let mut n = ast::RenameStmt::default();
n.rename_type = ast::ObjectType::Table;
n.relation_type = ast::ObjectType::Table;
n.relation = *$5;
n.subname = None;
n.newname = $8;
n.missing_ok = true;
$$ = ast::Node::RenameStmt(Box::new(n));
}
			| ALTER SEQUENCE qualified_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_SEQUENCE;
// C: 					n->relation = $3;
// C: 					n->subname = NULL;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;
let mut n = ast::RenameStmt::default();
n.rename_type = ast::ObjectType::Sequence;
n.relation_type = ast::ObjectType::Sequence;
n.relation = *$3;
n.subname = None;
n.newname = $6;
n.missing_ok = false;
$$ = ast::Node::RenameStmt(Box::new(n));
}
			| ALTER SEQUENCE IF_P EXISTS qualified_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_SEQUENCE;
// C: 					n->relation = $5;
// C: 					n->subname = NULL;
// C: 					n->newname = $8;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;
let mut n = ast::RenameStmt::default();
n.rename_type = ast::ObjectType::Sequence;
n.relation_type = ast::ObjectType::Sequence;
n.relation = *$5;
n.subname = None;
n.newname = $8;
n.missing_ok = true;
$$ = ast::Node::RenameStmt(Box::new(n));
}
			| ALTER VIEW qualified_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_VIEW;
// C: 					n->relation = $3;
// C: 					n->subname = NULL;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;
let mut n = ast::RenameStmt::default();
n.rename_type = ast::ObjectType::View;
n.relation_type = ast::ObjectType::View;
n.relation = *$3;
n.subname = None;
n.newname = $6;
n.missing_ok = false;
$$ = ast::Node::RenameStmt(Box::new(n));
}
			| ALTER VIEW IF_P EXISTS qualified_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_VIEW;
// C: 					n->relation = $5;
// C: 					n->subname = NULL;
// C: 					n->newname = $8;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;
let mut n = ast::RenameStmt::default();
n.rename_type = ast::ObjectType::View;
n.relation_type = ast::ObjectType::View;
n.relation = *$5;
n.subname = None;
n.newname = $8;
n.missing_ok = true;
$$ = ast::Node::RenameStmt(Box::new(n));
}
			| ALTER MATERIALIZED VIEW qualified_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_MATVIEW;
// C: 					n->relation = $4;
// C: 					n->subname = NULL;
// C: 					n->newname = $7;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;
let mut n = ast::RenameStmt::default();
n.rename_type = ast::ObjectType::MatView;
n.relation_type = ast::ObjectType::MatView;
n.relation = *$4;
n.subname = None;
n.newname = $7;
n.missing_ok = false;
$$ = ast::Node::RenameStmt(Box::new(n));
}
			| ALTER MATERIALIZED VIEW IF_P EXISTS qualified_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_MATVIEW;
// C: 					n->relation = $6;
// C: 					n->subname = NULL;
// C: 					n->newname = $9;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;
let mut n = ast::RenameStmt::default();
n.rename_type = ast::ObjectType::MatView;
n.relation_type = ast::ObjectType::MatView;
n.relation = *$6;
n.subname = None;
n.newname = $9;
n.missing_ok = true;
$$ = ast::Node::RenameStmt(Box::new(n));
}
			| ALTER INDEX qualified_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_INDEX;
// C: 					n->relation = $3;
// C: 					n->subname = NULL;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;
let mut n = ast::RenameStmt::default();
n.rename_type = ast::ObjectType::Index;
n.relation_type = ast::ObjectType::Index;
n.relation = *$3;
n.subname = None;
n.newname = $6;
n.missing_ok = false;
$$ = ast::Node::RenameStmt(Box::new(n));
}
			| ALTER INDEX IF_P EXISTS qualified_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_INDEX;
// C: 					n->relation = $5;
// C: 					n->subname = NULL;
// C: 					n->newname = $8;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;
let mut n = ast::RenameStmt::default();
n.rename_type = ast::ObjectType::Index;
n.relation_type = ast::ObjectType::Index;
n.relation = *$5;
n.subname = None;
n.newname = $8;
n.missing_ok = true;
$$ = ast::Node::RenameStmt(Box::new(n));
}
			| ALTER FOREIGN TABLE relation_expr RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_FOREIGN_TABLE;
// C: 					n->relation = $4;
// C: 					n->subname = NULL;
// C: 					n->newname = $7;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_relation(&mut yyframe, ast::ObjectType::ForeignTable, 4, 7, false);
}
			| ALTER FOREIGN TABLE IF_P EXISTS relation_expr RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_FOREIGN_TABLE;
// C: 					n->relation = $6;
// C: 					n->subname = NULL;
// C: 					n->newname = $9;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_relation(&mut yyframe, ast::ObjectType::ForeignTable, 6, 9, true);
}
			| ALTER TABLE relation_expr RENAME opt_column name TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_COLUMN;
// C: 					n->relationType = OBJECT_TABLE;
// C: 					n->relation = $3;
// C: 					n->subname = $6;
// C: 					n->newname = $8;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;
let mut n = ast::RenameStmt::default();
n.rename_type = ast::ObjectType::Column;
n.relation_type = ast::ObjectType::Table;
n.relation = *$3;
n.subname = Some($6);
n.newname = $8;
n.missing_ok = false;
$$ = ast::Node::RenameStmt(Box::new(n));
}
			| ALTER TABLE IF_P EXISTS relation_expr RENAME opt_column name TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_COLUMN;
// C: 					n->relationType = OBJECT_TABLE;
// C: 					n->relation = $5;
// C: 					n->subname = $8;
// C: 					n->newname = $10;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;
let mut n = ast::RenameStmt::default();
n.rename_type = ast::ObjectType::Column;
n.relation_type = ast::ObjectType::Table;
n.relation = *$5;
n.subname = Some($8);
n.newname = $10;
n.missing_ok = true;
$$ = ast::Node::RenameStmt(Box::new(n));
}
			| ALTER VIEW qualified_name RENAME opt_column name TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_COLUMN;
// C: 					n->relationType = OBJECT_VIEW;
// C: 					n->relation = $3;
// C: 					n->subname = $6;
// C: 					n->newname = $8;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_column(&mut yyframe, ast::ObjectType::View, 3, 6, 8, false);
}
			| ALTER VIEW IF_P EXISTS qualified_name RENAME opt_column name TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_COLUMN;
// C: 					n->relationType = OBJECT_VIEW;
// C: 					n->relation = $5;
// C: 					n->subname = $8;
// C: 					n->newname = $10;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_column(&mut yyframe, ast::ObjectType::View, 5, 8, 10, true);
}
			| ALTER MATERIALIZED VIEW qualified_name RENAME opt_column name TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_COLUMN;
// C: 					n->relationType = OBJECT_MATVIEW;
// C: 					n->relation = $4;
// C: 					n->subname = $7;
// C: 					n->newname = $9;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_column(&mut yyframe, ast::ObjectType::MatView, 4, 7, 9, false);
}
			| ALTER MATERIALIZED VIEW IF_P EXISTS qualified_name RENAME opt_column name TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_COLUMN;
// C: 					n->relationType = OBJECT_MATVIEW;
// C: 					n->relation = $6;
// C: 					n->subname = $9;
// C: 					n->newname = $11;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_column(&mut yyframe, ast::ObjectType::MatView, 6, 9, 11, true);
}
			| ALTER TABLE relation_expr RENAME CONSTRAINT name TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_TABCONSTRAINT;
// C: 					n->relation = $3;
// C: 					n->subname = $6;
// C: 					n->newname = $8;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;
let mut n = ast::RenameStmt::default();
n.rename_type = ast::ObjectType::TabConstraint;
n.relation = *$3;
n.subname = Some($6);
n.newname = $8;
n.missing_ok = false;
$$ = ast::Node::RenameStmt(Box::new(n));
}
			| ALTER TABLE IF_P EXISTS relation_expr RENAME CONSTRAINT name TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_TABCONSTRAINT;
// C: 					n->relation = $5;
// C: 					n->subname = $8;
// C: 					n->newname = $10;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;
let mut n = ast::RenameStmt::default();
n.rename_type = ast::ObjectType::TabConstraint;
n.relation = *$5;
n.subname = Some($8);
n.newname = $10;
n.missing_ok = true;
$$ = ast::Node::RenameStmt(Box::new(n));
}
			| ALTER FOREIGN TABLE relation_expr RENAME opt_column name TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_COLUMN;
// C: 					n->relationType = OBJECT_FOREIGN_TABLE;
// C: 					n->relation = $4;
// C: 					n->subname = $7;
// C: 					n->newname = $9;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_column(&mut yyframe, ast::ObjectType::ForeignTable, 4, 7, 9, false);
}
			| ALTER FOREIGN TABLE IF_P EXISTS relation_expr RENAME opt_column name TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_COLUMN;
// C: 					n->relationType = OBJECT_FOREIGN_TABLE;
// C: 					n->relation = $6;
// C: 					n->subname = $9;
// C: 					n->newname = $11;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_column(&mut yyframe, ast::ObjectType::ForeignTable, 6, 9, 11, true);
}
			| ALTER RULE name ON qualified_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_RULE;
// C: 					n->relation = $5;
// C: 					n->subname = $3;
// C: 					n->newname = $8;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_rel_subname(&mut yyframe, ast::ObjectType::Rule, 3, 5, 8, false);
}
			| ALTER TRIGGER name ON qualified_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_TRIGGER;
// C: 					n->relation = $5;
// C: 					n->subname = $3;
// C: 					n->newname = $8;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::trigger_rename(&mut yyframe, 3, 5, 8);
}
			| ALTER EVENT TRIGGER name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_EVENT_TRIGGER;
// C: 					n->object = (Node *) makeString($4);
// C: 					n->newname = $7;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_string(&mut yyframe, ast::ObjectType::EventTrigger, 4, 7);
}
			| ALTER ROLE RoleId RENAME TO RoleId
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_ROLE;
// C: 					n->subname = $3;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::role_rename(&mut yyframe, 3, 6);
}
			| ALTER USER RoleId RENAME TO RoleId
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_ROLE;
// C: 					n->subname = $3;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::role_rename(&mut yyframe, 3, 6);
}
			| ALTER TABLESPACE name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_TABLESPACE;
// C: 					n->subname = $3;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_subname(&mut yyframe, ast::ObjectType::Tablespace, 3, 6);
}
			| ALTER STATISTICS any_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_STATISTIC_EXT;
// C: 					n->object = (Node *) $3;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_any_name(&mut yyframe, ast::ObjectType::StatisticExt, 3, 6);
}
			| ALTER TEXT_P SEARCH PARSER any_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_TSPARSER;
// C: 					n->object = (Node *) $5;
// C: 					n->newname = $8;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_any_name(&mut yyframe, ast::ObjectType::TsParser, 5, 8);
}
			| ALTER TEXT_P SEARCH DICTIONARY any_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_TSDICTIONARY;
// C: 					n->object = (Node *) $5;
// C: 					n->newname = $8;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_any_name(&mut yyframe, ast::ObjectType::TsDictionary, 5, 8);
}
			| ALTER TEXT_P SEARCH TEMPLATE any_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_TSTEMPLATE;
// C: 					n->object = (Node *) $5;
// C: 					n->newname = $8;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_any_name(&mut yyframe, ast::ObjectType::TsTemplate, 5, 8);
}
			| ALTER TEXT_P SEARCH CONFIGURATION any_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_TSCONFIGURATION;
// C: 					n->object = (Node *) $5;
// C: 					n->newname = $8;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_any_name(&mut yyframe, ast::ObjectType::TsConfiguration, 5, 8);
}
			| ALTER TYPE_P any_name RENAME TO name
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_TYPE;
// C: 					n->object = (Node *) $3;
// C: 					n->newname = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rename_object_any_name(&mut yyframe, ast::ObjectType::Type, 3, 6);
}
			| ALTER TYPE_P any_name RENAME ATTRIBUTE name TO name opt_drop_behavior
				{

// C: 					RenameStmt *n = makeNode(RenameStmt);

// C: 					n->renameType = OBJECT_ATTRIBUTE;
// C: 					n->relationType = OBJECT_TYPE;
// C: 					n->relation = makeRangeVarFromAnyName($3, @3, yyscanner);
// C: 					n->subname = $6;
// C: 					n->newname = $8;
// C: 					n->behavior = $9;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

match crate::dialect::pg::actions::rename_attribute(&mut yyframe, 3, (@3).first as i32, 6, 8, 9) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(3) - 1], &msg);
        YYERROR();
    }
}
}
		;

opt_column: COLUMN
			| /*EMPTY*/
		;

opt_set_data: SET DATA_P							{
// C:  $$ = 1;
$$ = 1;
}
			| /*EMPTY*/								{
// C:  $$ = 0;
$$ = 0;
}
		;

/*****************************************************************************
 *
 * ALTER THING name DEPENDS ON EXTENSION name
 *
 *****************************************************************************/

AlterObjectDependsStmt:
			ALTER FUNCTION function_with_argtypes opt_no DEPENDS ON EXTENSION name
				{

// C: 					AlterObjectDependsStmt *n = makeNode(AlterObjectDependsStmt);

// C: 					n->objectType = OBJECT_FUNCTION;
// C: 					n->object = (Node *) $3;
// C: 					n->extname = makeString($8);
// C: 					n->remove = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_object_depends_args(&mut yyframe, ast::ObjectType::Function, 3, 4, 8);
}
			| ALTER PROCEDURE function_with_argtypes opt_no DEPENDS ON EXTENSION name
				{

// C: 					AlterObjectDependsStmt *n = makeNode(AlterObjectDependsStmt);

// C: 					n->objectType = OBJECT_PROCEDURE;
// C: 					n->object = (Node *) $3;
// C: 					n->extname = makeString($8);
// C: 					n->remove = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_object_depends_args(&mut yyframe, ast::ObjectType::Procedure, 3, 4, 8);
}
			| ALTER ROUTINE function_with_argtypes opt_no DEPENDS ON EXTENSION name
				{

// C: 					AlterObjectDependsStmt *n = makeNode(AlterObjectDependsStmt);

// C: 					n->objectType = OBJECT_ROUTINE;
// C: 					n->object = (Node *) $3;
// C: 					n->extname = makeString($8);
// C: 					n->remove = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_object_depends_args(&mut yyframe, ast::ObjectType::Routine, 3, 4, 8);
}
			| ALTER TRIGGER name ON qualified_name opt_no DEPENDS ON EXTENSION name
				{

// C: 					AlterObjectDependsStmt *n = makeNode(AlterObjectDependsStmt);

// C: 					n->objectType = OBJECT_TRIGGER;
// C: 					n->relation = $5;
// C: 					n->object = (Node *) list_make1(makeString($3));
// C: 					n->extname = makeString($10);
// C: 					n->remove = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_trigger_depends(&mut yyframe, 3, 5, 6, 10);
}
			| ALTER MATERIALIZED VIEW qualified_name opt_no DEPENDS ON EXTENSION name
				{

// C: 					AlterObjectDependsStmt *n = makeNode(AlterObjectDependsStmt);

// C: 					n->objectType = OBJECT_MATVIEW;
// C: 					n->relation = $4;
// C: 					n->extname = makeString($9);
// C: 					n->remove = $5;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_object_depends_rel(&mut yyframe, ast::ObjectType::MatView, 4, 5, 9);
}
			| ALTER INDEX qualified_name opt_no DEPENDS ON EXTENSION name
				{

// C: 					AlterObjectDependsStmt *n = makeNode(AlterObjectDependsStmt);

// C: 					n->objectType = OBJECT_INDEX;
// C: 					n->relation = $3;
// C: 					n->extname = makeString($8);
// C: 					n->remove = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_object_depends_rel(&mut yyframe, ast::ObjectType::Index, 3, 4, 8);
}
		;

opt_no:		NO				{
// C:  $$ = true;
$$ = true;
}
			| /* EMPTY */	{
// C:  $$ = false;
$$ = false;
}
		;

/*****************************************************************************
 *
 * ALTER THING name SET SCHEMA name
 *
 *****************************************************************************/

AlterObjectSchemaStmt:
			ALTER AGGREGATE aggregate_with_argtypes SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_AGGREGATE;
// C: 					n->object = (Node *) $3;
// C: 					n->newschema = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_args(&mut yyframe, ast::ObjectType::Aggregate, 3, 6);
}
			| ALTER COLLATION any_name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_COLLATION;
// C: 					n->object = (Node *) $3;
// C: 					n->newschema = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_any_name(&mut yyframe, ast::ObjectType::Collation, 3, 6);
}
			| ALTER CONVERSION_P any_name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_CONVERSION;
// C: 					n->object = (Node *) $3;
// C: 					n->newschema = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_any_name(&mut yyframe, ast::ObjectType::Conversion, 3, 6);
}
			| ALTER DOMAIN_P any_name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_DOMAIN;
// C: 					n->object = (Node *) $3;
// C: 					n->newschema = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_any_name(&mut yyframe, ast::ObjectType::Domain, 3, 6);
}
			| ALTER EXTENSION name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_EXTENSION;
// C: 					n->object = (Node *) makeString($3);
// C: 					n->newschema = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_string(&mut yyframe, ast::ObjectType::Extension, 3, 6);
}
			| ALTER FUNCTION function_with_argtypes SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_FUNCTION;
// C: 					n->object = (Node *) $3;
// C: 					n->newschema = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_args(&mut yyframe, ast::ObjectType::Function, 3, 6);
}
			| ALTER OPERATOR operator_with_argtypes SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_OPERATOR;
// C: 					n->object = (Node *) $3;
// C: 					n->newschema = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_args(&mut yyframe, ast::ObjectType::Operator, 3, 6);
}
			| ALTER OPERATOR CLASS any_name USING name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_OPCLASS;
// C: 					n->object = (Node *) lcons(makeString($6), $4);
// C: 					n->newschema = $9;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_lcons(&mut yyframe, ast::ObjectType::OpClass, 6, 4, 9);
}
			| ALTER OPERATOR FAMILY any_name USING name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_OPFAMILY;
// C: 					n->object = (Node *) lcons(makeString($6), $4);
// C: 					n->newschema = $9;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_lcons(&mut yyframe, ast::ObjectType::OpFamily, 6, 4, 9);
}
			| ALTER PROCEDURE function_with_argtypes SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_PROCEDURE;
// C: 					n->object = (Node *) $3;
// C: 					n->newschema = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_args(&mut yyframe, ast::ObjectType::Procedure, 3, 6);
}
			| ALTER ROUTINE function_with_argtypes SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_ROUTINE;
// C: 					n->object = (Node *) $3;
// C: 					n->newschema = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_args(&mut yyframe, ast::ObjectType::Routine, 3, 6);
}
			| ALTER TABLE relation_expr SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_TABLE;
// C: 					n->relation = $3;
// C: 					n->newschema = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_relation(&mut yyframe, ast::ObjectType::Table, 3, 6, false);
}
			| ALTER TABLE IF_P EXISTS relation_expr SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_TABLE;
// C: 					n->relation = $5;
// C: 					n->newschema = $8;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_relation(&mut yyframe, ast::ObjectType::Table, 5, 8, true);
}
			| ALTER STATISTICS any_name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_STATISTIC_EXT;
// C: 					n->object = (Node *) $3;
// C: 					n->newschema = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_any_name(&mut yyframe, ast::ObjectType::StatisticExt, 3, 6);
}
			| ALTER TEXT_P SEARCH PARSER any_name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_TSPARSER;
// C: 					n->object = (Node *) $5;
// C: 					n->newschema = $8;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_any_name(&mut yyframe, ast::ObjectType::TsParser, 5, 8);
}
			| ALTER TEXT_P SEARCH DICTIONARY any_name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_TSDICTIONARY;
// C: 					n->object = (Node *) $5;
// C: 					n->newschema = $8;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_any_name(&mut yyframe, ast::ObjectType::TsDictionary, 5, 8);
}
			| ALTER TEXT_P SEARCH TEMPLATE any_name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_TSTEMPLATE;
// C: 					n->object = (Node *) $5;
// C: 					n->newschema = $8;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_any_name(&mut yyframe, ast::ObjectType::TsTemplate, 5, 8);
}
			| ALTER TEXT_P SEARCH CONFIGURATION any_name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_TSCONFIGURATION;
// C: 					n->object = (Node *) $5;
// C: 					n->newschema = $8;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_any_name(&mut yyframe, ast::ObjectType::TsConfiguration, 5, 8);
}
			| ALTER SEQUENCE qualified_name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_SEQUENCE;
// C: 					n->relation = $3;
// C: 					n->newschema = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_relation(&mut yyframe, ast::ObjectType::Sequence, 3, 6, false);
}
			| ALTER SEQUENCE IF_P EXISTS qualified_name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_SEQUENCE;
// C: 					n->relation = $5;
// C: 					n->newschema = $8;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_relation(&mut yyframe, ast::ObjectType::Sequence, 5, 8, true);
}
			| ALTER VIEW qualified_name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_VIEW;
// C: 					n->relation = $3;
// C: 					n->newschema = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_relation(&mut yyframe, ast::ObjectType::View, 3, 6, false);
}
			| ALTER VIEW IF_P EXISTS qualified_name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_VIEW;
// C: 					n->relation = $5;
// C: 					n->newschema = $8;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_relation(&mut yyframe, ast::ObjectType::View, 5, 8, true);
}
			| ALTER MATERIALIZED VIEW qualified_name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_MATVIEW;
// C: 					n->relation = $4;
// C: 					n->newschema = $7;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_relation(&mut yyframe, ast::ObjectType::MatView, 4, 7, false);
}
			| ALTER MATERIALIZED VIEW IF_P EXISTS qualified_name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_MATVIEW;
// C: 					n->relation = $6;
// C: 					n->newschema = $9;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_relation(&mut yyframe, ast::ObjectType::MatView, 6, 9, true);
}
			| ALTER FOREIGN TABLE relation_expr SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_FOREIGN_TABLE;
// C: 					n->relation = $4;
// C: 					n->newschema = $7;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_relation(&mut yyframe, ast::ObjectType::ForeignTable, 4, 7, false);
}
			| ALTER FOREIGN TABLE IF_P EXISTS relation_expr SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_FOREIGN_TABLE;
// C: 					n->relation = $6;
// C: 					n->newschema = $9;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_relation(&mut yyframe, ast::ObjectType::ForeignTable, 6, 9, true);
}
			| ALTER TYPE_P any_name SET SCHEMA name
				{

// C: 					AlterObjectSchemaStmt *n = makeNode(AlterObjectSchemaStmt);

// C: 					n->objectType = OBJECT_TYPE;
// C: 					n->object = (Node *) $3;
// C: 					n->newschema = $6;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_obj_schema_any_name(&mut yyframe, ast::ObjectType::Type, 3, 6);
}
		;

/*****************************************************************************
 *
 * ALTER OPERATOR name SET define
 *
 *****************************************************************************/

AlterOperatorStmt:
			ALTER OPERATOR operator_with_argtypes SET '(' operator_def_list ')'
				{

// C: 					AlterOperatorStmt *n = makeNode(AlterOperatorStmt);

// C: 					n->opername = $3;
// C: 					n->options = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_operator(&mut yyframe, 3, 6);
}
		;

operator_def_list:	operator_def_elem								{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| operator_def_list ',' operator_def_elem				{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

operator_def_elem: ColLabel '=' NONE
						{
// C:  $$ = makeDefElem($1, NULL, @1);
$$ = crate::dialect::pg::actions::reloption_elem(&mut yyframe, 1, None, @1.first as i32);
}
				   | ColLabel '=' operator_def_arg
						{
// C:  $$ = makeDefElem($1, (Node *) $3, @1);
$$ = crate::dialect::pg::actions::reloption_elem(&mut yyframe, 1, Some(3), @1.first as i32);
}
		;

/* must be similar enough to def_arg to avoid reduce/reduce conflicts */
operator_def_arg:
			func_type						{
// C:  $$ = (Node *) $1;
$$ = crate::dialect::pg::actions::def_arg_typename(&mut yyframe, 1);
}
			| reserved_keyword				{
// C:  $$ = (Node *) makeString(pstrdup($1));
$$ = crate::dialect::pg::actions::def_arg_string(&mut yyframe, 1, true);
}
			| qual_all_Op					{
// C:  $$ = (Node *) $1;
$$ = crate::dialect::pg::actions::def_arg_opnames(&mut yyframe, 1);
}
			| NumericOnly					{
// C:  $$ = (Node *) $1;
$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 1);
}
			| Sconst						{
// C:  $$ = (Node *) makeString($1);
$$ = crate::dialect::pg::actions::def_arg_string(&mut yyframe, 1, false);
}
		;

/*****************************************************************************
 *
 * ALTER TYPE name SET define
 *
 * We repurpose ALTER OPERATOR's version of "definition" here
 *
 *****************************************************************************/

AlterTypeStmt:
			ALTER TYPE_P any_name SET '(' operator_def_list ')'
				{

// C: 					AlterTypeStmt *n = makeNode(AlterTypeStmt);

// C: 					n->typeName = $3;
// C: 					n->options = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_type_stmt(&mut yyframe, 3, 6);
}
		;

/*****************************************************************************
 *
 * ALTER THING name OWNER TO newname
 *
 *****************************************************************************/

AlterOwnerStmt: ALTER AGGREGATE aggregate_with_argtypes OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_AGGREGATE;
// C: 					n->object = (Node *) $3;
// C: 					n->newowner = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_node(&mut yyframe, ast::ObjectType::Aggregate, 3, 6);
}
			| ALTER COLLATION any_name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_COLLATION;
// C: 					n->object = (Node *) $3;
// C: 					n->newowner = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_any_name(&mut yyframe, ast::ObjectType::Collation, 3, 6);
}
			| ALTER CONVERSION_P any_name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_CONVERSION;
// C: 					n->object = (Node *) $3;
// C: 					n->newowner = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_any_name(&mut yyframe, ast::ObjectType::Conversion, 3, 6);
}
			| ALTER DATABASE name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_DATABASE;
// C: 					n->object = (Node *) makeString($3);
// C: 					n->newowner = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_string(&mut yyframe, ast::ObjectType::Database, 3, 6);
}
			| ALTER DOMAIN_P any_name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_DOMAIN;
// C: 					n->object = (Node *) $3;
// C: 					n->newowner = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_any_name(&mut yyframe, ast::ObjectType::Domain, 3, 6);
}
			| ALTER FUNCTION function_with_argtypes OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_FUNCTION;
// C: 					n->object = (Node *) $3;
// C: 					n->newowner = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_node(&mut yyframe, ast::ObjectType::Function, 3, 6);
}
			| ALTER opt_procedural LANGUAGE name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_LANGUAGE;
// C: 					n->object = (Node *) makeString($4);
// C: 					n->newowner = $7;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_string(&mut yyframe, ast::ObjectType::Language, 4, 7);
}
			| ALTER LARGE_P OBJECT_P NumericOnly OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_LARGEOBJECT;
// C: 					n->object = (Node *) $4;
// C: 					n->newowner = $7;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_node(&mut yyframe, ast::ObjectType::LargeObject, 4, 7);
}
			| ALTER OPERATOR operator_with_argtypes OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_OPERATOR;
// C: 					n->object = (Node *) $3;
// C: 					n->newowner = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_node(&mut yyframe, ast::ObjectType::Operator, 3, 6);
}
			| ALTER OPERATOR CLASS any_name USING name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_OPCLASS;
// C: 					n->object = (Node *) lcons(makeString($6), $4);
// C: 					n->newowner = $9;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_lcons(&mut yyframe, ast::ObjectType::OpClass, 6, 4, 9);
}
			| ALTER OPERATOR FAMILY any_name USING name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_OPFAMILY;
// C: 					n->object = (Node *) lcons(makeString($6), $4);
// C: 					n->newowner = $9;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_lcons(&mut yyframe, ast::ObjectType::OpFamily, 6, 4, 9);
}
			| ALTER PROCEDURE function_with_argtypes OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_PROCEDURE;
// C: 					n->object = (Node *) $3;
// C: 					n->newowner = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_node(&mut yyframe, ast::ObjectType::Procedure, 3, 6);
}
			| ALTER ROUTINE function_with_argtypes OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_ROUTINE;
// C: 					n->object = (Node *) $3;
// C: 					n->newowner = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_node(&mut yyframe, ast::ObjectType::Routine, 3, 6);
}
			| ALTER SCHEMA name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_SCHEMA;
// C: 					n->object = (Node *) makeString($3);
// C: 					n->newowner = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_string(&mut yyframe, ast::ObjectType::Schema, 3, 6);
}
			| ALTER TYPE_P any_name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_TYPE;
// C: 					n->object = (Node *) $3;
// C: 					n->newowner = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_any_name(&mut yyframe, ast::ObjectType::Type, 3, 6);
}
			| ALTER TABLESPACE name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_TABLESPACE;
// C: 					n->object = (Node *) makeString($3);
// C: 					n->newowner = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_string(&mut yyframe, ast::ObjectType::Tablespace, 3, 6);
}
			| ALTER STATISTICS any_name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_STATISTIC_EXT;
// C: 					n->object = (Node *) $3;
// C: 					n->newowner = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_any_name(&mut yyframe, ast::ObjectType::StatisticExt, 3, 6);
}
			| ALTER TEXT_P SEARCH DICTIONARY any_name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_TSDICTIONARY;
// C: 					n->object = (Node *) $5;
// C: 					n->newowner = $8;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_any_name(&mut yyframe, ast::ObjectType::TsDictionary, 5, 8);
}
			| ALTER TEXT_P SEARCH CONFIGURATION any_name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_TSCONFIGURATION;
// C: 					n->object = (Node *) $5;
// C: 					n->newowner = $8;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_any_name(&mut yyframe, ast::ObjectType::TsConfiguration, 5, 8);
}
			| ALTER FOREIGN DATA_P WRAPPER name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_FDW;
// C: 					n->object = (Node *) makeString($5);
// C: 					n->newowner = $8;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_string(&mut yyframe, ast::ObjectType::Fdw, 5, 8);
}
			| ALTER SERVER name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_FOREIGN_SERVER;
// C: 					n->object = (Node *) makeString($3);
// C: 					n->newowner = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_string(&mut yyframe, ast::ObjectType::ForeignServer, 3, 6);
}
			| ALTER EVENT TRIGGER name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_EVENT_TRIGGER;
// C: 					n->object = (Node *) makeString($4);
// C: 					n->newowner = $7;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_string(&mut yyframe, ast::ObjectType::EventTrigger, 4, 7);
}
			| ALTER PUBLICATION name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_PUBLICATION;
// C: 					n->object = (Node *) makeString($3);
// C: 					n->newowner = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_string(&mut yyframe, ast::ObjectType::Publication, 3, 6);
}
			| ALTER SUBSCRIPTION name OWNER TO RoleSpec
				{

// C: 					AlterOwnerStmt *n = makeNode(AlterOwnerStmt);

// C: 					n->objectType = OBJECT_SUBSCRIPTION;
// C: 					n->object = (Node *) makeString($3);
// C: 					n->newowner = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_owner_string(&mut yyframe, ast::ObjectType::Subscription, 3, 6);
}
		;


/*****************************************************************************
 *
 * CREATE PUBLICATION name [WITH options]
 *
 * CREATE PUBLICATION FOR ALL TABLES [WITH options]
 *
 * CREATE PUBLICATION FOR pub_obj [, ...] [WITH options]
 *
 * pub_obj is one of:
 *
 *		TABLE table [, ...]
 *		TABLES IN SCHEMA schema [, ...]
 *
 *****************************************************************************/

CreatePublicationStmt:
			CREATE PUBLICATION name opt_definition
				{

// C: 					CreatePublicationStmt *n = makeNode(CreatePublicationStmt);

// C: 					n->pubname = $3;
// C: 					n->options = $4;
// C: 					$$ = (Node *) n;

match crate::dialect::pg::actions::create_publication(&mut yyframe, 3, None, 4, false)
{
    Ok(node) => $$ = node,
    Err((msg, _loc)) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| CREATE PUBLICATION name FOR ALL TABLES opt_definition
				{

// C: 					CreatePublicationStmt *n = makeNode(CreatePublicationStmt);

// C: 					n->pubname = $3;
// C: 					n->options = $7;
// C: 					n->for_all_tables = true;
// C: 					$$ = (Node *) n;

match crate::dialect::pg::actions::create_publication(&mut yyframe, 3, None, 7, true)
{
    Ok(node) => $$ = node,
    Err((msg, _loc)) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| CREATE PUBLICATION name FOR pub_obj_list opt_definition
				{

// C: 					CreatePublicationStmt *n = makeNode(CreatePublicationStmt);

// C: 					n->pubname = $3;
// C: 					n->options = $6;
// C: 					n->pubobjects = (List *) $5;
// C: 					preprocess_pubobj_list(n->pubobjects, yyscanner);
// C: 					$$ = (Node *) n;

/* preprocess_pubobj_list 镜像（续接对象改写 + 上游同文案校验）。 */
match crate::dialect::pg::actions::create_publication(&mut yyframe, 3, Some(5), 6, false)
{
    Ok(node) => $$ = node,
    Err((msg, _loc)) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
		;

/*
 * FOR TABLE and FOR TABLES IN SCHEMA specifications
 *
 * This rule parses publication objects with and without keyword prefixes.
 *
 * The actual type of the object without keyword prefix depends on the previous
 * one with keyword prefix. It will be preprocessed in preprocess_pubobj_list().
 *
 * For the object without keyword prefix, we cannot just use relation_expr here,
 * because some extended expressions in relation_expr cannot be used as a
 * schemaname and we cannot differentiate it. So, we extract the rules from
 * relation_expr here.
 */
PublicationObjSpec:
			TABLE relation_expr opt_column_list OptWhereClause
				{

// C: 					$$ = makeNode(PublicationObjSpec);
// C: 					$$->pubobjtype = PUBLICATIONOBJ_TABLE;
// C: 					$$->pubtable = makeNode(PublicationTable);
// C: 					$$->pubtable->relation = $2;
// C: 					$$->pubtable->columns = $3;
// C: 					$$->pubtable->whereClause = $4;

/* location 不设置（= 0）——canonical unparse 依此还原 TABLE 前缀。 */
$$ = crate::dialect::pg::actions::pub_obj_table(&mut yyframe, 2, 3, 4);
}
			| TABLES IN_P SCHEMA ColId
				{

// C: 					$$ = makeNode(PublicationObjSpec);
// C: 					$$->pubobjtype = PUBLICATIONOBJ_TABLES_IN_SCHEMA;
// C: 					$$->name = $4;
// C: 					$$->location = @4;

$$ = crate::dialect::pg::actions::pub_obj_tables_in_schema(&mut yyframe, 4, (@4).first as i32);
}
			| TABLES IN_P SCHEMA CURRENT_SCHEMA
				{

// C: 					$$ = makeNode(PublicationObjSpec);
// C: 					$$->pubobjtype = PUBLICATIONOBJ_TABLES_IN_CUR_SCHEMA;
// C: 					$$->location = @4;

$$ = crate::dialect::pg::actions::pub_obj_current_schema(true, (@4).first as i32);
}
			| ColId opt_column_list OptWhereClause
				{

// C: 					$$ = makeNode(PublicationObjSpec);
// C: 					$$->pubobjtype = PUBLICATIONOBJ_CONTINUATION;
// C: 					/*
// C: 					 * If either a row filter or column list is specified, create
// C: 					 * a PublicationTable object.
// C: 					 */
// C: 					if ($2 || $3)
// C: 					{
// C: 						/*
// C: 						 * The OptWhereClause must be stored here but it is
// C: 						 * valid only for tables. For non-table objects, an
// C: 						 * error will be thrown later via
// C: 						 * preprocess_pubobj_list().
// C: 						 */
// C: 						$$->pubtable = makeNode(PublicationTable);
// C: 						$$->pubtable->relation = makeRangeVar(NULL, $1, @1);
// C: 						$$->pubtable->columns = $2;
// C: 						$$->pubtable->whereClause = $3;
// C: 					}
// C: 					else
// C: 					{
// C: 						$$->name = $1;
// C: 					}
// C: 					$$->location = @1;

$$ = match crate::dialect::pg::actions::pub_obj_continuation(&mut yyframe, 1, None, 2, 3, (@1).first as i32) {
    Ok(n) => n,
    Err((msg, _loc)) => { yyerror(&yyflocs[(1) - 1], msg); YYERROR(); ast::Node::Empty }
};
}
			| ColId indirection opt_column_list OptWhereClause
				{

// C: 					$$ = makeNode(PublicationObjSpec);
// C: 					$$->pubobjtype = PUBLICATIONOBJ_CONTINUATION;
// C: 					$$->pubtable = makeNode(PublicationTable);
// C: 					$$->pubtable->relation = makeRangeVarFromQualifiedName($1, $2, @1, yyscanner);
// C: 					$$->pubtable->columns = $3;
// C: 					$$->pubtable->whereClause = $4;
// C: 					$$->location = @1;

$$ = match crate::dialect::pg::actions::pub_obj_continuation(&mut yyframe, 1, Some(2), 3, 4, (@1).first as i32) {
    Ok(n) => n,
    Err((msg, _loc)) => { yyerror(&yyflocs[(1) - 1], msg); YYERROR(); ast::Node::Empty }
};
}
			/* grammar like tablename * , ONLY tablename, ONLY ( tablename ) */
			| extended_relation_expr opt_column_list OptWhereClause
				{

// C: 					$$ = makeNode(PublicationObjSpec);
// C: 					$$->pubobjtype = PUBLICATIONOBJ_CONTINUATION;
// C: 					$$->pubtable = makeNode(PublicationTable);
// C: 					$$->pubtable->relation = $1;
// C: 					$$->pubtable->columns = $2;
// C: 					$$->pubtable->whereClause = $3;

$$ = crate::dialect::pg::actions::pub_obj_continuation_extended(&mut yyframe, 1, 2, 3);
}
			| CURRENT_SCHEMA
				{

// C: 					$$ = makeNode(PublicationObjSpec);
// C: 					$$->pubobjtype = PUBLICATIONOBJ_CONTINUATION;
// C: 					$$->location = @1;

$$ = crate::dialect::pg::actions::pub_obj_current_schema(false, (@1).first as i32);
}
				;

pub_obj_list:	PublicationObjSpec
					{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| pub_obj_list ',' PublicationObjSpec
					{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
	;

/*****************************************************************************
 *
 * ALTER PUBLICATION name SET ( options )
 *
 * ALTER PUBLICATION name ADD pub_obj [, ...]
 *
 * ALTER PUBLICATION name DROP pub_obj [, ...]
 *
 * ALTER PUBLICATION name SET pub_obj [, ...]
 *
 * pub_obj is one of:
 *
 *		TABLE table_name [, ...]
 *		TABLES IN SCHEMA schema_name [, ...]
 *
 *****************************************************************************/

AlterPublicationStmt:
			ALTER PUBLICATION name SET definition
				{

// C: 					AlterPublicationStmt *n = makeNode(AlterPublicationStmt);

// C: 					n->pubname = $3;
// C: 					n->options = $5;
// C: 					$$ = (Node *) n;

match crate::dialect::pg::actions::alter_publication(&mut yyframe, 3, None, Some(5), None)
{
    Ok(node) => $$ = node,
    Err((msg, _loc)) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| ALTER PUBLICATION name ADD_P pub_obj_list
				{

// C: 					AlterPublicationStmt *n = makeNode(AlterPublicationStmt);

// C: 					n->pubname = $3;
// C: 					n->pubobjects = $5;
// C: 					preprocess_pubobj_list(n->pubobjects, yyscanner);
// C: 					n->action = AP_AddObjects;
// C: 					$$ = (Node *) n;

match crate::dialect::pg::actions::alter_publication(&mut yyframe, 3, Some(ast::AlterPublicationAction::AddObjects), None, Some(5))
{
    Ok(node) => $$ = node,
    Err((msg, _loc)) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| ALTER PUBLICATION name SET pub_obj_list
				{

// C: 					AlterPublicationStmt *n = makeNode(AlterPublicationStmt);

// C: 					n->pubname = $3;
// C: 					n->pubobjects = $5;
// C: 					preprocess_pubobj_list(n->pubobjects, yyscanner);
// C: 					n->action = AP_SetObjects;
// C: 					$$ = (Node *) n;

match crate::dialect::pg::actions::alter_publication(&mut yyframe, 3, Some(ast::AlterPublicationAction::SetObjects), None, Some(5))
{
    Ok(node) => $$ = node,
    Err((msg, _loc)) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| ALTER PUBLICATION name DROP pub_obj_list
				{

// C: 					AlterPublicationStmt *n = makeNode(AlterPublicationStmt);

// C: 					n->pubname = $3;
// C: 					n->pubobjects = $5;
// C: 					preprocess_pubobj_list(n->pubobjects, yyscanner);
// C: 					n->action = AP_DropObjects;
// C: 					$$ = (Node *) n;

match crate::dialect::pg::actions::alter_publication(&mut yyframe, 3, Some(ast::AlterPublicationAction::DropObjects), None, Some(5))
{
    Ok(node) => $$ = node,
    Err((msg, _loc)) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
		;

/*****************************************************************************
 *
 * CREATE SUBSCRIPTION name ...
 *
 *****************************************************************************/

CreateSubscriptionStmt:
			CREATE SUBSCRIPTION name CONNECTION Sconst PUBLICATION name_list opt_definition
				{

// C: 					CreateSubscriptionStmt *n =
// C: 						makeNode(CreateSubscriptionStmt);
// C: 					n->subname = $3;
// C: 					n->conninfo = $5;
// C: 					n->publication = $7;
// C: 					n->options = $8;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::create_subscription(&mut yyframe, 3, 5, 7, 8);
}
		;

/*****************************************************************************
 *
 * ALTER SUBSCRIPTION name ...
 *
 *****************************************************************************/

AlterSubscriptionStmt:
			ALTER SUBSCRIPTION name SET definition
				{

// C: 					AlterSubscriptionStmt *n =
// C: 						makeNode(AlterSubscriptionStmt);

// C: 					n->kind = ALTER_SUBSCRIPTION_OPTIONS;
// C: 					n->subname = $3;
// C: 					n->options = $5;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_subscription(&mut yyframe, ast::AlterSubscriptionType::Options, 3, None, None, Some(5));
}
			| ALTER SUBSCRIPTION name CONNECTION Sconst
				{

// C: 					AlterSubscriptionStmt *n =
// C: 						makeNode(AlterSubscriptionStmt);

// C: 					n->kind = ALTER_SUBSCRIPTION_CONNECTION;
// C: 					n->subname = $3;
// C: 					n->conninfo = $5;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_subscription(&mut yyframe, ast::AlterSubscriptionType::Connection, 3, Some(5), None, None);
}
			| ALTER SUBSCRIPTION name REFRESH PUBLICATION opt_definition
				{

// C: 					AlterSubscriptionStmt *n =
// C: 						makeNode(AlterSubscriptionStmt);

// C: 					n->kind = ALTER_SUBSCRIPTION_REFRESH;
// C: 					n->subname = $3;
// C: 					n->options = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_subscription(&mut yyframe, ast::AlterSubscriptionType::Refresh, 3, None, None, Some(6));
}
			| ALTER SUBSCRIPTION name ADD_P PUBLICATION name_list opt_definition
				{

// C: 					AlterSubscriptionStmt *n =
// C: 						makeNode(AlterSubscriptionStmt);

// C: 					n->kind = ALTER_SUBSCRIPTION_ADD_PUBLICATION;
// C: 					n->subname = $3;
// C: 					n->publication = $6;
// C: 					n->options = $7;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_subscription(&mut yyframe, ast::AlterSubscriptionType::AddPublication, 3, None, Some(6), Some(7));
}
			| ALTER SUBSCRIPTION name DROP PUBLICATION name_list opt_definition
				{

// C: 					AlterSubscriptionStmt *n =
// C: 						makeNode(AlterSubscriptionStmt);

// C: 					n->kind = ALTER_SUBSCRIPTION_DROP_PUBLICATION;
// C: 					n->subname = $3;
// C: 					n->publication = $6;
// C: 					n->options = $7;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_subscription(&mut yyframe, ast::AlterSubscriptionType::DropPublication, 3, None, Some(6), Some(7));
}
			| ALTER SUBSCRIPTION name SET PUBLICATION name_list opt_definition
				{

// C: 					AlterSubscriptionStmt *n =
// C: 						makeNode(AlterSubscriptionStmt);

// C: 					n->kind = ALTER_SUBSCRIPTION_SET_PUBLICATION;
// C: 					n->subname = $3;
// C: 					n->publication = $6;
// C: 					n->options = $7;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_subscription(&mut yyframe, ast::AlterSubscriptionType::SetPublication, 3, None, Some(6), Some(7));
}
			| ALTER SUBSCRIPTION name ENABLE_P
				{

// C: 					AlterSubscriptionStmt *n =
// C: 						makeNode(AlterSubscriptionStmt);

// C: 					n->kind = ALTER_SUBSCRIPTION_ENABLED;
// C: 					n->subname = $3;
// C: 					n->options = list_make1(makeDefElem("enabled",
// C: 											(Node *) makeBoolean(true), @1));
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::subscription_enabled(&mut yyframe, 3, true, (@1).first as i32);
}
			| ALTER SUBSCRIPTION name DISABLE_P
				{

// C: 					AlterSubscriptionStmt *n =
// C: 						makeNode(AlterSubscriptionStmt);

// C: 					n->kind = ALTER_SUBSCRIPTION_ENABLED;
// C: 					n->subname = $3;
// C: 					n->options = list_make1(makeDefElem("enabled",
// C: 											(Node *) makeBoolean(false), @1));
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::subscription_enabled(&mut yyframe, 3, false, (@1).first as i32);
}
			| ALTER SUBSCRIPTION name SKIP definition
				{

// C: 					AlterSubscriptionStmt *n =
// C: 						makeNode(AlterSubscriptionStmt);

// C: 					n->kind = ALTER_SUBSCRIPTION_SKIP;
// C: 					n->subname = $3;
// C: 					n->options = $5;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_subscription(&mut yyframe, ast::AlterSubscriptionType::Skip, 3, None, None, Some(5));
}
		;

/*****************************************************************************
 *
 * DROP SUBSCRIPTION [ IF EXISTS ] name
 *
 *****************************************************************************/

DropSubscriptionStmt: DROP SUBSCRIPTION name opt_drop_behavior
				{

// C: 					DropSubscriptionStmt *n = makeNode(DropSubscriptionStmt);

// C: 					n->subname = $3;
// C: 					n->missing_ok = false;
// C: 					n->behavior = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_subscription(&mut yyframe, 3, 4, false);
}
				|  DROP SUBSCRIPTION IF_P EXISTS name opt_drop_behavior
				{

// C: 					DropSubscriptionStmt *n = makeNode(DropSubscriptionStmt);

// C: 					n->subname = $5;
// C: 					n->missing_ok = true;
// C: 					n->behavior = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_subscription(&mut yyframe, 5, 6, true);
}
		;

/*****************************************************************************
 *
 *		QUERY:	Define Rewrite Rule
 *
 *****************************************************************************/

RuleStmt:	CREATE opt_or_replace RULE name AS
			ON event TO qualified_name where_clause
			DO opt_instead RuleActionList
				{

// C: 					RuleStmt   *n = makeNode(RuleStmt);

// C: 					n->replace = $2;
// C: 					n->relation = $9;
// C: 					n->rulename = $4;
// C: 					n->whereClause = $10;
// C: 					n->event = $7;
// C: 					n->instead = $12;
// C: 					n->actions = $13;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::rule_stmt(&mut yyframe, 2, 4, 7, 9, 10, 12, 13);
}
		;

RuleActionList:
			NOTHING									{
// C:  $$ = NIL;
$$ = Vec::new();
}
			| RuleActionStmt						{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| '(' RuleActionMulti ')'				{
// C:  $$ = $2;
$$ = crate::dialect::pg::actions::take_list(&mut yyframe, 2);
}
		;

/* the thrashing around here is to discard "empty" statements... */
RuleActionMulti:
			RuleActionMulti ';' RuleActionStmtOrEmpty
				{
// C:  if ($3 != NULL)
// C: 					$$ = lappend($1, $3);
// C: 				  else
// C: 					$$ = $1;

$$ = crate::dialect::pg::actions::rule_action_multi_push(&mut yyframe, 1, 3);
}
			| RuleActionStmtOrEmpty
				{
// C:  if ($1 != NULL)
// C: 					$$ = list_make1($1);
// C: 				  else
// C: 					$$ = NIL;

$$ = crate::dialect::pg::actions::rule_action_multi_first(&mut yyframe, 1);
}
		;

RuleActionStmt:
			SelectStmt
			| InsertStmt
			| UpdateStmt
			| DeleteStmt
			| NotifyStmt
		;

RuleActionStmtOrEmpty:
			RuleActionStmt							{
// C:  $$ = $1;
$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 1);
}
			|	/*EMPTY*/							{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

event:		SELECT									{
// C:  $$ = CMD_SELECT;
$$ = 1; // CMD_SELECT（nodes.h 判别值）
}
			| UPDATE								{
// C:  $$ = CMD_UPDATE;
$$ = 2; // CMD_UPDATE
}
			| DELETE_P								{
// C:  $$ = CMD_DELETE;
$$ = 4; // CMD_DELETE
}
			| INSERT								{
// C:  $$ = CMD_INSERT;
$$ = 3; // CMD_INSERT
}
		 ;

opt_instead:
			INSTEAD									{
// C:  $$ = true;
$$ = true;
}
			| ALSO									{
// C:  $$ = false;
$$ = false;
}
			| /*EMPTY*/								{
// C:  $$ = false;
$$ = false;
}
		;


/*****************************************************************************
 *
 *		QUERY:
 *				NOTIFY <identifier> can appear both in rule bodies and
 *				as a query-level command
 *
 *****************************************************************************/

NotifyStmt: NOTIFY ColId notify_payload
				{

// C: 					NotifyStmt *n = makeNode(NotifyStmt);

// C: 					n->conditionname = $2;
// C: 					n->payload = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::notify(&mut yyframe, 2, 3);
}
		;

notify_payload:
			',' Sconst							{
// C:  $$ = $2;
$$ = $2;
}
			| /*EMPTY*/							{
// C:  $$ = NULL;
$$ = String::new();
}
		;

ListenStmt: LISTEN ColId
				{

// C: 					ListenStmt *n = makeNode(ListenStmt);

// C: 					n->conditionname = $2;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::listen(&mut yyframe, 2);
}
		;

UnlistenStmt:
			UNLISTEN ColId
				{

// C: 					UnlistenStmt *n = makeNode(UnlistenStmt);

// C: 					n->conditionname = $2;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::unlisten(&mut yyframe, Some(2));
}
			| UNLISTEN '*'
				{

// C: 					UnlistenStmt *n = makeNode(UnlistenStmt);

// C: 					n->conditionname = NULL;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::unlisten(&mut yyframe, None);
}
		;


/*****************************************************************************
 *
 *		Transactions:
 *
 *		BEGIN / COMMIT / ROLLBACK
 *		(also older versions END / ABORT)
 *
 *****************************************************************************/

TransactionStmt:
			ABORT_P opt_transaction opt_transaction_chain
				{

// C: 					TransactionStmt *n = makeNode(TransactionStmt);

// C: 					n->kind = TRANS_STMT_ROLLBACK;
// C: 					n->options = NIL;
// C: 					n->chain = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::transaction_stmt(&mut yyframe, ast::TransactionStmtKind::Rollback, None, Some(3), None, None);
}
			| START TRANSACTION transaction_mode_list_or_empty
				{

// C: 					TransactionStmt *n = makeNode(TransactionStmt);

// C: 					n->kind = TRANS_STMT_START;
// C: 					n->options = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::transaction_stmt(&mut yyframe, ast::TransactionStmtKind::Start, Some(3), None, None, None);
}
			| COMMIT opt_transaction opt_transaction_chain
				{

// C: 					TransactionStmt *n = makeNode(TransactionStmt);

// C: 					n->kind = TRANS_STMT_COMMIT;
// C: 					n->options = NIL;
// C: 					n->chain = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::transaction_stmt(&mut yyframe, ast::TransactionStmtKind::Commit, None, Some(3), None, None);
}
			| ROLLBACK opt_transaction opt_transaction_chain
				{

// C: 					TransactionStmt *n = makeNode(TransactionStmt);

// C: 					n->kind = TRANS_STMT_ROLLBACK;
// C: 					n->options = NIL;
// C: 					n->chain = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::transaction_stmt(&mut yyframe, ast::TransactionStmtKind::Rollback, None, Some(3), None, None);
}
			| SAVEPOINT ColId
				{

// C: 					TransactionStmt *n = makeNode(TransactionStmt);

// C: 					n->kind = TRANS_STMT_SAVEPOINT;
// C: 					n->savepoint_name = $2;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::transaction_stmt(&mut yyframe, ast::TransactionStmtKind::Savepoint, None, None, Some(2), None);
}
			| RELEASE SAVEPOINT ColId
				{

// C: 					TransactionStmt *n = makeNode(TransactionStmt);

// C: 					n->kind = TRANS_STMT_RELEASE;
// C: 					n->savepoint_name = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::transaction_stmt(&mut yyframe, ast::TransactionStmtKind::Release, None, None, Some(3), None);
}
			| RELEASE ColId
				{

// C: 					TransactionStmt *n = makeNode(TransactionStmt);

// C: 					n->kind = TRANS_STMT_RELEASE;
// C: 					n->savepoint_name = $2;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::transaction_stmt(&mut yyframe, ast::TransactionStmtKind::Release, None, None, Some(2), None);
}
			| ROLLBACK opt_transaction TO SAVEPOINT ColId
				{

// C: 					TransactionStmt *n = makeNode(TransactionStmt);

// C: 					n->kind = TRANS_STMT_ROLLBACK_TO;
// C: 					n->savepoint_name = $5;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::transaction_stmt(&mut yyframe, ast::TransactionStmtKind::RollbackTo, None, None, Some(5), None);
}
			| ROLLBACK opt_transaction TO ColId
				{

// C: 					TransactionStmt *n = makeNode(TransactionStmt);

// C: 					n->kind = TRANS_STMT_ROLLBACK_TO;
// C: 					n->savepoint_name = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::transaction_stmt(&mut yyframe, ast::TransactionStmtKind::RollbackTo, None, None, Some(4), None);
}
			| PREPARE TRANSACTION Sconst
				{

// C: 					TransactionStmt *n = makeNode(TransactionStmt);

// C: 					n->kind = TRANS_STMT_PREPARE;
// C: 					n->gid = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::transaction_stmt(&mut yyframe, ast::TransactionStmtKind::Prepare, None, None, None, Some(3));
}
			| COMMIT PREPARED Sconst
				{

// C: 					TransactionStmt *n = makeNode(TransactionStmt);

// C: 					n->kind = TRANS_STMT_COMMIT_PREPARED;
// C: 					n->gid = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::transaction_stmt(&mut yyframe, ast::TransactionStmtKind::CommitPrepared, None, None, None, Some(3));
}
			| ROLLBACK PREPARED Sconst
				{

// C: 					TransactionStmt *n = makeNode(TransactionStmt);

// C: 					n->kind = TRANS_STMT_ROLLBACK_PREPARED;
// C: 					n->gid = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::transaction_stmt(&mut yyframe, ast::TransactionStmtKind::RollbackPrepared, None, None, None, Some(3));
}
		;

TransactionStmtLegacy:
			BEGIN_P opt_transaction transaction_mode_list_or_empty
				{

// C: 					TransactionStmt *n = makeNode(TransactionStmt);

// C: 					n->kind = TRANS_STMT_BEGIN;
// C: 					n->options = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::transaction_stmt(&mut yyframe, ast::TransactionStmtKind::Begin, Some(3), None, None, None);
}
			| END_P opt_transaction opt_transaction_chain
				{

// C: 					TransactionStmt *n = makeNode(TransactionStmt);

// C: 					n->kind = TRANS_STMT_COMMIT;
// C: 					n->options = NIL;
// C: 					n->chain = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::transaction_stmt(&mut yyframe, ast::TransactionStmtKind::Commit, None, Some(3), None, None);
}
		;

opt_transaction:	WORK
			| TRANSACTION
			| /*EMPTY*/
		;

transaction_mode_item:
			ISOLATION LEVEL iso_level
					{
// C:  $$ = makeDefElem("transaction_isolation",
// C: 									   makeStringConst($3, @3), @1);
$$ = crate::dialect::pg::actions::mode_isolation(&mut yyframe, @1.first as i32, @3.first as i32);
}
			| READ ONLY
					{
// C:  $$ = makeDefElem("transaction_read_only",
// C: 									   makeIntConst(true, @1), @1);
$$ = crate::dialect::pg::actions::mode_flag("transaction_read_only", true, @1.first as i32);
}
			| READ WRITE
					{
// C:  $$ = makeDefElem("transaction_read_only",
// C: 									   makeIntConst(false, @1), @1);
$$ = crate::dialect::pg::actions::mode_flag("transaction_read_only", false, @1.first as i32);
}
			| DEFERRABLE
					{
// C:  $$ = makeDefElem("transaction_deferrable",
// C: 									   makeIntConst(true, @1), @1);
$$ = crate::dialect::pg::actions::mode_flag("transaction_deferrable", true, @1.first as i32);
}
			| NOT DEFERRABLE
					{
// C:  $$ = makeDefElem("transaction_deferrable",
// C: 									   makeIntConst(false, @1), @1);
$$ = crate::dialect::pg::actions::mode_flag("transaction_deferrable", false, @1.first as i32);
}
		;

/* Syntax with commas is SQL-spec, without commas is Postgres historical */
transaction_mode_list:
			transaction_mode_item
					{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| transaction_mode_list ',' transaction_mode_item
					{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
			| transaction_mode_list transaction_mode_item
					{
// C:  $$ = lappend($1, $2);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
		;

transaction_mode_list_or_empty:
			transaction_mode_list
			| /* EMPTY */
					{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

opt_transaction_chain:
			AND CHAIN		{
// C:  $$ = true;
$$ = true;
}
			| AND NO CHAIN	{
// C:  $$ = false;
$$ = false;
}
			| /* EMPTY */	{
// C:  $$ = false;
$$ = false;
}
		;


/*****************************************************************************
 *
 *	QUERY:
 *		CREATE [ OR REPLACE ] [ TEMP ] VIEW <viewname> '('target-list ')'
 *			AS <query> [ WITH [ CASCADED | LOCAL ] CHECK OPTION ]
 *
 *****************************************************************************/

ViewStmt: CREATE OptTemp VIEW qualified_name opt_column_list opt_reloptions
				AS SelectStmt opt_check_option
				{

// C: 					ViewStmt   *n = makeNode(ViewStmt);

// C: 					n->view = $4;
// C: 					n->view->relpersistence = $2;
// C: 					n->aliases = $5;
// C: 					n->query = $8;
// C: 					n->replace = false;
// C: 					n->options = $6;
// C: 					n->withCheckOption = $9;
// C: 					$$ = (Node *) n;
let persistence: i64 = $2;
if persistence != ('p' as i64) {
    yyerror(&yyflocs[(2) - 1], "CREATE TEMP/UNLOGGED VIEW is not supported");
    YYERROR();
}
let check_option: i64 = $9;
if check_option != 0 {
    yyerror(&yyflocs[(9) - 1], "WITH CHECK OPTION is not supported");
    YYERROR();
}
let mut view = $4;
view.relpersistence = 'p';
let mut n = ast::ViewStmt::default();
n.view = *view;
n.aliases = $5;
n.query = Box::new($8);
n.replace = false;
n.options = Vec::new();
n.with_check_option = 0;
$$ = ast::Node::ViewStmt(Box::new(n));
}
		| CREATE OR REPLACE OptTemp VIEW qualified_name opt_column_list opt_reloptions
				AS SelectStmt opt_check_option
				{

// C: 					ViewStmt   *n = makeNode(ViewStmt);

// C: 					n->view = $6;
// C: 					n->view->relpersistence = $4;
// C: 					n->aliases = $7;
// C: 					n->query = $10;
// C: 					n->replace = true;
// C: 					n->options = $8;
// C: 					n->withCheckOption = $11;
// C: 					$$ = (Node *) n;
let persistence: i64 = $4;
if persistence != ('p' as i64) {
    yyerror(&yyflocs[(4) - 1], "CREATE TEMP/UNLOGGED VIEW is not supported");
    YYERROR();
}
let check_option: i64 = $11;
if check_option != 0 {
    yyerror(&yyflocs[(11) - 1], "WITH CHECK OPTION is not supported");
    YYERROR();
}
let mut view = $6;
view.relpersistence = 'p';
let mut n = ast::ViewStmt::default();
n.view = *view;
n.aliases = $7;
n.query = Box::new($10);
n.replace = true;
n.options = Vec::new();
n.with_check_option = 0;
$$ = ast::Node::ViewStmt(Box::new(n));
}
		| CREATE OptTemp VIEW IF_P NOT EXISTS qualified_name opt_column_list opt_reloptions
				AS SelectStmt opt_check_option
				{
// CREATE VIEW IF NOT EXISTS 不在 PostgreSQL 语法中（REL_16）：显式拒绝，
// 避免通用 syntax error 掩盖用户意图。
yyerror(&yyflocs[(4) - 1], "CREATE VIEW IF NOT EXISTS is not supported by PostgreSQL");
YYERROR();
}
		| CREATE OR REPLACE OptTemp VIEW IF_P NOT EXISTS qualified_name opt_column_list opt_reloptions
				AS SelectStmt opt_check_option
				{
// 同上：OR REPLACE 与 IF NOT EXISTS 互斥且后者不存在于上游语法。
yyerror(&yyflocs[(7) - 1], "CREATE VIEW IF NOT EXISTS is not supported by PostgreSQL");
YYERROR();
}
		| CREATE OptTemp RECURSIVE VIEW qualified_name '(' columnList ')' opt_reloptions
				AS SelectStmt opt_check_option
				{

// C: 					ViewStmt   *n = makeNode(ViewStmt);

// C: 					n->view = $5;
// C: 					n->view->relpersistence = $2;
// C: 					n->aliases = $7;
// C: 					n->query = makeRecursiveViewSelect(n->view->relname, n->aliases, $11);
// C: 					n->replace = false;
// C: 					n->options = $9;
// C: 					n->withCheckOption = $12;
// C: 					if (n->withCheckOption != NO_CHECK_OPTION)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_FEATURE_NOT_SUPPORTED),
// C: 								 errmsg("WITH CHECK OPTION not supported on recursive views"),
// C: 								 parser_errposition(@12)));
// C: 					$$ = (Node *) n;

// opt_check_option 已在规则内拒绝一切 WITH CHECK OPTION 形态（上游
// recursive 专属文案在其语义层，规则层不可达——见 ACTION-TRANSLATION §4.22）。
// opt_reloptions 同理在规则内拒绝 WITH (…) 非空形态。
let persistence: i64 = $2;
if persistence != ('p' as i64) {
    yyerror(&yyflocs[(2) - 1], "CREATE TEMP/UNLOGGED VIEW is not supported");
    YYERROR();
}
$$ = crate::dialect::pg::actions::recursive_view_stmt(&mut yyframe, 5, 7, 11, false);
}
			| CREATE OR REPLACE OptTemp RECURSIVE VIEW qualified_name '(' columnList ')' opt_reloptions
				AS SelectStmt opt_check_option
				{

// C: 					ViewStmt   *n = makeNode(ViewStmt);

// C: 					n->view = $7;
// C: 					n->view->relpersistence = $4;
// C: 					n->aliases = $9;
// C: 					n->query = makeRecursiveViewSelect(n->view->relname, n->aliases, $13);
// C: 					n->replace = true;
// C: 					n->options = $11;
// C: 					n->withCheckOption = $14;
// C: 					if (n->withCheckOption != NO_CHECK_OPTION)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_FEATURE_NOT_SUPPORTED),
// C: 								 errmsg("WITH CHECK OPTION not supported on recursive views"),
// C: 								 parser_errposition(@14)));
// C: 					$$ = (Node *) n;

let persistence: i64 = $4;
if persistence != ('p' as i64) {
    yyerror(&yyflocs[(4) - 1], "CREATE TEMP/UNLOGGED VIEW is not supported");
    YYERROR();
}
$$ = crate::dialect::pg::actions::recursive_view_stmt(&mut yyframe, 7, 9, 13, true);
}

		;

opt_check_option:
		WITH CHECK OPTION				{
// C:  $$ = CASCADED_CHECK_OPTION;
yyerror(&yyflocs[(1) - 1], "WITH CHECK OPTION is not supported");
YYERROR();
$$ = 1;
}
		| WITH CASCADED CHECK OPTION	{
// C:  $$ = CASCADED_CHECK_OPTION;
yyerror(&yyflocs[(1) - 1], "WITH CHECK OPTION is not supported");
YYERROR();
$$ = 1;
}
		| WITH LOCAL CHECK OPTION		{
// C:  $$ = LOCAL_CHECK_OPTION;
yyerror(&yyflocs[(1) - 1], "WITH CHECK OPTION is not supported");
YYERROR();
$$ = 2;
}
		| /* EMPTY */					{
// C:  $$ = NO_CHECK_OPTION;
$$ = 0;
}
		;

/*****************************************************************************
 *
 *		QUERY:
 *				LOAD "filename"
 *
 *****************************************************************************/

LoadStmt:	LOAD file_name
				{

// C: 					LoadStmt   *n = makeNode(LoadStmt);

// C: 					n->filename = $2;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::load(&mut yyframe, 2);
}
		;


/*****************************************************************************
 *
 *		CREATE DATABASE
 *
 *****************************************************************************/

CreatedbStmt:
			CREATE DATABASE name opt_with createdb_opt_list
				{

// C: 					CreatedbStmt *n = makeNode(CreatedbStmt);

// C: 					n->dbname = $3;
// C: 					n->options = $5;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::createdb(&mut yyframe, 3, 5);
}
		;

createdb_opt_list:
			createdb_opt_items						{
// C:  $$ = $1;
$$ = $1;
}
			| /* EMPTY */							{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

createdb_opt_items:
			createdb_opt_item						{
// C:  $$ = list_make1($1);
$$ = vec![$1];
}
			| createdb_opt_items createdb_opt_item	{
// C:  $$ = lappend($1, $2);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
		;

/* 第二十八片：createdb_opt_item 恒产出 DefElem 节点，改走既有 <node>
 * 通道（上游 <defelt> 不加 union 成员——D-42 口径）。 */
createdb_opt_item:
			createdb_opt_name opt_equal NumericOnly
				{

// C: 					$$ = makeDefElem($1, $3, @1);

$$ = crate::dialect::pg::actions::createdb_opt_numeric(&mut yyframe, 1, 3, yyflocs[(1) - 1].first as i32);
}
			| createdb_opt_name opt_equal opt_boolean_or_string
				{

// C: 					$$ = makeDefElem($1, (Node *) makeString($3), @1);

$$ = crate::dialect::pg::actions::createdb_opt_str(&mut yyframe, 1, 3, yyflocs[(1) - 1].first as i32);
}
			| createdb_opt_name opt_equal DEFAULT
				{

// C: 					$$ = makeDefElem($1, NULL, @1);

$$ = crate::dialect::pg::actions::createdb_opt_default(&mut yyframe, 1, yyflocs[(1) - 1].first as i32);
}
		;

/*
 * Ideally we'd use ColId here, but that causes shift/reduce conflicts against
 * the ALTER DATABASE SET/RESET syntaxes.  Instead call out specific keywords
 * we need, and allow IDENT so that database option names don't have to be
 * parser keywords unless they are already keywords for other reasons.
 *
 * XXX this coding technique is fragile since if someone makes a formerly
 * non-keyword option name into a keyword and forgets to add it here, the
 * option will silently break.  Best defense is to provide a regression test
 * exercising every such option, at least at the syntax level.
 */
createdb_opt_name:
			IDENT							{
// C:  $$ = $1;
$$ = $1;
}
			| CONNECTION LIMIT				{
// C:  $$ = pstrdup("connection_limit");
$$ = "connection_limit".to_string();
}
			| ENCODING						{
// C:  $$ = pstrdup($1);
$$ = "encoding".to_string();
}
			| LOCATION						{
// C:  $$ = pstrdup($1);
$$ = "location".to_string();
}
			| OWNER							{
// C:  $$ = pstrdup($1);
$$ = "owner".to_string();
}
			| TABLESPACE					{
// C:  $$ = pstrdup($1);
$$ = "tablespace".to_string();
}
			| TEMPLATE						{
// C:  $$ = pstrdup($1);
$$ = "template".to_string();
}
		;

/*
 *	Though the equals sign doesn't match other WITH options, pg_dump uses
 *	equals for backward compatibility, and it doesn't seem worth removing it.
 */
opt_equal:	'='
			| /*EMPTY*/
		;


/*****************************************************************************
 *
 *		ALTER DATABASE
 *
 *****************************************************************************/

AlterDatabaseStmt:
			ALTER DATABASE name WITH createdb_opt_list
				 {

// C: 					AlterDatabaseStmt *n = makeNode(AlterDatabaseStmt);

// C: 					n->dbname = $3;
// C: 					n->options = $5;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_database(&mut yyframe, 3, 5);
}
			| ALTER DATABASE name createdb_opt_list
				 {

// C: 					AlterDatabaseStmt *n = makeNode(AlterDatabaseStmt);

// C: 					n->dbname = $3;
// C: 					n->options = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_database(&mut yyframe, 3, 4);
}
			| ALTER DATABASE name SET TABLESPACE name
				 {

// C: 					AlterDatabaseStmt *n = makeNode(AlterDatabaseStmt);

// C: 					n->dbname = $3;
// C: 					n->options = list_make1(makeDefElem("tablespace",
// C: 														(Node *) makeString($6), @6));
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_database_set_tablespace(&mut yyframe, 3, 6, yyflocs[(6) - 1].first as i32);
}
			| ALTER DATABASE name REFRESH COLLATION VERSION_P
				 {

// C: 					AlterDatabaseRefreshCollStmt *n = makeNode(AlterDatabaseRefreshCollStmt);

// C: 					n->dbname = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_database_refresh_coll(&mut yyframe, 3);
}
		;

AlterDatabaseSetStmt:
			ALTER DATABASE name SetResetClause
				{

// C: 					AlterDatabaseSetStmt *n = makeNode(AlterDatabaseSetStmt);

// C: 					n->dbname = $3;
// C: 					n->setstmt = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_database_set(&mut yyframe, 3, 4);
}
		;


/*****************************************************************************
 *
 *		DROP DATABASE [ IF EXISTS ] dbname [ [ WITH ] ( options ) ]
 *
 * This is implicitly CASCADE, no need for drop behavior
 *****************************************************************************/

DropdbStmt: DROP DATABASE name
				{

// C: 					DropdbStmt *n = makeNode(DropdbStmt);

// C: 					n->dbname = $3;
// C: 					n->missing_ok = false;
// C: 					n->options = NULL;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_db(&mut yyframe, 3, false, None);
}
			| DROP DATABASE IF_P EXISTS name
				{

// C: 					DropdbStmt *n = makeNode(DropdbStmt);

// C: 					n->dbname = $5;
// C: 					n->missing_ok = true;
// C: 					n->options = NULL;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_db(&mut yyframe, 5, true, None);
}
			| DROP DATABASE name opt_with '(' drop_option_list ')'
				{

// C: 					DropdbStmt *n = makeNode(DropdbStmt);

// C: 					n->dbname = $3;
// C: 					n->missing_ok = false;
// C: 					n->options = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_db(&mut yyframe, 3, false, Some(6));
}
			| DROP DATABASE IF_P EXISTS name opt_with '(' drop_option_list ')'
				{

// C: 					DropdbStmt *n = makeNode(DropdbStmt);

// C: 					n->dbname = $5;
// C: 					n->missing_ok = true;
// C: 					n->options = $8;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::drop_db(&mut yyframe, 5, true, Some(8));
}
		;

drop_option_list:
			drop_option
				{

// C: 					$$ = list_make1((Node *) $1);

$$ = vec![$1];
}
			| drop_option_list ',' drop_option
				{

// C: 					$$ = lappend($1, (Node *) $3);

$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

/*
 * Currently only the FORCE option is supported, but the syntax is designed
 * to be extensible so that we can add more options in the future if required.
 */
drop_option:
			FORCE
				{

// C: 					$$ = makeDefElem("force", NULL, @1);

/* 第二十八片：drop_option 恒产出 DefElem 节点，改走既有 <node> 通道
 * （上游 <defelt> 不加 union 成员——D-42 口径）。 */
$$ = crate::dialect::pg::actions::drop_option_force(yyflocs[(1) - 1].first as i32);
}
		;

/*****************************************************************************
 *
 *		ALTER COLLATION
 *
 *****************************************************************************/

AlterCollationStmt: ALTER COLLATION any_name REFRESH VERSION_P
				{

// C: 					AlterCollationStmt *n = makeNode(AlterCollationStmt);

// C: 					n->collname = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_collation(&mut yyframe, 3);
}
		;


/*****************************************************************************
 *
 *		ALTER SYSTEM
 *
 * This is used to change configuration parameters persistently.
 *****************************************************************************/

AlterSystemStmt:
			ALTER SYSTEM_P SET generic_set
				{

// C: 					AlterSystemStmt *n = makeNode(AlterSystemStmt);

// C: 					n->setstmt = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_system(&mut yyframe, 4);
}
			| ALTER SYSTEM_P RESET generic_reset
				{

// C: 					AlterSystemStmt *n = makeNode(AlterSystemStmt);

// C: 					n->setstmt = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_system(&mut yyframe, 4);
}
		;


/*****************************************************************************
 *
 * Manipulate a domain
 *
 *****************************************************************************/

CreateDomainStmt:
			CREATE DOMAIN_P any_name opt_as Typename ColQualList
				{

// C: 					CreateDomainStmt *n = makeNode(CreateDomainStmt);

// C: 					n->domainname = $3;
// C: 					n->typeName = $5;
// C: 					SplitColQualList($6, &n->constraints, &n->collClause,
// C: 									 yyscanner);
// C: 					$$ = (Node *) n;

match crate::dialect::pg::actions::create_domain(&mut yyframe, 3, 5, 6) {
    Ok(node) => $$ = node,
    Err(()) => {
        yyerror(&yyflocs[(6) - 1], "multiple COLLATE clauses not allowed");
        YYERROR();
    }
}
}
		;

AlterDomainStmt:
			/* ALTER DOMAIN <domain> {SET DEFAULT <expr>|DROP DEFAULT} */
			ALTER DOMAIN_P any_name alter_column_default
				{

// C: 					AlterDomainStmt *n = makeNode(AlterDomainStmt);

// C: 					n->subtype = 'T';
// C: 					n->typeName = $3;
// C: 					n->def = $4;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_domain_default(&mut yyframe, 3, 4);
}
			/* ALTER DOMAIN <domain> DROP NOT NULL */
			| ALTER DOMAIN_P any_name DROP NOT NULL_P
				{

// C: 					AlterDomainStmt *n = makeNode(AlterDomainStmt);

// C: 					n->subtype = 'N';
// C: 					n->typeName = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_domain_flag(&mut yyframe, 'N', 3);
}
			/* ALTER DOMAIN <domain> SET NOT NULL */
			| ALTER DOMAIN_P any_name SET NOT NULL_P
				{

// C: 					AlterDomainStmt *n = makeNode(AlterDomainStmt);

// C: 					n->subtype = 'O';
// C: 					n->typeName = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_domain_flag(&mut yyframe, 'O', 3);
}
			/* ALTER DOMAIN <domain> ADD CONSTRAINT ... */
			| ALTER DOMAIN_P any_name ADD_P TableConstraint
				{

// C: 					AlterDomainStmt *n = makeNode(AlterDomainStmt);

// C: 					n->subtype = 'C';
// C: 					n->typeName = $3;
// C: 					n->def = $5;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_domain_add_constraint(&mut yyframe, 3, 5);
}
			/* ALTER DOMAIN <domain> DROP CONSTRAINT <name> [RESTRICT|CASCADE] */
			| ALTER DOMAIN_P any_name DROP CONSTRAINT name opt_drop_behavior
				{

// C: 					AlterDomainStmt *n = makeNode(AlterDomainStmt);

// C: 					n->subtype = 'X';
// C: 					n->typeName = $3;
// C: 					n->name = $6;
// C: 					n->behavior = $7;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_domain_constraint(&mut yyframe, 'X', 3, 6, Some(7), false);
}
			/* ALTER DOMAIN <domain> DROP CONSTRAINT IF EXISTS <name> [RESTRICT|CASCADE] */
			| ALTER DOMAIN_P any_name DROP CONSTRAINT IF_P EXISTS name opt_drop_behavior
				{

// C: 					AlterDomainStmt *n = makeNode(AlterDomainStmt);

// C: 					n->subtype = 'X';
// C: 					n->typeName = $3;
// C: 					n->name = $8;
// C: 					n->behavior = $9;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_domain_constraint(&mut yyframe, 'X', 3, 8, Some(9), true);
}
			/* ALTER DOMAIN <domain> VALIDATE CONSTRAINT <name> */
			| ALTER DOMAIN_P any_name VALIDATE CONSTRAINT name
				{

// C: 					AlterDomainStmt *n = makeNode(AlterDomainStmt);

// C: 					n->subtype = 'V';
// C: 					n->typeName = $3;
// C: 					n->name = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_domain_constraint(&mut yyframe, 'V', 3, 6, None, false);
}
			;

opt_as:		AS
			| /* EMPTY */
		;


/*****************************************************************************
 *
 * Manipulate a text search dictionary or configuration
 *
 *****************************************************************************/

AlterTSDictionaryStmt:
			ALTER TEXT_P SEARCH DICTIONARY any_name definition
				{

// C: 					AlterTSDictionaryStmt *n = makeNode(AlterTSDictionaryStmt);

// C: 					n->dictname = $5;
// C: 					n->options = $6;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_ts_dictionary(&mut yyframe, 5, 6);
}
		;

AlterTSConfigurationStmt:
			ALTER TEXT_P SEARCH CONFIGURATION any_name ADD_P MAPPING FOR name_list any_with any_name_list
				{

// C: 					AlterTSConfigurationStmt *n = makeNode(AlterTSConfigurationStmt);

// C: 					n->kind = ALTER_TSCONFIG_ADD_MAPPING;
// C: 					n->cfgname = $5;
// C: 					n->tokentype = $9;
// C: 					n->dicts = $11;
// C: 					n->override = false;
// C: 					n->replace = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_ts_configuration(&mut yyframe, ast::AlterTsConfigKind::AddMapping, 5, Some(9), Some(11), false, false, false);
}
			| ALTER TEXT_P SEARCH CONFIGURATION any_name ALTER MAPPING FOR name_list any_with any_name_list
				{

// C: 					AlterTSConfigurationStmt *n = makeNode(AlterTSConfigurationStmt);

// C: 					n->kind = ALTER_TSCONFIG_ALTER_MAPPING_FOR_TOKEN;
// C: 					n->cfgname = $5;
// C: 					n->tokentype = $9;
// C: 					n->dicts = $11;
// C: 					n->override = true;
// C: 					n->replace = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_ts_configuration(&mut yyframe, ast::AlterTsConfigKind::AlterMappingForToken, 5, Some(9), Some(11), true, false, false);
}
			| ALTER TEXT_P SEARCH CONFIGURATION any_name ALTER MAPPING REPLACE any_name any_with any_name
				{

// C: 					AlterTSConfigurationStmt *n = makeNode(AlterTSConfigurationStmt);

// C: 					n->kind = ALTER_TSCONFIG_REPLACE_DICT;
// C: 					n->cfgname = $5;
// C: 					n->tokentype = NIL;
// C: 					n->dicts = list_make2($9,$11);
// C: 					n->override = false;
// C: 					n->replace = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_ts_configuration_replace(&mut yyframe, ast::AlterTsConfigKind::ReplaceDict, 5, None, 9, 11, false);
}
			| ALTER TEXT_P SEARCH CONFIGURATION any_name ALTER MAPPING FOR name_list REPLACE any_name any_with any_name
				{

// C: 					AlterTSConfigurationStmt *n = makeNode(AlterTSConfigurationStmt);

// C: 					n->kind = ALTER_TSCONFIG_REPLACE_DICT_FOR_TOKEN;
// C: 					n->cfgname = $5;
// C: 					n->tokentype = $9;
// C: 					n->dicts = list_make2($11,$13);
// C: 					n->override = false;
// C: 					n->replace = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_ts_configuration_replace(&mut yyframe, ast::AlterTsConfigKind::ReplaceDictForToken, 5, Some(9), 11, 13, false);
}
			| ALTER TEXT_P SEARCH CONFIGURATION any_name DROP MAPPING FOR name_list
				{

// C: 					AlterTSConfigurationStmt *n = makeNode(AlterTSConfigurationStmt);

// C: 					n->kind = ALTER_TSCONFIG_DROP_MAPPING;
// C: 					n->cfgname = $5;
// C: 					n->tokentype = $9;
// C: 					n->missing_ok = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_ts_configuration(&mut yyframe, ast::AlterTsConfigKind::DropMapping, 5, Some(9), None, false, false, false);
}
			| ALTER TEXT_P SEARCH CONFIGURATION any_name DROP MAPPING IF_P EXISTS FOR name_list
				{

// C: 					AlterTSConfigurationStmt *n = makeNode(AlterTSConfigurationStmt);

// C: 					n->kind = ALTER_TSCONFIG_DROP_MAPPING;
// C: 					n->cfgname = $5;
// C: 					n->tokentype = $11;
// C: 					n->missing_ok = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::alter_ts_configuration(&mut yyframe, ast::AlterTsConfigKind::DropMapping, 5, Some(11), None, false, false, true);
}
		;

/* Use this if TIME or ORDINALITY after WITH should be taken as an identifier */
any_with:	WITH
			| WITH_LA
		;


/*****************************************************************************
 *
 * Manipulate a conversion
 *
 *		CREATE [DEFAULT] CONVERSION <conversion_name>
 *		FOR <encoding_name> TO <encoding_name> FROM <func_name>
 *
 *****************************************************************************/

CreateConversionStmt:
			CREATE opt_default CONVERSION_P any_name FOR Sconst
			TO Sconst FROM any_name
			{

// C: 				CreateConversionStmt *n = makeNode(CreateConversionStmt);

// C: 				n->conversion_name = $4;
// C: 				n->for_encoding_name = $6;
// C: 				n->to_encoding_name = $8;
// C: 				n->func_name = $10;
// C: 				n->def = $2;
// C: 				$$ = (Node *) n;


$$ = crate::dialect::pg::actions::create_conversion(&mut yyframe, 2, 4, 6, 8, 10);
}
		;

/*****************************************************************************
 *
 *		QUERY:
 *				CLUSTER [VERBOSE] <qualified_name> [ USING <index_name> ]
 *				CLUSTER [ (options) ] <qualified_name> [ USING <index_name> ]
 *				CLUSTER [VERBOSE]
 *				CLUSTER [VERBOSE] <index_name> ON <qualified_name> (for pre-8.3)
 *
 *****************************************************************************/

ClusterStmt:
			CLUSTER opt_verbose qualified_name cluster_index_specification
				{

// C: 					ClusterStmt *n = makeNode(ClusterStmt);

// C: 					n->relation = $3;
// C: 					n->indexname = $4;
// C: 					n->params = NIL;
// C: 					if ($2)
// C: 						n->params = lappend(n->params, makeDefElem("verbose", NULL, @2));
// C: 					$$ = (Node *) n;

let params = crate::dialect::pg::actions::cluster_verbose_params(&yyframe, 2, yyflocs[(2) - 1].first as i32);
$$ = crate::dialect::pg::actions::cluster(&mut yyframe, params, Some(3), Some(4));
}

			| CLUSTER '(' utility_option_list ')' qualified_name cluster_index_specification
				{

// C: 					ClusterStmt *n = makeNode(ClusterStmt);

// C: 					n->relation = $5;
// C: 					n->indexname = $6;
// C: 					n->params = $3;
// C: 					$$ = (Node *) n;

let params = crate::dialect::pg::actions::take_list(&mut yyframe, 3);
$$ = crate::dialect::pg::actions::cluster(&mut yyframe, params, Some(5), Some(6));
}
			| CLUSTER opt_verbose
				{

// C: 					ClusterStmt *n = makeNode(ClusterStmt);

// C: 					n->relation = NULL;
// C: 					n->indexname = NULL;
// C: 					n->params = NIL;
// C: 					if ($2)
// C: 						n->params = lappend(n->params, makeDefElem("verbose", NULL, @2));
// C: 					$$ = (Node *) n;

let params = crate::dialect::pg::actions::cluster_verbose_params(&yyframe, 2, yyflocs[(2) - 1].first as i32);
$$ = crate::dialect::pg::actions::cluster(&mut yyframe, params, None, None);
}
			/* kept for pre-8.3 compatibility */
			| CLUSTER opt_verbose name ON qualified_name
				{

// C: 					ClusterStmt *n = makeNode(ClusterStmt);

// C: 					n->relation = $5;
// C: 					n->indexname = $3;
// C: 					n->params = NIL;
// C: 					if ($2)
// C: 						n->params = lappend(n->params, makeDefElem("verbose", NULL, @2));
// C: 					$$ = (Node *) n;

let params = crate::dialect::pg::actions::cluster_verbose_params(&yyframe, 2, yyflocs[(2) - 1].first as i32);
$$ = crate::dialect::pg::actions::cluster(&mut yyframe, params, Some(5), Some(3));
}
		;

cluster_index_specification:
			USING name				{
// C:  $$ = $2;
$$ = $2;
}
			| /*EMPTY*/				{
// C:  $$ = NULL;
/* 上游 NULL 用空串占位（name 为 ColId 不可能空串）；ClusterStmt 还原 None。 */
$$ = String::new();
}
		;


/*****************************************************************************
 *
 *		QUERY:
 *				VACUUM
 *				ANALYZE
 *
 *****************************************************************************/

VacuumStmt: VACUUM opt_full opt_freeze opt_verbose opt_analyze opt_vacuum_relation_list
				{

// C: 					VacuumStmt *n = makeNode(VacuumStmt);

// C: 					n->options = NIL;
// C: 					if ($2)
// C: 						n->options = lappend(n->options,
// C: 											 makeDefElem("full", NULL, @2));
// C: 					if ($3)
// C: 						n->options = lappend(n->options,
// C: 											 makeDefElem("freeze", NULL, @3));
// C: 					if ($4)
// C: 						n->options = lappend(n->options,
// C: 											 makeDefElem("verbose", NULL, @4));
// C: 					if ($5)
// C: 						n->options = lappend(n->options,
// C: 											 makeDefElem("analyze", NULL, @5));
// C: 					n->rels = $6;
// C: 					n->is_vacuumcmd = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::vacuum_legacy(&mut yyframe, @2.first as i32, @3.first as i32, @4.first as i32, @5.first as i32, 6);
}
			| VACUUM '(' utility_option_list ')' opt_vacuum_relation_list
				{

// C: 					VacuumStmt *n = makeNode(VacuumStmt);

// C: 					n->options = $3;
// C: 					n->rels = $5;
// C: 					n->is_vacuumcmd = true;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::vacuum_options(&mut yyframe, 3, 5, true);
}
		;

AnalyzeStmt: analyze_keyword opt_verbose opt_vacuum_relation_list
				{

// C: 					VacuumStmt *n = makeNode(VacuumStmt);

// C: 					n->options = NIL;
// C: 					if ($2)
// C: 						n->options = lappend(n->options,
// C: 											 makeDefElem("verbose", NULL, @2));
// C: 					n->rels = $3;
// C: 					n->is_vacuumcmd = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::analyze_legacy(&mut yyframe, @2.first as i32, 3);
}
			| analyze_keyword '(' utility_option_list ')' opt_vacuum_relation_list
				{

// C: 					VacuumStmt *n = makeNode(VacuumStmt);

// C: 					n->options = $3;
// C: 					n->rels = $5;
// C: 					n->is_vacuumcmd = false;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::vacuum_options(&mut yyframe, 3, 5, false);
}
		;

utility_option_list:
			utility_option_elem
				{

// C: 					$$ = list_make1($1);

$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| utility_option_list ',' utility_option_elem
				{

// C: 					$$ = lappend($1, $3);

$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

analyze_keyword:
			ANALYZE
			| ANALYSE /* British */
		;

utility_option_elem:
			utility_option_name utility_option_arg
				{

// C: 					$$ = makeDefElem($1, $2, @1);

$$ = crate::dialect::pg::actions::utility_option_elem(&mut yyframe, 1, 2, @1.first as i32);
}
		;

utility_option_name:
			NonReservedWord							{
// C:  $$ = $1;
$$ = $1;
}
			| analyze_keyword						{
// C:  $$ = "analyze";
$$ = "analyze".to_string();
}
			| FORMAT_LA								{
// C:  $$ = "format";
$$ = "format".to_string();
}
		;

utility_option_arg:
			opt_boolean_or_string					{
// C:  $$ = (Node *) makeString($1);
$$ = crate::dialect::pg::actions::string_node(&mut yyframe, 1);
}
			| NumericOnly							{
// C:  $$ = (Node *) $1;
$$ = $1;
}
			| /* EMPTY */							{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

opt_analyze:
			analyze_keyword							{
// C:  $$ = true;
$$ = true;
}
			| /*EMPTY*/								{
// C:  $$ = false;
$$ = false;
}
		;

opt_verbose:
			VERBOSE									{
// C:  $$ = true;
$$ = true;
}
			| /*EMPTY*/								{
// C:  $$ = false;
$$ = false;
}
		;

opt_full:	FULL									{
// C:  $$ = true;
$$ = true;
}
			| /*EMPTY*/								{
// C:  $$ = false;
$$ = false;
}
		;

opt_freeze: FREEZE									{
// C:  $$ = true;
$$ = true;
}
			| /*EMPTY*/								{
// C:  $$ = false;
$$ = false;
}
		;

opt_name_list:
			'(' name_list ')'						{
// C:  $$ = $2;
$$ = $2;
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

vacuum_relation:
			qualified_name opt_name_list
				{

// C: 					$$ = (Node *) makeVacuumRelation($1, InvalidOid, $2);

$$ = ast::make_vacuum_relation(*$1, $2);
}
		;

vacuum_relation_list:
			vacuum_relation
					{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| vacuum_relation_list ',' vacuum_relation
					{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

opt_vacuum_relation_list:
			vacuum_relation_list					{
// C:  $$ = $1;
$$ = $1;
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;


/*****************************************************************************
 *
 *		QUERY:
 *				EXPLAIN [ANALYZE] [VERBOSE] query
 *				EXPLAIN ( options ) query
 *
 *****************************************************************************/

ExplainStmt:
		EXPLAIN ExplainableStmt
				{

// C: 					ExplainStmt *n = makeNode(ExplainStmt);

// C: 					n->query = $2;
// C: 					n->options = NIL;
// C: 					$$ = (Node *) n;

$$ = match crate::dialect::pg::actions::explain(&mut yyframe, 2) {
    Some(n) => n,
    None => {
        // ExplainableStmt 其余形态（MERGE/物化视图/CTAS 内嵌等）本片未译，
        // 桩返回 Empty：显式拒绝，不静默丢。
        yyerror(&yyflocs[(2) - 1], "EXPLAIN of this statement form is not supported");
        YYERROR();
        ast::Node::Empty
    }
};
}
		| EXPLAIN analyze_keyword opt_verbose ExplainableStmt
				{

// C: 					ExplainStmt *n = makeNode(ExplainStmt);

// C: 					n->query = $4;
// C: 					n->options = list_make1(makeDefElem("analyze", NULL, @2));
// C: 					if ($3)
// C: 						n->options = lappend(n->options,
// C: 											 makeDefElem("verbose", NULL, @3));
// C: 					$$ = (Node *) n;

$$ = match crate::dialect::pg::actions::explain_analyze_verbose(&mut yyframe, @2.first as i32, Some(3), @3.first as i32, 4) {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(4) - 1], "EXPLAIN of this statement form is not supported");
        YYERROR();
        ast::Node::Empty
    }
};
}
		| EXPLAIN VERBOSE ExplainableStmt
				{

// C: 					ExplainStmt *n = makeNode(ExplainStmt);

// C: 					n->query = $3;
// C: 					n->options = list_make1(makeDefElem("verbose", NULL, @2));
// C: 					$$ = (Node *) n;

$$ = match crate::dialect::pg::actions::explain_verbose_only(&mut yyframe, @2.first as i32, 3) {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(3) - 1], "EXPLAIN of this statement form is not supported");
        YYERROR();
        ast::Node::Empty
    }
};
}
		| EXPLAIN '(' utility_option_list ')' ExplainableStmt
				{

// C: 					ExplainStmt *n = makeNode(ExplainStmt);

// C: 					n->query = $5;
// C: 					n->options = $3;
// C: 					$$ = (Node *) n;

$$ = match crate::dialect::pg::actions::explain_options(&mut yyframe, 3, 5) {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(5) - 1], "EXPLAIN of this statement form is not supported");
        YYERROR();
        ast::Node::Empty
    }
};
}
		;

ExplainableStmt:
			SelectStmt
			| InsertStmt
			| UpdateStmt
			| DeleteStmt
			| MergeStmt
			| DeclareCursorStmt
			| CreateAsStmt
			| CreateMatViewStmt
			| RefreshMatViewStmt
			| ExecuteStmt					/* by default all are $$=$1 */
		;

/*****************************************************************************
 *
 *		QUERY:
 *				PREPARE <plan_name> [(args, ...)] AS <query>
 *
 *****************************************************************************/

PrepareStmt: PREPARE name prep_type_clause AS PreparableStmt
				{

// C: 					PrepareStmt *n = makeNode(PrepareStmt);

// C: 					n->name = $2;
// C: 					n->argtypes = $3;
// C: 					n->query = $5;
// C: 					$$ = (Node *) n;

$$ = match crate::dialect::pg::actions::prepare(&mut yyframe, 2, 3, 5) {
    Some(n) => n,
    None => {
        // PreparableStmt 其余形态（MERGE）本片未译，桩返回 Empty：显式拒绝。
        yyerror(&yyflocs[(5) - 1], "PREPARE of this statement form is not supported");
        YYERROR();
        ast::Node::Empty
    }
};
}
		;

prep_type_clause: '(' type_list ')'			{
// C:  $$ = $2;
$$ = $2;
}
				| /* EMPTY */				{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

PreparableStmt:
			SelectStmt
			| InsertStmt
			| UpdateStmt
			| DeleteStmt
			| MergeStmt						/* by default all are $$=$1 */
		;

/*****************************************************************************
 *
 * EXECUTE <plan_name> [(params, ...)]
 * CREATE TABLE <name> AS EXECUTE <plan_name> [(params, ...)]
 *
 *****************************************************************************/

ExecuteStmt: EXECUTE name execute_param_clause
				{

// C: 					ExecuteStmt *n = makeNode(ExecuteStmt);

// C: 					n->name = $2;
// C: 					n->params = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::execute(&mut yyframe, 2, 3);
}
			| CREATE OptTemp TABLE create_as_target AS
				EXECUTE name execute_param_clause opt_with_data
				{

// C: 					CreateTableAsStmt *ctas = makeNode(CreateTableAsStmt);
// C: 					ExecuteStmt *n = makeNode(ExecuteStmt);

// C: 					n->name = $7;
// C: 					n->params = $8;
// C: 					ctas->query = (Node *) n;
// C: 					ctas->into = $4;
// C: 					ctas->objtype = OBJECT_TABLE;
// C: 					ctas->is_select_into = false;
// C: 					ctas->if_not_exists = false;
// C: 					/* cram additional flags into the IntoClause */
// C: 					$4->rel->relpersistence = $2;
// C: 					$4->skipData = !($9);
// C: 					$$ = (Node *) ctas;

$$ = match crate::dialect::pg::actions::execute_ctas(&mut yyframe, 2, 4, 7, 8, 9, false) {
    Ok(n) => n,
    Err((msg, slot)) => {
        yyerror(&yyflocs[slot - 1], msg);
        YYERROR();
        ast::Node::Empty
    }
};
}
			| CREATE OptTemp TABLE IF_P NOT EXISTS create_as_target AS
				EXECUTE name execute_param_clause opt_with_data
				{

// C: 					CreateTableAsStmt *ctas = makeNode(CreateTableAsStmt);
// C: 					ExecuteStmt *n = makeNode(ExecuteStmt);

// C: 					n->name = $10;
// C: 					n->params = $11;
// C: 					ctas->query = (Node *) n;
// C: 					ctas->into = $7;
// C: 					ctas->objtype = OBJECT_TABLE;
// C: 					ctas->is_select_into = false;
// C: 					ctas->if_not_exists = true;
// C: 					/* cram additional flags into the IntoClause */
// C: 					$7->rel->relpersistence = $2;
// C: 					$7->skipData = !($12);
// C: 					$$ = (Node *) ctas;

$$ = match crate::dialect::pg::actions::execute_ctas(&mut yyframe, 2, 7, 10, 11, 12, true) {
    Ok(n) => n,
    Err((msg, slot)) => {
        yyerror(&yyflocs[slot - 1], msg);
        YYERROR();
        ast::Node::Empty
    }
};
}
		;

execute_param_clause: '(' expr_list ')'				{
// C:  $$ = $2;
$$ = $2;
}
					| /* EMPTY */					{
// C:  $$ = NIL;
$$ = Vec::new();
}
					;

/*****************************************************************************
 *
 *		QUERY:
 *				DEALLOCATE [PREPARE] <plan_name>
 *
 *****************************************************************************/

DeallocateStmt: DEALLOCATE name
					{

// C: 						DeallocateStmt *n = makeNode(DeallocateStmt);

// C: 						n->name = $2;
// C: 						$$ = (Node *) n;

$$ = crate::dialect::pg::actions::deallocate(&mut yyframe, Some(2));
}
				| DEALLOCATE PREPARE name
					{

// C: 						DeallocateStmt *n = makeNode(DeallocateStmt);

// C: 						n->name = $3;
// C: 						$$ = (Node *) n;

$$ = crate::dialect::pg::actions::deallocate(&mut yyframe, Some(3));
}
				| DEALLOCATE ALL
					{

// C: 						DeallocateStmt *n = makeNode(DeallocateStmt);

// C: 						n->name = NULL;
// C: 						$$ = (Node *) n;

$$ = crate::dialect::pg::actions::deallocate(&mut yyframe, None);
}
				| DEALLOCATE PREPARE ALL
					{

// C: 						DeallocateStmt *n = makeNode(DeallocateStmt);

// C: 						n->name = NULL;
// C: 						$$ = (Node *) n;

$$ = crate::dialect::pg::actions::deallocate(&mut yyframe, None);
}
		;

/*****************************************************************************
 *
 *		QUERY:
 *				INSERT STATEMENTS
 *
 *****************************************************************************/

InsertStmt:
			opt_with_clause INSERT INTO insert_target insert_rest
			opt_on_conflict returning_clause
				{

// C: 					$5->relation = $4;
// C: 					$5->onConflictClause = $6;
// C: 					$5->returningList = $7;
// C: 					$5->withClause = $1;
// C: 					$$ = (Node *) $5;
let with_clause: Option<Box<ast::Node>> = $1;
let relation: ast::RangeVar = *$4;
let rest: Box<ast::Node> = $5;
let on_conflict: Option<Box<ast::Node>> = $6;
let returning_list: Vec<ast::Node> = $7;
// WITH 自第九片起直译；ON CONFLICT 自本片起直译为 Node::OnConflictClause。
let mut n = match *rest {
    ast::Node::InsertStmt(ins) => *ins,
    _ => {
        yyerror(&yyflocs[(1) - 1], "insert_rest is not an INSERT");
        YYERROR();
        ast::InsertStmt::default()
    }
};
n.relation = relation;
n.on_conflict_clause = on_conflict.unwrap_or_else(|| Box::new(ast::Node::Empty));
n.returning_list = returning_list;
n.with_clause = with_clause.unwrap_or_else(|| Box::new(ast::Node::Empty));
$$ = ast::Node::InsertStmt(Box::new(n));
}
		;

/*
 * Can't easily make AS optional here, because VALUES in insert_rest would
 * have a shift/reduce conflict with VALUES as an optional alias.  We could
 * easily allow unreserved_keywords as optional aliases, but that'd be an odd
 * divergence from other places.  So just require AS for now.
 */
insert_target:
			qualified_name
				{

// C: 					$$ = $1;
// 上游 makeRangeVar 置 inh = true；qualified_name 本身不设，这里补齐，
// 使 INSERT 目标与 FROM 的 relation_expr 同形（unparse 不会误加 ONLY）。
let mut rv = $1;
rv.inh = true;
$$ = rv;
}
			| qualified_name AS ColId
				{

// C: 					$1->alias = makeAlias($3, NIL);
// C: 					$$ = $1;
let mut rv = $1;
rv.inh = true;
rv.alias = Some(ast::Alias { aliasname: $3, colnames: Vec::new() });
$$ = rv;
}
		;

insert_rest:
			SelectStmt
				{

// C: 					$$ = makeNode(InsertStmt);
// C: 					$$->cols = NIL;
// C: 					$$->selectStmt = $1;
let mut n = ast::InsertStmt::default();
n.cols = Vec::new();
n.select_stmt = Box::new($1);
$$ = Box::new(ast::Node::InsertStmt(Box::new(n)));
}
			| OVERRIDING override_kind VALUE_P SelectStmt
				{

// C: 					$$ = makeNode(InsertStmt);
// C: 					$$->cols = NIL;
// C: 					$$->override = $2;
// C: 					$$->selectStmt = $4;
let override_code: i64 = $2;
let mut n = ast::InsertStmt::default();
n.cols = Vec::new();
n.override_kind = ast::OverridingKind::from_code(override_code);
n.select_stmt = Box::new($4);
$$ = Box::new(ast::Node::InsertStmt(Box::new(n)));
}
			| '(' insert_column_list ')' SelectStmt
				{

// C: 					$$ = makeNode(InsertStmt);
// C: 					$$->cols = $2;
// C: 					$$->selectStmt = $4;
let mut n = ast::InsertStmt::default();
n.cols = $2;
n.select_stmt = Box::new($4);
$$ = Box::new(ast::Node::InsertStmt(Box::new(n)));
}
			| '(' insert_column_list ')' OVERRIDING override_kind VALUE_P SelectStmt
				{

// C: 					$$ = makeNode(InsertStmt);
// C: 					$$->cols = $2;
// C: 					$$->override = $5;
// C: 					$$->selectStmt = $7;
let override_code: i64 = $5;
let mut n = ast::InsertStmt::default();
n.cols = $2;
n.override_kind = ast::OverridingKind::from_code(override_code);
n.select_stmt = Box::new($7);
$$ = Box::new(ast::Node::InsertStmt(Box::new(n)));
}
			| DEFAULT VALUES
				{

// C: 					$$ = makeNode(InsertStmt);
// C: 					$$->cols = NIL;
// C: 					$$->selectStmt = NULL;
let mut n = ast::InsertStmt::default();
n.cols = Vec::new();
n.select_stmt = Box::new(ast::Node::Empty);
$$ = Box::new(ast::Node::InsertStmt(Box::new(n)));
}
		;

override_kind:
			USER		{
// C:  $$ = OVERRIDING_USER_VALUE;
$$ = 1i64;
}
			| SYSTEM_P	{
// C:  $$ = OVERRIDING_SYSTEM_VALUE;
$$ = 2i64;
}
		;

insert_column_list:
			insert_column_item
					{
// C:  $$ = list_make1($1);
$$ = vec![ast::Node::ResTarget(*$1)];
}
			| insert_column_list ',' insert_column_item
					{
// C:  $$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
list.push(ast::Node::ResTarget(*$3));
$$ = list;
}
		;

insert_column_item:
			ColId opt_indirection
				{

// C: 					$$ = makeNode(ResTarget);
// C: 					$$->name = $1;
// C: 					$$->indirection = check_indirection($2, yyscanner);
// C: 					$$->val = NULL;
// C: 					$$->location = @1;
let name: String = $1;
let indirection: Vec<ast::Node> = $2;
// 下标 / '*' 的 indirection 本片未建模：显式拒绝（上游 check_indirection
// 至少拒绝 A_Star），避免静默丢掉列定位语义。
if !indirection.is_empty() {
    yyerror(&yyflocs[(1) - 1], "column indirection in INSERT is not supported");
    YYERROR();
}
let mut t = Box::<ast::ResTarget>::default();
t.name = Some(name);
t.indirection = Vec::new();
t.val = Box::new(ast::Node::Empty);
t.location = yyflocs[(1) - 1].first as i32;
$$ = t;
}
		;

opt_on_conflict:
			ON CONFLICT opt_conf_expr DO UPDATE SET set_clause_list	where_clause
				{

// C: 					$$ = makeNode(OnConflictClause);
// C: 					$$->action = ONCONFLICT_UPDATE;
// C: 					$$->infer = $3;
// C: 					$$->targetList = $7;
// C: 					$$->whereClause = $8;
// C: 					$$->location = @1;
let infer = $3.map(|b| *b);
let target_list: Vec<ast::Node> = $7;
let where_clause: ast::Node = $8;
let mut n = ast::OnConflictClause::default();
n.action = ast::OnConflictAction::Update;
n.infer = infer;
n.target_list = target_list;
n.where_clause = Box::new(where_clause);
n.location = yyflocs[(1) - 1].first as i32;
$$ = Some(Box::new(ast::Node::OnConflictClause(Box::new(n))));
}
			|
			ON CONFLICT opt_conf_expr DO NOTHING
				{

// C: 					$$ = makeNode(OnConflictClause);
// C: 					$$->action = ONCONFLICT_NOTHING;
// C: 					$$->infer = $3;
// C: 					$$->targetList = NIL;
// C: 					$$->whereClause = NULL;
// C: 					$$->location = @1;
let infer = $3.map(|b| *b);
let mut n = ast::OnConflictClause::default();
n.action = ast::OnConflictAction::Nothing;
n.infer = infer;
n.target_list = Vec::new();
n.where_clause = Box::new(ast::Node::Empty);
n.location = yyflocs[(1) - 1].first as i32;
$$ = Some(Box::new(ast::Node::OnConflictClause(Box::new(n))));
}
			| /*EMPTY*/
				{

// C: 					$$ = NULL;

$$ = None;
}
		;

opt_conf_expr:
			'(' index_params ')' where_clause
				{

// C: 					$$ = makeNode(InferClause);
// C: 					$$->indexElems = $2;
// C: 					$$->whereClause = $4;
// C: 					$$->conname = NULL;
// C: 					$$->location = @1;

let mut n = Box::<ast::InferClause>::default();
n.index_elems = $2;
n.where_clause = Box::new($4);
n.conname = None;
n.location = yyflocs[(1) - 1].first as i32;
$$ = Some(n);
}
			|
			ON CONSTRAINT name
				{

// C: 					$$ = makeNode(InferClause);
// C: 					$$->indexElems = NIL;
// C: 					$$->whereClause = NULL;
// C: 					$$->conname = $3;
// C: 					$$->location = @1;

let mut n = Box::<ast::InferClause>::default();
n.index_elems = Vec::new();
n.where_clause = Box::new(ast::Node::Empty);
n.conname = Some($3);
n.location = yyflocs[(1) - 1].first as i32;
$$ = Some(n);
}
			| /*EMPTY*/
				{

// C: 					$$ = NULL;

$$ = None;
}
		;

returning_clause:
			RETURNING target_list		{
// C:  $$ = $2;
$$ = $2;
}
			| /* EMPTY */				{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;


/*****************************************************************************
 *
 *		QUERY:
 *				DELETE STATEMENTS
 *
 *****************************************************************************/

DeleteStmt: opt_with_clause DELETE_P FROM relation_expr_opt_alias
			using_clause where_or_current_clause returning_clause
				{

// C: 					DeleteStmt *n = makeNode(DeleteStmt);

// C: 					n->relation = $4;
// C: 					n->usingClause = $5;
// C: 					n->whereClause = $6;
// C: 					n->returningList = $7;
// C: 					n->withClause = $1;
// C: 					$$ = (Node *) n;
let with_clause: Option<Box<ast::Node>> = $1;
let relation: ast::RangeVar = *$4;
let using_clause: Vec<ast::Node> = $5;
let where_clause: ast::Node = $6;
let returning_list: Vec<ast::Node> = $7;
// WITH 自第九片起直译；DELETE ... USING 自本片起直译。
let mut n = ast::DeleteStmt::default();
n.relation = relation;
n.using_clause = using_clause;
n.where_clause = Box::new(where_clause);
n.returning_list = returning_list;
n.with_clause = with_clause.unwrap_or_else(|| Box::new(ast::Node::Empty));
$$ = ast::Node::DeleteStmt(Box::new(n));
}
		;

using_clause:
				USING from_list						{
// C:  $$ = $2;
$$ = $2;
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;


/*****************************************************************************
 *
 *		QUERY:
 *				LOCK TABLE
 *
 *****************************************************************************/

LockStmt:	LOCK_P opt_table relation_expr_list opt_lock opt_nowait
				{

// C: 					LockStmt   *n = makeNode(LockStmt);

// C: 					n->relations = $3;
// C: 					n->mode = $4;
// C: 					n->nowait = $5;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::lock(&mut yyframe, 3, 4, 5);
}
		;

opt_lock:	IN_P lock_type MODE				{
// C:  $$ = $2;
$$ = $2;
}
			| /*EMPTY*/						{
// C:  $$ = AccessExclusiveLock;
$$ = ast::ACCESS_EXCLUSIVE_LOCK as i64;
}
		;

lock_type:	ACCESS SHARE					{
// C:  $$ = AccessShareLock;
$$ = ast::ACCESS_SHARE_LOCK as i64;
}
			| ROW SHARE						{
// C:  $$ = RowShareLock;
$$ = ast::ROW_SHARE_LOCK as i64;
}
			| ROW EXCLUSIVE					{
// C:  $$ = RowExclusiveLock;
$$ = ast::ROW_EXCLUSIVE_LOCK as i64;
}
			| SHARE UPDATE EXCLUSIVE		{
// C:  $$ = ShareUpdateExclusiveLock;
$$ = ast::SHARE_UPDATE_EXCLUSIVE_LOCK as i64;
}
			| SHARE							{
// C:  $$ = ShareLock;
$$ = ast::SHARE_LOCK as i64;
}
			| SHARE ROW EXCLUSIVE			{
// C:  $$ = ShareRowExclusiveLock;
$$ = ast::SHARE_ROW_EXCLUSIVE_LOCK as i64;
}
			| EXCLUSIVE						{
// C:  $$ = ExclusiveLock;
$$ = ast::EXCLUSIVE_LOCK as i64;
}
			| ACCESS EXCLUSIVE				{
// C:  $$ = AccessExclusiveLock;
$$ = ast::ACCESS_EXCLUSIVE_LOCK as i64;
}
		;

opt_nowait:	NOWAIT							{
// C:  $$ = true;
$$ = true;
}
			| /*EMPTY*/						{
// C:  $$ = false;
$$ = false;
}
		;

opt_nowait_or_skip:
			NOWAIT							{
// C:  $$ = LockWaitError;
$$ = ast::LockWaitPolicy::Error.code() as i64;
}
			| SKIP LOCKED					{
// C:  $$ = LockWaitSkip;
$$ = ast::LockWaitPolicy::Skip.code() as i64;
}
			| /*EMPTY*/						{
// C:  $$ = LockWaitBlock;
$$ = ast::LockWaitPolicy::Block.code() as i64;
}
		;


/*****************************************************************************
 *
 *		QUERY:
 *				UpdateStmt (UPDATE)
 *
 *****************************************************************************/

UpdateStmt: opt_with_clause UPDATE relation_expr_opt_alias
			SET set_clause_list
			from_clause
			where_or_current_clause
			returning_clause
				{

// C: 					UpdateStmt *n = makeNode(UpdateStmt);

// C: 					n->relation = $3;
// C: 					n->targetList = $5;
// C: 					n->fromClause = $6;
// C: 					n->whereClause = $7;
// C: 					n->returningList = $8;
// C: 					n->withClause = $1;
// C: 					$$ = (Node *) n;
let with_clause: Option<Box<ast::Node>> = $1;
let relation: ast::RangeVar = *$3;
let target_list: Vec<ast::Node> = $5;
let from_clause: Vec<ast::Node> = $6;
let where_clause: ast::Node = $7;
let returning_list: Vec<ast::Node> = $8;
// WITH 自第九片起直译；UPDATE ... FROM 自本片起直译。
let mut n = ast::UpdateStmt::default();
n.relation = relation;
n.target_list = target_list;
n.from_clause = from_clause;
n.where_clause = Box::new(where_clause);
n.returning_list = returning_list;
n.with_clause = with_clause.unwrap_or_else(|| Box::new(ast::Node::Empty));
$$ = ast::Node::UpdateStmt(Box::new(n));
}
		;

set_clause_list:
			set_clause							{
// C:  $$ = $1;
$$ = $1;
}
			| set_clause_list ',' set_clause	{
// C:  $$ = list_concat($1,$3);
let mut list: Vec<ast::Node> = $1;
let mut rhs: Vec<ast::Node> = $3;
list.append(&mut rhs);
$$ = list;
}
		;

set_clause:
			set_target '=' a_expr
				{

// C: 					$1->val = (Node *) $3;
// C: 					$$ = list_make1($1);
let mut target: ast::ResTarget = *$1;
target.val = Box::new($3);
$$ = vec![ast::Node::ResTarget(target)];
}
			| '(' set_target_list ')' '=' a_expr
				{

// C: 					int			ncolumns = list_length($2);
// C: 					int			i = 1;
// C: 					ListCell   *col_cell;

// C: 					/* Create a MultiAssignRef source for each target */
// C: 					foreach(col_cell, $2)
// C: 					{
// C: 						ResTarget  *res_col = (ResTarget *) lfirst(col_cell);
// C: 						MultiAssignRef *r = makeNode(MultiAssignRef);

// C: 						r->source = (Node *) $5;
// C: 						r->colno = i;
// C: 						r->ncolumns = ncolumns;
// C: 						res_col->val = (Node *) r;
// C: 						i++;
// C: 					}

// C: 					$$ = $2;
let targets: Vec<ast::Node> = $2;
let source: ast::Node = $5;
let ncolumns = targets.len() as i32;
let mut out: Vec<ast::Node> = Vec::with_capacity(targets.len());
let mut colno = 1i32;
for target in targets {
    let ast::Node::ResTarget(mut rt) = target else {
        yyerror(&yyflocs[(2) - 1], "multi-column UPDATE SET is not supported");
        YYERROR();
        break;
    };
    let mut r = ast::MultiAssignRef::default();
    r.source = Box::new(source.clone());
    r.colno = colno;
    r.ncolumns = ncolumns;
    rt.val = Box::new(ast::Node::MultiAssignRef(Box::new(r)));
    out.push(ast::Node::ResTarget(rt));
    colno += 1;
}
$$ = out;
}
		;

set_target:
			ColId opt_indirection
				{

// C: 					$$ = makeNode(ResTarget);
// C: 					$$->name = $1;
// C: 					$$->indirection = check_indirection($2, yyscanner);
// C: 					$$->val = NULL;	/* upper production sets this */
// C: 					$$->location = @1;
let name: String = $1;
let indirection: Vec<ast::Node> = $2;
if !indirection.is_empty() {
    yyerror(&yyflocs[(1) - 1], "column indirection in UPDATE SET is not supported");
    YYERROR();
}
let mut t = Box::<ast::ResTarget>::default();
t.name = Some(name);
t.indirection = Vec::new();
t.val = Box::new(ast::Node::Empty);
t.location = yyflocs[(1) - 1].first as i32;
$$ = t;
}
		;

set_target_list:
			set_target								{
// C:  $$ = list_make1($1);
$$ = vec![ast::Node::ResTarget(*$1)];
}
			| set_target_list ',' set_target		{
// C:  $$ = lappend($1,$3);
let mut list: Vec<ast::Node> = $1;
list.push(ast::Node::ResTarget(*$3));
$$ = list;
}
		;


/*****************************************************************************
 *
 *		QUERY:
 *				MERGE
 *
 *****************************************************************************/

MergeStmt:
			opt_with_clause MERGE INTO relation_expr_opt_alias
			USING table_ref
			ON a_expr
			merge_when_list
				{

// C: 					MergeStmt  *m = makeNode(MergeStmt);

// C: 					m->withClause = $1;
// C: 					m->relation = $4;
// C: 					m->sourceRelation = $6;
// C: 					m->joinCondition = $8;
// C: 					m->mergeWhenClauses = $9;

$$ = crate::dialect::pg::actions::merge_stmt(&mut yyframe, 1, 4, 6, 8, 9);
}
		;

merge_when_list:
			merge_when_clause						{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| merge_when_list merge_when_clause		{
// C:  $$ = lappend($1,$2);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
		;

merge_when_clause:
			WHEN MATCHED opt_merge_when_condition THEN merge_update
				{

// C: 					$5->matched = true;
// C: 					$5->condition = $3;

// C: 					$$ = (Node *) $5;

// merge_update 恒产出 MergeWhenClause；防御分支不可达，保持 Option 口径。
match crate::dialect::pg::actions::merge_when_matched(&mut yyframe, true, 5, 3) {
    Some(node) => $$ = node,
    None => {
        yyerror(&yyflocs[(5) - 1], "MERGE WHEN clause is not supported");
        YYERROR();
        $$ = ast::Node::Empty;
    }
}
}
			| WHEN MATCHED opt_merge_when_condition THEN merge_delete
				{

// C: 					$5->matched = true;
// C: 					$5->condition = $3;

// C: 					$$ = (Node *) $5;

match crate::dialect::pg::actions::merge_when_matched(&mut yyframe, true, 5, 3) {
    Some(node) => $$ = node,
    None => {
        yyerror(&yyflocs[(5) - 1], "MERGE WHEN clause is not supported");
        YYERROR();
        $$ = ast::Node::Empty;
    }
}
}
			| WHEN NOT MATCHED opt_merge_when_condition THEN merge_insert
				{

// C: 					$6->matched = false;
// C: 					$6->condition = $4;

// C: 					$$ = (Node *) $6;

match crate::dialect::pg::actions::merge_when_matched(&mut yyframe, false, 6, 4) {
    Some(node) => $$ = node,
    None => {
        yyerror(&yyflocs[(6) - 1], "MERGE WHEN clause is not supported");
        YYERROR();
        $$ = ast::Node::Empty;
    }
}
}
			| WHEN MATCHED opt_merge_when_condition THEN DO NOTHING
				{

// C: 					MergeWhenClause *m = makeNode(MergeWhenClause);

// C: 					m->matched = true;
// C: 					m->commandType = CMD_NOTHING;
// C: 					m->condition = $3;

// C: 					$$ = (Node *) m;

$$ = crate::dialect::pg::actions::merge_when_nothing(&mut yyframe, true, 3);
}
			| WHEN NOT MATCHED opt_merge_when_condition THEN DO NOTHING
				{

// C: 					MergeWhenClause *m = makeNode(MergeWhenClause);

// C: 					m->matched = false;
// C: 					m->commandType = CMD_NOTHING;
// C: 					m->condition = $4;

// C: 					$$ = (Node *) m;

$$ = crate::dialect::pg::actions::merge_when_nothing(&mut yyframe, false, 4);
}
		;

opt_merge_when_condition:
			AND a_expr				{
// C:  $$ = $2;
$$ = $2;
}
			|							{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

merge_update:
			UPDATE SET set_clause_list
				{

// C: 					MergeWhenClause *n = makeNode(MergeWhenClause);
// C: 					n->commandType = CMD_UPDATE;
// C: 					n->override = OVERRIDING_NOT_SET;
// C: 					n->targetList = $3;
// C: 					n->values = NIL;

// C: 					$$ = n;

$$ = crate::dialect::pg::actions::merge_update(&mut yyframe, 3);
}
		;

merge_delete:
			DELETE_P
				{

// C: 					MergeWhenClause *n = makeNode(MergeWhenClause);
// C: 					n->commandType = CMD_DELETE;
// C: 					n->override = OVERRIDING_NOT_SET;
// C: 					n->targetList = NIL;
// C: 					n->values = NIL;

// C: 					$$ = n;

$$ = crate::dialect::pg::actions::merge_when_command(ast::CmdType::Delete);
}
		;

merge_insert:
			INSERT merge_values_clause
				{

// C: 					MergeWhenClause *n = makeNode(MergeWhenClause);
// C: 					n->commandType = CMD_INSERT;
// C: 					n->override = OVERRIDING_NOT_SET;
// C: 					n->targetList = NIL;
// C: 					n->values = $2;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::merge_insert(&mut yyframe, None, None, Some(2));
}
			| INSERT OVERRIDING override_kind VALUE_P merge_values_clause
				{

// C: 					MergeWhenClause *n = makeNode(MergeWhenClause);
// C: 					n->commandType = CMD_INSERT;
// C: 					n->override = $3;
// C: 					n->targetList = NIL;
// C: 					n->values = $5;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::merge_insert(&mut yyframe, Some(3), None, Some(5));
}
			| INSERT '(' insert_column_list ')' merge_values_clause
				{

// C: 					MergeWhenClause *n = makeNode(MergeWhenClause);
// C: 					n->commandType = CMD_INSERT;
// C: 					n->override = OVERRIDING_NOT_SET;
// C: 					n->targetList = $3;
// C: 					n->values = $5;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::merge_insert(&mut yyframe, None, Some(3), Some(5));
}
			| INSERT '(' insert_column_list ')' OVERRIDING override_kind VALUE_P merge_values_clause
				{

// C: 					MergeWhenClause *n = makeNode(MergeWhenClause);
// C: 					n->commandType = CMD_INSERT;
// C: 					n->override = $6;
// C: 					n->targetList = $3;
// C: 					n->values = $8;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::merge_insert(&mut yyframe, Some(6), Some(3), Some(8));
}
			| INSERT DEFAULT VALUES
				{

// C: 					MergeWhenClause *n = makeNode(MergeWhenClause);
// C: 					n->commandType = CMD_INSERT;
// C: 					n->override = OVERRIDING_NOT_SET;
// C: 					n->targetList = NIL;
// C: 					n->values = NIL;
// C: 					$$ = n;

$$ = crate::dialect::pg::actions::merge_when_command(ast::CmdType::Insert);
}
		;

merge_values_clause:
			VALUES '(' expr_list ')'
				{

// C: 					$$ = $3;

$$ = $3;
}

/*****************************************************************************
 *
 *		QUERY:
 *				CURSOR STATEMENTS
 *
 *****************************************************************************/
DeclareCursorStmt: DECLARE cursor_name cursor_options CURSOR opt_hold FOR SelectStmt
				{

// C: 					DeclareCursorStmt *n = makeNode(DeclareCursorStmt);

// C: 					n->portalname = $2;
// C: 					/* currently we always set FAST_PLAN option */
// C: 					n->options = $3 | $5 | CURSOR_OPT_FAST_PLAN;
// C: 					n->query = $7;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::declare_cursor(&mut yyframe, 2, 3, 5, 7);
}
		;

cursor_name:	name						{
// C:  $$ = $1;
// 第十七片起直译（WHERE CURRENT OF 的游标名，str 载荷）。
$$ = $1;
}
		;

cursor_options: /*EMPTY*/					{
// C:  $$ = 0;
$$ = 0;
}
			| cursor_options NO SCROLL		{
// C:  $$ = $1 | CURSOR_OPT_NO_SCROLL;
$$ = crate::dialect::pg::actions::cursor_opt(&mut yyframe, Some(1), ast::CURSOR_OPT_NO_SCROLL);
}
			| cursor_options SCROLL			{
// C:  $$ = $1 | CURSOR_OPT_SCROLL;
$$ = crate::dialect::pg::actions::cursor_opt(&mut yyframe, Some(1), ast::CURSOR_OPT_SCROLL);
}
			| cursor_options BINARY			{
// C:  $$ = $1 | CURSOR_OPT_BINARY;
$$ = crate::dialect::pg::actions::cursor_opt(&mut yyframe, Some(1), ast::CURSOR_OPT_BINARY);
}
			| cursor_options ASENSITIVE		{
// C:  $$ = $1 | CURSOR_OPT_ASENSITIVE;
$$ = crate::dialect::pg::actions::cursor_opt(&mut yyframe, Some(1), ast::CURSOR_OPT_ASENSITIVE);
}
			| cursor_options INSENSITIVE	{
// C:  $$ = $1 | CURSOR_OPT_INSENSITIVE;
$$ = crate::dialect::pg::actions::cursor_opt(&mut yyframe, Some(1), ast::CURSOR_OPT_INSENSITIVE);
}
		;

opt_hold: /* EMPTY */						{
// C:  $$ = 0;
$$ = 0;
}
			| WITH HOLD						{
// C:  $$ = CURSOR_OPT_HOLD;
$$ = ast::CURSOR_OPT_HOLD;
}
			| WITHOUT HOLD					{
// C:  $$ = 0;
$$ = 0;
}
		;

/*****************************************************************************
 *
 *		QUERY:
 *				SELECT STATEMENTS
 *
 *****************************************************************************/

/* A complete SELECT statement looks like this.
 *
 * The rule returns either a single SelectStmt node or a tree of them,
 * representing a set-operation tree.
 *
 * There is an ambiguity when a sub-SELECT is within an a_expr and there
 * are excess parentheses: do the parentheses belong to the sub-SELECT or
 * to the surrounding a_expr?  We don't really care, but bison wants to know.
 * To resolve the ambiguity, we are careful to define the grammar so that
 * the decision is staved off as long as possible: as long as we can keep
 * absorbing parentheses into the sub-SELECT, we will do so, and only when
 * it's no longer possible to do that will we decide that parens belong to
 * the expression.	For example, in "SELECT (((SELECT 2)) + 3)" the extra
 * parentheses are treated as part of the sub-select.  The necessity of doing
 * it that way is shown by "SELECT (((SELECT 2)) UNION SELECT 2)".	Had we
 * parsed "((SELECT 2))" as an a_expr, it'd be too late to go back to the
 * SELECT viewpoint when we see the UNION.
 *
 * This approach is implemented by defining a nonterminal select_with_parens,
 * which represents a SELECT with at least one outer layer of parentheses,
 * and being careful to use select_with_parens, never '(' SelectStmt ')',
 * in the expression grammar.  We will then have shift-reduce conflicts
 * which we can resolve in favor of always treating '(' <select> ')' as
 * a select_with_parens.  To resolve the conflicts, the productions that
 * conflict with the select_with_parens productions are manually given
 * precedences lower than the precedence of ')', thereby ensuring that we
 * shift ')' (and then reduce to select_with_parens) rather than trying to
 * reduce the inner <select> nonterminal to something else.  We use UMINUS
 * precedence for this, which is a fairly arbitrary choice.
 *
 * To be able to define select_with_parens itself without ambiguity, we need
 * a nonterminal select_no_parens that represents a SELECT structure with no
 * outermost parentheses.  This is a little bit tedious, but it works.
 *
 * In non-expression contexts, we use SelectStmt which can represent a SELECT
 * with or without outer parentheses.
 */

SelectStmt: select_no_parens			%prec UMINUS
			| select_with_parens		%prec UMINUS
		;

select_with_parens:
			'(' select_no_parens ')'				{
// C:  $$ = $2;
// 括号不产生 AST 节点：直接把内层 select_no_parens 上送给调用方
// （select_clause / SelectStmt / set-op 操作数）。
$$ = $2;
}
			| '(' select_with_parens ')'			{
// C:  $$ = $2;
// 多层括号：继续向内剥离，仍不产生 AST 节点。
$$ = $2;
}
		;

/*
 * This rule parses the equivalent of the standard's <query expression>.
 * The duplicative productions are annoying, but hard to get rid of without
 * creating shift/reduce conflicts.
 *
 *	The locking clause (FOR UPDATE etc) may be before or after LIMIT/OFFSET.
 *	In <=7.2.X, LIMIT/OFFSET had to be after FOR UPDATE
 *	We now support both orderings, but prefer LIMIT/OFFSET before the locking
 * clause.
 *	2002-08-28 bjm
 */
select_no_parens:
			simple_select						{
// C:  $$ = $1;
$$ = $1;
}
			| select_clause sort_clause
				{

// C: 					insertSelectOptions((SelectStmt *) $1, $2, NIL,
// C: 										NULL, NULL,
// C: 										yyscanner);
// C: 					$$ = $1;
// ORDER BY 经 insertSelectOptions 插入（含“多 ORDER BY”检查）；
// select_clause 现在恒为 SelectStmt（simple_select 的 VALUES/TABLE 已显式
// 拒绝，select_with_parens 已直译），非 SelectStmt 属内部错误，显式拒绝。
let mut stmt: ast::Node = $1;
let sort_clause: Vec<ast::Node> = $2;
let res = match &mut stmt {
    ast::Node::SelectStmt(sel) =>
        sel.insert_select_options(sort_clause, Vec::new(), None, None),
    _ => Err("select_clause is not a SELECT"),
};
match res {
    Ok(()) => { $$ = stmt; }
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| select_clause opt_sort_clause for_locking_clause opt_select_limit
				{

// C: 					insertSelectOptions((SelectStmt *) $1, $2, $3,
// C: 										$4,
// C: 										NULL,
// C: 										yyscanner);
// C: 					$$ = $1;
// for_locking_clause 的非空规则已显式拒绝；FOR READ ONLY 给 NIL。
// opt_select_limit 为 NULL 时 $4 = None。
let mut stmt: ast::Node = $1;
let sort_clause: Vec<ast::Node> = $2;
let locking_clause: Vec<ast::Node> = $3;
let limit: Option<ast::SelectLimit> = $4;
let res = match &mut stmt {
    ast::Node::SelectStmt(sel) =>
        sel.insert_select_options(sort_clause, locking_clause, limit, None),
    _ => Err("select_clause is not a SELECT"),
};
match res {
    Ok(()) => { $$ = stmt; }
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| select_clause opt_sort_clause select_limit opt_for_locking_clause
				{

// C: 					insertSelectOptions((SelectStmt *) $1, $2, $4,
// C: 										$3,
// C: 										NULL,
// C: 										yyscanner);
// C: 					$$ = $1;
let mut stmt: ast::Node = $1;
let sort_clause: Vec<ast::Node> = $2;
let limit: Option<ast::SelectLimit> = $3;
let locking_clause: Vec<ast::Node> = $4;
let res = match &mut stmt {
    ast::Node::SelectStmt(sel) =>
        sel.insert_select_options(sort_clause, locking_clause, limit, None),
    _ => Err("select_clause is not a SELECT"),
};
match res {
    Ok(()) => { $$ = stmt; }
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| with_clause select_clause
				{

// C: 					insertSelectOptions((SelectStmt *) $2, NULL, NIL,
// C: 										NULL,
// C: 										$1,
// C: 										yyscanner);
// C: 					$$ = $2;
// WITH 经 insertSelectOptions 挂到 $2（含“多 WITH”检查）；$2 必须是
// SelectStmt（select_clause 的 VALUES/TABLE/括号形态都归 SelectStmt）。
let mut stmt: ast::Node = $2;
let with_clause: Option<Box<ast::Node>> = $1;
let res = match &mut stmt {
    ast::Node::SelectStmt(sel) =>
        sel.insert_select_options(Vec::new(), Vec::new(), None, with_clause),
    _ => Err("select_clause is not a SELECT"),
};
match res {
    Ok(()) => { $$ = stmt; }
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| with_clause select_clause sort_clause
				{

// C: 					insertSelectOptions((SelectStmt *) $2, $3, NIL,
// C: 										NULL,
// C: 										$1,
// C: 										yyscanner);
// C: 					$$ = $2;
let mut stmt: ast::Node = $2;
let with_clause: Option<Box<ast::Node>> = $1;
let sort_clause: Vec<ast::Node> = $3;
let res = match &mut stmt {
    ast::Node::SelectStmt(sel) =>
        sel.insert_select_options(sort_clause, Vec::new(), None, with_clause),
    _ => Err("select_clause is not a SELECT"),
};
match res {
    Ok(()) => { $$ = stmt; }
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| with_clause select_clause opt_sort_clause for_locking_clause opt_select_limit
				{

// C: 					insertSelectOptions((SelectStmt *) $2, $3, $4,
// C: 										$5,
// C: 										$1,
// C: 										yyscanner);
// C: 					$$ = $2;
let mut stmt: ast::Node = $2;
let with_clause: Option<Box<ast::Node>> = $1;
let sort_clause: Vec<ast::Node> = $3;
let locking_clause: Vec<ast::Node> = $4;
let limit: Option<ast::SelectLimit> = $5;
let res = match &mut stmt {
    ast::Node::SelectStmt(sel) =>
        sel.insert_select_options(sort_clause, locking_clause, limit, with_clause),
    _ => Err("select_clause is not a SELECT"),
};
match res {
    Ok(()) => { $$ = stmt; }
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
			| with_clause select_clause opt_sort_clause select_limit opt_for_locking_clause
				{

// C: 					insertSelectOptions((SelectStmt *) $2, $3, $5,
// C: 										$4,
// C: 										$1,
// C: 										yyscanner);
// C: 					$$ = $2;
let mut stmt: ast::Node = $2;
let with_clause: Option<Box<ast::Node>> = $1;
let sort_clause: Vec<ast::Node> = $3;
let limit: Option<ast::SelectLimit> = $4;
let locking_clause: Vec<ast::Node> = $5;
let res = match &mut stmt {
    ast::Node::SelectStmt(sel) =>
        sel.insert_select_options(sort_clause, locking_clause, limit, with_clause),
    _ => Err("select_clause is not a SELECT"),
};
match res {
    Ok(()) => { $$ = stmt; }
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
		;

select_clause:
			simple_select							{
// C:  $$ = $1;
$$ = $1;
}
			| select_with_parens					{
// C:  $$ = $1;
// 括号 SELECT 已直译（select_with_parens 返回内层 SelectStmt）。
$$ = $1;
}
		;

/*
 * This rule parses SELECT statements that can appear within set operations,
 * including UNION, INTERSECT and EXCEPT.  '(' and ')' can be used to specify
 * the ordering of the set operations.	Without '(' and ')' we want the
 * operations to be ordered per the precedence specs at the head of this file.
 *
 * As with select_no_parens, simple_select cannot have outer parentheses,
 * but can have parenthesized subclauses.
 *
 * It might appear that we could fold the first two alternatives into one
 * by using opt_distinct_clause.  However, that causes a shift/reduce conflict
 * against INSERT ... SELECT ... ON CONFLICT.  We avoid the ambiguity by
 * requiring SELECT DISTINCT [ON] to be followed by a non-empty target_list.
 *
 * Note that sort clauses cannot be included at this level --- SQL requires
 *		SELECT foo UNION SELECT bar ORDER BY baz
 * to be parsed as
 *		(SELECT foo UNION SELECT bar) ORDER BY baz
 * not
 *		SELECT foo UNION (SELECT bar ORDER BY baz)
 * Likewise for WITH, FOR UPDATE and LIMIT.  Therefore, those clauses are
 * described as part of the select_no_parens production, not simple_select.
 * This does not limit functionality, because you can reintroduce these
 * clauses inside parentheses.
 *
 * NOTE: only the leftmost component SelectStmt should have INTO.
 * However, this is not checked by the grammar; parse analysis must check it.
 */
simple_select:
			SELECT opt_all_clause opt_target_list
			into_clause from_clause where_clause
			group_clause having_clause window_clause
				{

// C: 					SelectStmt *n = makeNode(SelectStmt);

// C: 					n->targetList = $3;
// C: 					n->intoClause = $4;
// C: 					n->fromClause = $5;
// C: 					n->whereClause = $6;
// C: 					n->groupClause = ($7)->list;
// C: 					n->groupDistinct = ($7)->distinct;
// C: 					n->havingClause = $8;
// C: 					n->windowClause = $9;
// C: 					$$ = (Node *) n;
// $4 into_clause / $7 group_clause / $8 having_clause / $9 window_clause 对应的
// 规则均已直译：空形态给 NULL/NIL/空列表；非空形态（INTO/WINDOW）在规则动作里
// 显式拒绝，因此这里读到的都是上游默认值。
let target_list: Vec<ast::Node> = $3;
let into_clause: Option<Box<ast::Node>> = $4;
let from_clause: Vec<ast::Node> = $5;
let where_clause: ast::Node = $6;
let group: ast::GroupClause = *$7;
let having_clause: ast::Node = $8;
let window_clause: Vec<ast::Node> = $9;
let mut n = ast::SelectStmt::default();
n.target_list = target_list;
n.into_clause = into_clause.unwrap_or_else(|| Box::new(ast::Node::Empty));
n.from_clause = from_clause;
n.where_clause = Box::new(where_clause);
n.group_clause = group.list;
n.group_distinct = group.distinct;
n.having_clause = Box::new(having_clause);
n.window_clause = window_clause;
$$ = ast::Node::SelectStmt(Box::new(n));
}
			| SELECT distinct_clause target_list
			into_clause from_clause where_clause
			group_clause having_clause window_clause
				{

// C: 					SelectStmt *n = makeNode(SelectStmt);

// C: 					n->distinctClause = $2;
// C: 					n->targetList = $3;
// C: 					n->intoClause = $4;
// C: 					n->fromClause = $5;
// C: 					n->whereClause = $6;
// C: 					n->groupClause = ($7)->list;
// C: 					n->groupDistinct = ($7)->distinct;
// C: 					n->havingClause = $8;
// C: 					n->windowClause = $9;
// C: 					$$ = (Node *) n;
let distinct_clause: Vec<ast::Node> = $2;
let target_list: Vec<ast::Node> = $3;
let into_clause: Option<Box<ast::Node>> = $4;
let from_clause: Vec<ast::Node> = $5;
let where_clause: ast::Node = $6;
let group: ast::GroupClause = *$7;
let having_clause: ast::Node = $8;
let window_clause: Vec<ast::Node> = $9;
let mut n = ast::SelectStmt::default();
n.distinct_clause = distinct_clause;
n.target_list = target_list;
n.into_clause = into_clause.unwrap_or_else(|| Box::new(ast::Node::Empty));
n.from_clause = from_clause;
n.where_clause = Box::new(where_clause);
n.group_clause = group.list;
n.group_distinct = group.distinct;
n.having_clause = Box::new(having_clause);
n.window_clause = window_clause;
$$ = ast::Node::SelectStmt(Box::new(n));
}
			| values_clause							{
// C:  $$ = $1;
// VALUES (…) 构造 SelectStmt { valuesLists }（INSERT … VALUES 复用同一规则）。
$$ = $1;
}
			| TABLE relation_expr
				{

// C: 					/* same as SELECT * FROM relation_expr */
// C: 					ColumnRef  *cr = makeNode(ColumnRef);
// C: 					ResTarget  *rt = makeNode(ResTarget);
// C: 					SelectStmt *n = makeNode(SelectStmt);

// C: 					cr->fields = list_make1(makeNode(A_Star));
// C: 					cr->location = -1;

// C: 					rt->name = NULL;
// C: 					rt->indirection = NIL;
// C: 					rt->val = (Node *) cr;
// C: 					rt->location = -1;

// C: 					n->targetList = list_make1(rt);
// C: 					n->fromClause = list_make1($2);
// C: 					$$ = (Node *) n;

// TABLE t = SELECT * FROM t：合成目标列的 location 恒为 -1（上游同），
// unparse 依据该哨兵还原 `TABLE` 书写形态。
let mut cr = ast::ColumnRef::default();
cr.fields = vec![ast::Node::AStar];
cr.location = -1;
let mut rt = Box::<ast::ResTarget>::default();
rt.name = None;
rt.val = Box::new(ast::Node::ColumnRef(cr));
rt.location = -1;
let rel: ast::RangeVar = *$2;
let mut n = ast::SelectStmt::default();
n.target_list = vec![ast::Node::ResTarget(*rt)];
n.from_clause = vec![ast::Node::RangeVar(rel)];
$$ = ast::Node::SelectStmt(Box::new(n));
}
			| select_clause UNION set_quantifier select_clause
				{

// C: 					$$ = makeSetOp(SETOP_UNION, $3 == SET_QUANTIFIER_ALL, $1, $4);
// makeSetOp：左右都是 select_clause（SelectStmt）；all = set_quantifier == ALL
// （DISTINCT 与默认都记 false，与上游一致）。非 SelectStmt 操作数显式拒绝。
let larg: ast::Node = $1;
let quant: ast::SetQuantifier = $3;
let rarg: ast::Node = $4;
match ast::make_set_op(ast::SetOperation::Union, quant == ast::SetQuantifier::All, larg, rarg) {
    Ok(n) => { $$ = n; }
    Err(msg) => {
        yyerror(&yyflocs[(2) - 1], msg);
        YYERROR();
    }
}
}
			| select_clause INTERSECT set_quantifier select_clause
				{

// C: 					$$ = makeSetOp(SETOP_INTERSECT, $3 == SET_QUANTIFIER_ALL, $1, $4);
let larg: ast::Node = $1;
let quant: ast::SetQuantifier = $3;
let rarg: ast::Node = $4;
match ast::make_set_op(ast::SetOperation::Intersect, quant == ast::SetQuantifier::All, larg, rarg) {
    Ok(n) => { $$ = n; }
    Err(msg) => {
        yyerror(&yyflocs[(2) - 1], msg);
        YYERROR();
    }
}
}
			| select_clause EXCEPT set_quantifier select_clause
				{

// C: 					$$ = makeSetOp(SETOP_EXCEPT, $3 == SET_QUANTIFIER_ALL, $1, $4);
let larg: ast::Node = $1;
let quant: ast::SetQuantifier = $3;
let rarg: ast::Node = $4;
match ast::make_set_op(ast::SetOperation::Except, quant == ast::SetQuantifier::All, larg, rarg) {
    Ok(n) => { $$ = n; }
    Err(msg) => {
        yyerror(&yyflocs[(2) - 1], msg);
        YYERROR();
    }
}
}
		;

/*
 * SQL standard WITH clause looks like:
 *
 * WITH [ RECURSIVE ] <query name> [ (<column>,...) ]
 *		AS (query) [ SEARCH or CYCLE clause ]
 *
 * Recognizing WITH_LA here allows a CTE to be named TIME or ORDINALITY.
 */
with_clause:
		WITH cte_list
			{

// C: 				$$ = makeNode(WithClause);
// C: 				$$->ctes = $2;
// C: 				$$->recursive = false;
// C: 				$$->location = @1;
// WITH cte_list：recursive = false。
let ctes: Vec<ast::Node> = $2;
let mut n = ast::WithClause::default();
n.ctes = ctes;
n.recursive = false;
n.location = yyflocs[(1) - 1].first as i32;
$$ = Some(Box::new(ast::Node::WithClause(Box::new(n))));
}
		| WITH_LA cte_list
			{

// C: 				$$ = makeNode(WithClause);
// C: 				$$->ctes = $2;
// C: 				$$->recursive = false;
// C: 				$$->location = @1;
// WITH_LA 是词法器为 `WITH TIME` / `WITH ORDINALITY` 合成的 WITH 变体
// （CTE 可命名为 TIME），语义与 WITH 相同。
let ctes: Vec<ast::Node> = $2;
let mut n = ast::WithClause::default();
n.ctes = ctes;
n.recursive = false;
n.location = yyflocs[(1) - 1].first as i32;
$$ = Some(Box::new(ast::Node::WithClause(Box::new(n))));
}
		| WITH RECURSIVE cte_list
			{

// C: 				$$ = makeNode(WithClause);
// C: 				$$->ctes = $3;
// C: 				$$->recursive = true;
// C: 				$$->location = @1;
// 第十七片起递归 CTE 体直译：递归体只是集合运算形态的 SelectStmt
// （initial-SELECT UNION [ALL] recursive-SELECT），AST 与普通 WITH 同构
// （CommonTableExpr.ctequery + WithClause.recursive），无需独立建模；
// 递归语义（迭代/终止检测）由分析阶段完成，解析期不做自引用检查
// （第九片的 query_references_relation 拒绝已移除）。
let ctes: Vec<ast::Node> = $3;
let mut n = ast::WithClause::default();
n.ctes = ctes;
n.recursive = true;
n.location = yyflocs[(1) - 1].first as i32;
$$ = Some(Box::new(ast::Node::WithClause(Box::new(n))));
}
		;

cte_list:
		common_table_expr						{
// C:  $$ = list_make1($1);
let cte: ast::Node = $1;
$$ = vec![cte];
}
		| cte_list ',' common_table_expr		{
// C:  $$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
let cte: ast::Node = $3;
list.push(cte);
$$ = list;
}
		;

common_table_expr:  name opt_name_list AS opt_materialized '(' PreparableStmt ')' opt_search_clause opt_cycle_clause
			{

// C: 				CommonTableExpr *n = makeNode(CommonTableExpr);

// C: 				n->ctename = $1;
// C: 				n->aliascolnames = $2;
// C: 				n->ctematerialized = $4;
// C: 				n->ctequery = $6;
// C: 				n->search_clause = castNode(CTESearchClause, $8);
// C: 				n->cycle_clause = castNode(CTECycleClause, $9);
// C: 				n->location = @1;
// C: 				$$ = (Node *) n;

let ctename: String = $1;
let aliascolnames: Vec<ast::Node> = $2;
let ctematerialized = ast::CTEMaterialize::from_code($4);
let ctequery: ast::Node = $6;
let search_clause: ast::Node = $8;
let cycle_clause: ast::Node = $9;
let mut n = ast::CommonTableExpr::default();
n.ctename = ctename;
n.aliascolnames = aliascolnames;
n.ctematerialized = ctematerialized;
n.ctequery = Box::new(ctequery);
n.search_clause = Box::new(search_clause);
n.cycle_clause = Box::new(cycle_clause);
n.location = yyflocs[(1) - 1].first as i32;
$$ = ast::Node::CommonTableExpr(Box::new(n));
}
		;

opt_materialized:
		MATERIALIZED							{
// C:  $$ = CTEMaterializeAlways;
$$ = ast::CTEMaterialize::Always.code();
}
		| NOT MATERIALIZED						{
// C:  $$ = CTEMaterializeNever;
$$ = ast::CTEMaterialize::Never.code();
}
		| /*EMPTY*/								{
// C:  $$ = CTEMaterializeDefault;
$$ = ast::CTEMaterialize::Default.code();
}
		;

opt_search_clause:
		SEARCH DEPTH FIRST_P BY columnList SET ColId
			{

// C: 				CTESearchClause *n = makeNode(CTESearchClause);

// C: 				n->search_col_list = $5;
// C: 				n->search_breadth_first = false;
// C: 				n->search_seq_column = $7;
// C: 				n->location = @1;
// C: 				$$ = (Node *) n;

// 第十七片起直译（CTESearchClause 建模；遍历顺序语义由分析阶段完成）。
let search_col_list: Vec<ast::Node> = $5;
let search_seq_column: String = $7;
let mut n = ast::CTESearchClause::default();
n.search_col_list = search_col_list;
n.search_breadth_first = false;
n.search_seq_column = search_seq_column;
n.location = yyflocs[(1) - 1].first as i32;
$$ = ast::Node::CTESearchClause(Box::new(n));
}
		| SEARCH BREADTH FIRST_P BY columnList SET ColId
			{

// C: 				CTESearchClause *n = makeNode(CTESearchClause);

// C: 				n->search_col_list = $5;
// C: 				n->search_breadth_first = true;
// C: 				n->search_seq_column = $7;
// C: 				n->location = @1;
// C: 				$$ = (Node *) n;

// 第十七片起直译（BREADTH 形态）。
let search_col_list: Vec<ast::Node> = $5;
let search_seq_column: String = $7;
let mut n = ast::CTESearchClause::default();
n.search_col_list = search_col_list;
n.search_breadth_first = true;
n.search_seq_column = search_seq_column;
n.location = yyflocs[(1) - 1].first as i32;
$$ = ast::Node::CTESearchClause(Box::new(n));
}
		| /*EMPTY*/
			{

// C: 				$$ = NULL;

$$ = ast::Node::Empty;
}
		;

opt_cycle_clause:
		CYCLE columnList SET ColId TO AexprConst DEFAULT AexprConst USING ColId
			{

// C: 				CTECycleClause *n = makeNode(CTECycleClause);

// C: 				n->cycle_col_list = $2;
// C: 				n->cycle_mark_column = $4;
// C: 				n->cycle_mark_value = $6;
// C: 				n->cycle_mark_default = $8;
// C: 				n->cycle_path_column = $10;
// C: 				n->location = @1;
// C: 				$$ = (Node *) n;

// 第十七片起直译（CTECycleClause 建模；长形态 TO … DEFAULT …）。
let cycle_col_list: Vec<ast::Node> = $2;
let cycle_mark_column: String = $4;
let cycle_mark_value: ast::Node = $6;
let cycle_mark_default: ast::Node = $8;
let cycle_path_column: String = $10;
let mut n = ast::CTECycleClause::default();
n.cycle_col_list = cycle_col_list;
n.cycle_mark_column = cycle_mark_column;
n.cycle_mark_value = Box::new(cycle_mark_value);
n.cycle_mark_default = Box::new(cycle_mark_default);
n.cycle_path_column = cycle_path_column;
n.location = yyflocs[(1) - 1].first as i32;
$$ = ast::Node::CTECycleClause(Box::new(n));
}
		| CYCLE columnList SET ColId USING ColId
			{

// C: 				CTECycleClause *n = makeNode(CTECycleClause);

// C: 				n->cycle_col_list = $2;
// C: 				n->cycle_mark_column = $4;
// C: 				n->cycle_mark_value = makeBoolAConst(true, -1);
// C: 				n->cycle_mark_default = makeBoolAConst(false, -1);
// C: 				n->cycle_path_column = $6;
// C: 				n->location = @1;
// C: 				$$ = (Node *) n;

// 第十七片起直译；短形态的 TRUE/FALSE 哨兵（location = -1）由 unparse
// 还原为 `CYCLE … SET mark USING path`（长形态会改变字节位置）。
let cycle_col_list: Vec<ast::Node> = $2;
let cycle_mark_column: String = $4;
let cycle_path_column: String = $6;
let mut vc = ast::AConst::default();
vc.bool = Some(true);
vc.location = -1;
let mut dc = ast::AConst::default();
dc.bool = Some(false);
dc.location = -1;
let mut n = ast::CTECycleClause::default();
n.cycle_col_list = cycle_col_list;
n.cycle_mark_column = cycle_mark_column;
n.cycle_mark_value = Box::new(ast::Node::AConst(vc));
n.cycle_mark_default = Box::new(ast::Node::AConst(dc));
n.cycle_path_column = cycle_path_column;
n.location = yyflocs[(1) - 1].first as i32;
$$ = ast::Node::CTECycleClause(Box::new(n));
}
		| /*EMPTY*/
			{

// C: 				$$ = NULL;

$$ = ast::Node::Empty;
}
		;

opt_with_clause:
		with_clause								{
// C:  $$ = $1;
// WITH 子句自第九片起直译（SelectStmt / DML 均可用）。
$$ = $1;
}
		| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = None;
}
		;

into_clause:
			INTO OptTempTableName
				{

// C: 					$$ = makeNode(IntoClause);
// C: 					$$->rel = $2;
// C: 					$$->colNames = NIL;
// C: 					$$->options = NIL;
// C: 					$$->onCommit = ONCOMMIT_NOOP;
// C: 					$$->tableSpaceName = NULL;
// C: 					$$->viewQuery = NULL;
// C: 					$$->skipData = false;

// SELECT INTO（IntoClause）：rel 来自 OptTempTableName（含
// relpersistence）；其余字段为上游缺省值（colNames/options NIL、
// ONCOMMIT_NOOP、tableSpaceName NULL、viewQuery NULL、skipData false）。
let rel: ast::RangeVar = *$2;
let mut ic = ast::IntoClause::default();
ic.rel = rel;
ic.col_names = Vec::new();
ic.options = Vec::new();
ic.on_commit = ast::OnCommitAction::Noop;
ic.table_space_name = None;
ic.view_query = Box::new(ast::Node::Empty);
ic.skip_data = false;
$$ = Some(Box::new(ast::Node::IntoClause(Box::new(ic))));
}
			| /*EMPTY*/
				{
// C:  $$ = NULL;
$$ = None;
}
		;

/*
 * Redundancy here is needed to avoid shift/reduce conflicts,
 * since TEMP is not a reserved word.  See also OptTemp.
 */
OptTempTableName:
			TEMPORARY opt_table qualified_name
				{

// C: 					$$ = $3;
// C: 					$$->relpersistence = RELPERSISTENCE_TEMP;

let mut rv = $3;
rv.inh = true;
rv.relpersistence = 't';
$$ = rv;
}
			| TEMP opt_table qualified_name
				{

// C: 					$$ = $3;
// C: 					$$->relpersistence = RELPERSISTENCE_TEMP;

let mut rv = $3;
rv.inh = true;
rv.relpersistence = 't';
$$ = rv;
}
			| LOCAL TEMPORARY opt_table qualified_name
				{

// C: 					$$ = $4;
// C: 					$$->relpersistence = RELPERSISTENCE_TEMP;

let mut rv = $4;
rv.inh = true;
rv.relpersistence = 't';
$$ = rv;
}
			| LOCAL TEMP opt_table qualified_name
				{

// C: 					$$ = $4;
// C: 					$$->relpersistence = RELPERSISTENCE_TEMP;

let mut rv = $4;
rv.inh = true;
rv.relpersistence = 't';
$$ = rv;
}
			| GLOBAL TEMPORARY opt_table qualified_name
				{

// C: 					ereport(WARNING,
// C: 							(errmsg("GLOBAL is deprecated in temporary table creation"),
// C: 							 parser_errposition(@1)));
// C: 					$$ = $4;
// C: 					$$->relpersistence = RELPERSISTENCE_TEMP;

// 上游 ereport(WARNING)（GLOBAL 弃用）不进 AST；本镜像无 warning 通道，
// 接受该形态并保留相同 AST（受控偏差，见账本 §4.18）。
let mut rv = $4;
rv.inh = true;
rv.relpersistence = 't';
$$ = rv;
}
			| GLOBAL TEMP opt_table qualified_name
				{

// C: 					ereport(WARNING,
// C: 							(errmsg("GLOBAL is deprecated in temporary table creation"),
// C: 							 parser_errposition(@1)));
// C: 					$$ = $4;
// C: 					$$->relpersistence = RELPERSISTENCE_TEMP;

// 同上：GLOBAL 弃用告警不进 AST（受控偏差）。
let mut rv = $4;
rv.inh = true;
rv.relpersistence = 't';
$$ = rv;
}
			| UNLOGGED opt_table qualified_name
				{

// C: 					$$ = $3;
// C: 					$$->relpersistence = RELPERSISTENCE_UNLOGGED;

let mut rv = $3;
rv.inh = true;
rv.relpersistence = 'u';
$$ = rv;
}
			| TABLE qualified_name
				{

// C: 					$$ = $2;
// C: 					$$->relpersistence = RELPERSISTENCE_PERMANENT;

let mut rv = $2;
rv.inh = true;
rv.relpersistence = 'p';
$$ = rv;
}
			| qualified_name
				{

// C: 					$$ = $1;
// C: 					$$->relpersistence = RELPERSISTENCE_PERMANENT;

let mut rv = $1;
rv.inh = true;
rv.relpersistence = 'p';
$$ = rv;
}
		;

opt_table:	TABLE
			| /*EMPTY*/
		;

set_quantifier:
			ALL										{
// C:  $$ = SET_QUANTIFIER_ALL;
$$ = ast::SetQuantifier::All;
}
			| DISTINCT								{
// C:  $$ = SET_QUANTIFIER_DISTINCT;
$$ = ast::SetQuantifier::Distinct;
}
			| /*EMPTY*/								{
// C:  $$ = SET_QUANTIFIER_DEFAULT;
$$ = ast::SetQuantifier::Default;
}
		;

/* We use (NIL) as a placeholder to indicate that all target expressions
 * should be placed in the DISTINCT list during parsetree analysis.
 */
distinct_clause:
			DISTINCT								{
// C:  $$ = list_make1(NIL);
// list_make1(NIL) 在 Rust 里 = 只含一个 Node::Empty 的列表。
$$ = vec![ast::Node::Empty];
}
			| DISTINCT ON '(' expr_list ')'			{
// C:  $$ = $4;
$$ = $4;
}
		;

opt_all_clause:
			ALL
			| /*EMPTY*/
		;

opt_distinct_clause:
			distinct_clause							{
// C:  $$ = $1;
$$ = $1;
}
			| opt_all_clause						{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

opt_sort_clause:
			sort_clause								{
// C:  $$ = $1;
$$ = $1;
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

sort_clause:
			ORDER BY sortby_list					{
// C:  $$ = $3;
$$ = $3;
}
		;

sortby_list:
			sortby									{
// C:  $$ = list_make1($1);
let sb: ast::SortBy = *$1;
$$ = vec![ast::Node::SortBy(sb)];
}
			| sortby_list ',' sortby				{
// C:  $$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
let sb: ast::SortBy = *$3;
list.push(ast::Node::SortBy(sb));
$$ = list;
}
		;

sortby:		a_expr USING qual_all_Op opt_nulls_order
				{

// C: 					$$ = makeNode(SortBy);
// C: 					$$->node = $1;
// C: 					$$->sortby_dir = SORTBY_USING;
// C: 					$$->sortby_nulls = $4;
// C: 					$$->useOp = $3;
// C: 					$$->location = @3;

// ORDER BY … USING <op>：useOp 为 qual_all_Op 的运算符名列表
// （单段 = [String(op)]，OPERATOR (schema.op) = 限定名列表），
// location = 运算符起点（@3）。
let expr: ast::Node = $1;
let use_op: Vec<ast::Node> = $3;
let nulls = ast::SortByNulls::from_code($4);
let mut sb = Box::<ast::SortBy>::default();
sb.node = Box::new(expr);
sb.sortby_dir = ast::SortByDir::Using;
sb.sortby_nulls = nulls;
sb.use_op = use_op;
sb.location = @3.first as i32;
$$ = sb;
}
			| a_expr opt_asc_desc opt_nulls_order
				{

// C: 					$$ = makeNode(SortBy);
// C: 					$$->node = $1;
// C: 					$$->sortby_dir = $2;
// C: 					$$->sortby_nulls = $3;
// C: 					$$->useOp = NIL;
// C: 					$$->location = -1;		/* no operator */
let expr: ast::Node = $1;
let dir: ast::SortByDir = ast::SortByDir::from_code($2);
let nulls: ast::SortByNulls = ast::SortByNulls::from_code($3);
let mut sb = Box::<ast::SortBy>::default();
sb.node = Box::new(expr);
sb.sortby_dir = dir;
sb.sortby_nulls = nulls;
sb.use_op = Vec::new();
sb.location = -1;
$$ = sb;
}
		;


select_limit:
			limit_clause offset_clause
				{

// C: 					$$ = $1;
// C: 					($$)->limitOffset = $2;
// <selectlimit> 的 union 载荷是 Option（opt_select_limit 的空形态为 NULL）；
// limit_clause 一定产 Some，None 说明是未译路径，显式报错而非静默。
let n0: Option<ast::SelectLimit> = $1;
let offset: ast::Node = $2;
let mut n = match n0 {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(1) - 1], "internal: limit_clause produced no SelectLimit");
        YYERROR();
        ast::SelectLimit::default()
    }
};
n.limit_offset = Box::new(offset);
$$ = Some(n);
}
			| offset_clause limit_clause
				{

// C: 					$$ = $2;
// C: 					($$)->limitOffset = $1;
let offset: ast::Node = $1;
let n0: Option<ast::SelectLimit> = $2;
let mut n = match n0 {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(2) - 1], "internal: limit_clause produced no SelectLimit");
        YYERROR();
        ast::SelectLimit::default()
    }
};
n.limit_offset = Box::new(offset);
$$ = Some(n);
}
			| limit_clause
				{

// C: 					$$ = $1;
$$ = $1;
}
			| offset_clause
				{

// C: 					SelectLimit *n = (SelectLimit *) palloc(sizeof(SelectLimit));

// C: 					n->limitOffset = $1;
// C: 					n->limitCount = NULL;
// C: 					n->limitOption = LIMIT_OPTION_COUNT;
// C: 					$$ = n;
let mut n = ast::SelectLimit::default();
n.limit_offset = Box::new($1);
n.limit_count = Box::new(ast::Node::Empty);
n.limit_option = ast::LimitOption::Count;
$$ = Some(n);
}
		;

opt_select_limit:
			select_limit						{
// C:  $$ = $1;
$$ = $1;
}
			| /* EMPTY */						{
// C:  $$ = NULL;
$$ = None;
}
		;

limit_clause:
			LIMIT select_limit_value
				{

// C: 					SelectLimit *n = (SelectLimit *) palloc(sizeof(SelectLimit));

// C: 					n->limitOffset = NULL;
// C: 					n->limitCount = $2;
// C: 					n->limitOption = LIMIT_OPTION_COUNT;
// C: 					$$ = n;
let mut n = ast::SelectLimit::default();
n.limit_offset = Box::new(ast::Node::Empty);
n.limit_count = Box::new($2);
n.limit_option = ast::LimitOption::Count;
$$ = Some(n);
}
			| LIMIT select_limit_value ',' select_offset_value
				{

// C: 					/* Disabled because it was too confusing, bjm 2002-02-18 */
// C: 					ereport(ERROR,
// C: 							(errcode(ERRCODE_SYNTAX_ERROR),
// C: 							 errmsg("LIMIT #,# syntax is not supported"),
// C: 							 errhint("Use separate LIMIT and OFFSET clauses."),
// C: 							 parser_errposition(@1)));
  // 上游同一语义：LIMIT #,# 禁用（文案与上游一致）。
  yyerror(&yyflocs[(1) - 1], "LIMIT #,# syntax is not supported");
  YYERROR();
}
			/* SQL:2008 syntax */
			/* to avoid shift/reduce conflicts, handle the optional value with
			 * a separate production rather than an opt_ expression.  The fact
			 * that ONLY is fully reserved means that this way, we defer any
			 * decision about what rule reduces ROW or ROWS to the point where
			 * we can see the ONLY token in the lookahead slot.
			 */
			| FETCH first_or_next select_fetch_first_value row_or_rows ONLY
				{

// C: 					SelectLimit *n = (SelectLimit *) palloc(sizeof(SelectLimit));

// C: 					n->limitOffset = NULL;
// C: 					n->limitCount = $3;
// C: 					n->limitOption = LIMIT_OPTION_COUNT;
// C: 					$$ = n;
let mut n = ast::SelectLimit::default();
n.limit_offset = Box::new(ast::Node::Empty);
n.limit_count = Box::new($3);
n.limit_option = ast::LimitOption::Count;
$$ = Some(n);
}
			| FETCH first_or_next select_fetch_first_value row_or_rows WITH TIES
				{

// C: 					SelectLimit *n = (SelectLimit *) palloc(sizeof(SelectLimit));

// C: 					n->limitOffset = NULL;
// C: 					n->limitCount = $3;
// C: 					n->limitOption = LIMIT_OPTION_WITH_TIES;
// C: 					$$ = n;
let mut n = ast::SelectLimit::default();
n.limit_offset = Box::new(ast::Node::Empty);
n.limit_count = Box::new($3);
n.limit_option = ast::LimitOption::WithTies;
$$ = Some(n);
}
			| FETCH first_or_next row_or_rows ONLY
				{

// C: 					SelectLimit *n = (SelectLimit *) palloc(sizeof(SelectLimit));

// C: 					n->limitOffset = NULL;
// C: 					n->limitCount = makeIntConst(1, -1);
// C: 					n->limitOption = LIMIT_OPTION_COUNT;
// C: 					$$ = n;
let mut n = ast::SelectLimit::default();
n.limit_offset = Box::new(ast::Node::Empty);
let mut c = ast::AConst::default();
c.ival = 1;
c.location = -1;
n.limit_count = Box::new(ast::Node::AConst(c));
n.limit_option = ast::LimitOption::Count;
$$ = Some(n);
}
			| FETCH first_or_next row_or_rows WITH TIES
				{

// C: 					SelectLimit *n = (SelectLimit *) palloc(sizeof(SelectLimit));

// C: 					n->limitOffset = NULL;
// C: 					n->limitCount = makeIntConst(1, -1);
// C: 					n->limitOption = LIMIT_OPTION_WITH_TIES;
// C: 					$$ = n;
let mut n = ast::SelectLimit::default();
n.limit_offset = Box::new(ast::Node::Empty);
let mut c = ast::AConst::default();
c.ival = 1;
c.location = -1;
n.limit_count = Box::new(ast::Node::AConst(c));
n.limit_option = ast::LimitOption::WithTies;
$$ = Some(n);
}
		;

offset_clause:
			OFFSET select_offset_value
				{
// C:  $$ = $2;
$$ = $2;
}
			/* SQL:2008 syntax */
			| OFFSET select_fetch_first_value row_or_rows
				{
// C:  $$ = $2;
$$ = $2;
}
		;

select_limit_value:
			a_expr									{
// C:  $$ = $1;
$$ = $1;
}
			| ALL
				{

// C: 					/* LIMIT ALL is represented as a NULL constant */
// C: 					$$ = makeNullAConst(@1);
// makeNullAConst：isnull=true 的 A_Const，位置 = ALL 的起点。
let mut c = ast::AConst::default();
c.isnull = true;
c.location = @1.first as i32;
$$ = ast::Node::AConst(c);
}
		;

select_offset_value:
			a_expr									{
// C:  $$ = $1;
$$ = $1;
}
		;

/*
 * Allowing full expressions without parentheses causes various parsing
 * problems with the trailing ROW/ROWS key words.  SQL spec only calls for
 * <simple value specification>, which is either a literal or a parameter (but
 * an <SQL parameter reference> could be an identifier, bringing up conflicts
 * with ROW/ROWS). We solve this by leveraging the presence of ONLY (see above)
 * to determine whether the expression is missing rather than trying to make it
 * optional in this rule.
 *
 * c_expr covers almost all the spec-required cases (and more), but it doesn't
 * cover signed numeric literals, which are allowed by the spec. So we include
 * those here explicitly. We need FCONST as well as ICONST because values that
 * don't fit in the platform's "long", but do fit in bigint, should still be
 * accepted here. (This is possible in 64-bit Windows as well as all 32-bit
 * builds.)
 */
select_fetch_first_value:
			c_expr									{
// C:  $$ = $1;
$$ = $1;
}
			| '+' I_or_F_const
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "+", NULL, $2, @1);
  // 一元 +/- 运算族未翻译（A_Expr 一元形态）；显式拒绝，不静默丢符号。
  yyerror(&yyflocs[(1) - 1], "signed FETCH/OFFSET value is not supported");
  YYERROR();
}
			| '-' I_or_F_const
				{
// C:  $$ = doNegate($2, @1);
  // 一元 +/- 运算族未翻译（doNegate 的 A_Const 取负分支）；显式拒绝。
  yyerror(&yyflocs[(1) - 1], "signed FETCH/OFFSET value is not supported");
  YYERROR();
}
		;

I_or_F_const:
			Iconst									{
// C:  $$ = makeIntConst($1,@1);
let mut c = ast::AConst::default();
c.ival = $1;
c.location = @1.first as i32;
$$ = ast::Node::AConst(c);
}
			| FCONST								{
// C:  $$ = makeFloatConst($1,@1);
$$ = crate::dialect::pg::actions::numeric_float_at(&mut yyframe, 1, false, @1.first as i32);
}
		;

/* noise words */
row_or_rows: ROW									{
// C:  $$ = 0;
$$ = 0;
}
			| ROWS									{
// C:  $$ = 0;
$$ = 0;
}
		;

first_or_next: FIRST_P								{
// C:  $$ = 0;
$$ = 0;
}
			| NEXT									{
// C:  $$ = 0;
$$ = 0;
}
		;


/*
 * This syntax for group_clause tries to follow the spec quite closely.
 * However, the spec allows only column references, not expressions,
 * which introduces an ambiguity between implicit row constructors
 * (a,b) and lists of column references.
 *
 * We handle this by using the a_expr production for what the spec calls
 * <ordinary grouping set>, which in the spec represents either one column
 * reference or a parenthesized list of column references. Then, we check the
 * top node of the a_expr to see if it's an implicit RowExpr, and if so, just
 * grab and use the list, discarding the node. (this is done in parse analysis,
 * not here)
 *
 * (we abuse the row_format field of RowExpr to distinguish implicit and
 * explicit row constructors; it's debatable if anyone sanely wants to use them
 * in a group clause, but if they have a reason to, we make it possible.)
 *
 * Each item in the group_clause list is either an expression tree or a
 * GroupingSet node of some type.
 */
group_clause:
			GROUP_P BY set_quantifier group_by_list
				{

// C: 					GroupClause *n = (GroupClause *) palloc(sizeof(GroupClause));

// C: 					n->distinct = $3 == SET_QUANTIFIER_DISTINCT;
// C: 					n->list = $4;
// C: 					$$ = n;
let quant: ast::SetQuantifier = $3;
let list: Vec<ast::Node> = $4;
let mut n = Box::<ast::GroupClause>::default();
n.distinct = quant == ast::SetQuantifier::Distinct;
n.list = list;
$$ = n;
}
			| /*EMPTY*/
				{

// C: 					GroupClause *n = (GroupClause *) palloc(sizeof(GroupClause));

// C: 					n->distinct = false;
// C: 					n->list = NIL;
// C: 					$$ = n;
let mut n = Box::<ast::GroupClause>::default();
n.distinct = false;
n.list = Vec::new();
$$ = n;
}
		;

group_by_list:
			group_by_item							{
// C:  $$ = list_make1($1);
let item: ast::Node = $1;
$$ = vec![item];
}
			| group_by_list ',' group_by_item		{
// C:  $$ = lappend($1,$3);
let mut list: Vec<ast::Node> = $1;
let item: ast::Node = $3;
list.push(item);
$$ = list;
}
		;

group_by_item:
			a_expr									{
// C:  $$ = $1;
$$ = $1;
}
			| empty_grouping_set					{
// C:  $$ = $1;
$$ = $1;
}
			| cube_clause							{
// C:  $$ = $1;
$$ = $1;
}
			| rollup_clause							{
// C:  $$ = $1;
$$ = $1;
}
			| grouping_sets_clause					{
// C:  $$ = $1;
$$ = $1;
}
		;

empty_grouping_set:
			'(' ')'
				{

// C: 					$$ = (Node *) makeGroupingSet(GROUPING_SET_EMPTY, NIL, @1);

$$ = ast::make_grouping_set(ast::GroupingSetKind::Empty, Vec::new(), @1.first as i32);
}
		;

/*
 * These hacks rely on setting precedence of CUBE and ROLLUP below that of '(',
 * so that they shift in these rules rather than reducing the conflicting
 * unreserved_keyword rule.
 */

rollup_clause:
			ROLLUP '(' expr_list ')'
				{

// C: 					$$ = (Node *) makeGroupingSet(GROUPING_SET_ROLLUP, $3, @1);

let content: Vec<ast::Node> = $3;
$$ = ast::make_grouping_set(ast::GroupingSetKind::Rollup, content, @1.first as i32);
}
		;

cube_clause:
			CUBE '(' expr_list ')'
				{

// C: 					$$ = (Node *) makeGroupingSet(GROUPING_SET_CUBE, $3, @1);

let content: Vec<ast::Node> = $3;
$$ = ast::make_grouping_set(ast::GroupingSetKind::Cube, content, @1.first as i32);
}
		;

grouping_sets_clause:
			GROUPING SETS '(' group_by_list ')'
				{

// C: 					$$ = (Node *) makeGroupingSet(GROUPING_SET_SETS, $4, @1);

// content 元素可以是表达式或内层 GroupingSet（group_by_item 全族）。
let content: Vec<ast::Node> = $4;
$$ = ast::make_grouping_set(ast::GroupingSetKind::Sets, content, @1.first as i32);
}
		;

having_clause:
			HAVING a_expr							{
// C:  $$ = $2;
$$ = $2;
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

for_locking_clause:
			for_locking_items						{
// C:  $$ = $1;
$$ = $1;
}
			| FOR READ ONLY							{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

opt_for_locking_clause:
			for_locking_clause						{
// C:  $$ = $1;
$$ = $1;
}
			| /* EMPTY */							{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

for_locking_items:
			for_locking_item						{
// C:  $$ = list_make1($1);
let item: ast::Node = $1;
$$ = vec![item];
}
			| for_locking_items for_locking_item	{
// C:  $$ = lappend($1, $2);
let mut list: Vec<ast::Node> = $1;
let item: ast::Node = $2;
list.push(item);
$$ = list;
}
		;

for_locking_item:
			for_locking_strength locked_rels_list opt_nowait_or_skip
				{

// C: 					LockingClause *n = makeNode(LockingClause);

// C: 					n->lockedRels = $2;
// C: 					n->strength = $1;
// C: 					n->waitPolicy = $3;
// C: 					$$ = (Node *) n;

// strength / waitPolicy 是 <ival> 通道上的上游枚举数值码。
let strength = ast::LockClauseStrength::from_code($1);
let locked_rels: Vec<ast::Node> = $2;
let wait_policy = ast::LockWaitPolicy::from_code($3);
let mut n = ast::LockingClause::default();
n.locked_rels = locked_rels;
n.strength = strength;
n.wait_policy = wait_policy;
$$ = ast::Node::LockingClause(Box::new(n));
}
		;

for_locking_strength:
			FOR UPDATE							{
// C:  $$ = LCS_FORUPDATE;
$$ = ast::LockClauseStrength::ForUpdate.code() as i64;
}
			| FOR NO KEY UPDATE					{
// C:  $$ = LCS_FORNOKEYUPDATE;
$$ = ast::LockClauseStrength::ForNoKeyUpdate.code() as i64;
}
			| FOR SHARE							{
// C:  $$ = LCS_FORSHARE;
$$ = ast::LockClauseStrength::ForShare.code() as i64;
}
			| FOR KEY SHARE						{
// C:  $$ = LCS_FORKEYSHARE;
$$ = ast::LockClauseStrength::ForKeyShare.code() as i64;
}
		;

locked_rels_list:
			OF qualified_name_list					{
// C:  $$ = $2;
let rels: Vec<ast::Node> = $2;
$$ = rels;
}
			| /* EMPTY */							{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;


/*
 * We should allow ROW '(' expr_list ')' too, but that seems to require
 * making VALUES a fully reserved word, which will probably break more apps
 * than allowing the noise-word is worth.
 */
values_clause:
			VALUES '(' expr_list ')'
				{

// C: 					SelectStmt *n = makeNode(SelectStmt);

// C: 					n->valuesLists = list_make1($3);
// C: 					$$ = (Node *) n;
let row: Vec<ast::Node> = $3;
let mut n = ast::SelectStmt::default();
n.values_lists = vec![ast::Node::List(row)];
$$ = ast::Node::SelectStmt(Box::new(n));
}
			| values_clause ',' '(' expr_list ')'
				{

// C: 					SelectStmt *n = (SelectStmt *) $1;

// C: 					n->valuesLists = lappend(n->valuesLists, $4);
// C: 					$$ = (Node *) n;
let prev: ast::Node = $1;
let row: Vec<ast::Node> = $4;
match prev {
    ast::Node::SelectStmt(mut sel) => {
        sel.values_lists.push(ast::Node::List(row));
        $$ = ast::Node::SelectStmt(sel);
    }
    _ => {
        // 防御：values_clause 的产物恒为 SelectStmt。
        yyerror(&yyflocs[(1) - 1], "VALUES clause is not a SELECT");
        YYERROR();
    }
}
}
		;


/*****************************************************************************
 *
 *	clauses common to all Optimizable Stmts:
 *		from_clause		- allow list of both JOIN expressions and table names
 *		where_clause	- qualifications for joins or restrictions
 *
 *****************************************************************************/

from_clause:
			FROM from_list							{
// C:  $$ = $2;
$$ = $2;
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

from_list:
			table_ref								{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| from_list ',' table_ref				{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

/*
 * table_ref is where an alias clause can be attached.
 */
table_ref:	relation_expr opt_alias_clause
				{

// C: 					$1->alias = $2;
// C: 					$$ = (Node *) $1;
let mut rv = $1;
rv.alias = $2.map(|a| *a);
$$ = ast::Node::RangeVar(*rv);
}
			| relation_expr opt_alias_clause tablesample_clause
				{

// C: 					RangeTableSample *n = (RangeTableSample *) $3;

// C: 					$1->alias = $2;
// C: 					/* relation_expr goes inside the RangeTableSample node */
// C: 					n->relation = (Node *) $1;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::range_table_sample(&mut yyframe, 1, 2, 3);
}
			| func_table func_alias_clause
				{

// C: 					RangeFunction *n = (RangeFunction *) $1;

// C: 					n->alias = linitial($2);
// C: 					n->coldeflist = lsecond($2);
// C: 					$$ = (Node *) n;

// 函数表（RangeFunction）：func_alias_clause 是上游二元素 List
// [alias_or_NULL, coldeflist] 的镜像（元素 1 = Node::Alias/Node::Empty，
// 元素 2 = Node::List）。alias / coldeflist 由本动作装配（上游同）。
let mut rf: ast::RangeFunction = match $1 {
    ast::Node::RangeFunction(rf) => *rf,
    _ => {
        yyerror(&yyflocs[(1) - 1], "internal: func_table produced no RangeFunction");
        YYERROR();
        ast::RangeFunction::default()
    }
};
let clause: Vec<ast::Node> = $2;
rf.alias = match clause.first() {
    Some(ast::Node::Alias(a)) => Some(a.clone()),
    Some(x) if x.is_empty() => None,
    _ => {
        yyerror(&yyflocs[(1) - 1], "internal: func_alias_clause shape");
        YYERROR();
        None
    }
};
rf.coldeflist = match clause.get(1) {
    Some(ast::Node::List(items)) => items.clone(),
    _ => {
        yyerror(&yyflocs[(1) - 1], "internal: func_alias_clause coldeflist");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Node::RangeFunction(Box::new(rf));
}
			| LATERAL_P func_table func_alias_clause
				{

// C: 					RangeFunction *n = (RangeFunction *) $2;

// C: 					n->lateral = true;
// C: 					n->alias = linitial($3);
// C: 					n->coldeflist = lsecond($3);
// C: 					$$ = (Node *) n;

// LATERAL 函数表：与上一形态同装配，lateral = true（上游同）。
let mut rf: ast::RangeFunction = match $2 {
    ast::Node::RangeFunction(rf) => *rf,
    _ => {
        yyerror(&yyflocs[(1) - 1], "internal: func_table produced no RangeFunction");
        YYERROR();
        ast::RangeFunction::default()
    }
};
rf.lateral = true;
let clause: Vec<ast::Node> = $3;
rf.alias = match clause.first() {
    Some(ast::Node::Alias(a)) => Some(a.clone()),
    Some(x) if x.is_empty() => None,
    _ => {
        yyerror(&yyflocs[(1) - 1], "internal: func_alias_clause shape");
        YYERROR();
        None
    }
};
rf.coldeflist = match clause.get(1) {
    Some(ast::Node::List(items)) => items.clone(),
    _ => {
        yyerror(&yyflocs[(1) - 1], "internal: func_alias_clause coldeflist");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Node::RangeFunction(Box::new(rf));
}
			| xmltable opt_alias_clause
				{

// C: 					RangeTableFunc *n = (RangeTableFunc *) $1;

// C: 					n->alias = $2;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::range_table_func(&mut yyframe, 1, 2, false);
}
			| LATERAL_P xmltable opt_alias_clause
				{

// C: 					RangeTableFunc *n = (RangeTableFunc *) $2;

// C: 					n->lateral = true;
// C: 					n->alias = $3;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::range_table_func(&mut yyframe, 2, 3, true);
}
			| select_with_parens opt_alias_clause
				{

// C: 					RangeSubselect *n = makeNode(RangeSubselect);

// C: 					n->lateral = false;
// C: 					n->subquery = $1;
// C: 					n->alias = $2;
// C: 					$$ = (Node *) n;

// FROM 子查询（RangeSubselect）：subquery 是 select_with_parens 的产物，
// alias 为可选表别名；location 为本实现为错误定位补的受控扩展字段
// （上游 RangeSubselect 无 location，见 DEVIATIONS D-36）。
let subquery: ast::Node = $1;
let alias = $2.map(|a| *a);
let mut n = ast::RangeSubselect::default();
n.lateral = false;
n.subquery = Box::new(subquery);
n.alias = alias;
n.location = yyflocs[(1) - 1].first as i32;
$$ = ast::Node::RangeSubselect(Box::new(n));
}
			| LATERAL_P select_with_parens opt_alias_clause
				{

// C: 					RangeSubselect *n = makeNode(RangeSubselect);

// C: 					n->lateral = true;
// C: 					n->subquery = $2;
// C: 					n->alias = $3;
// C: 					$$ = (Node *) n;

// LATERAL 子查询：lateral = true（上游同）；location 锚在 LATERAL 起点
// （本镜像受控扩展字段，见 DEVIATIONS D-36）。
let subquery: ast::Node = $2;
let alias = $3.map(|a| *a);
let mut n = ast::RangeSubselect::default();
n.lateral = true;
n.subquery = Box::new(subquery);
n.alias = alias;
n.location = yyflocs[(1) - 1].first as i32;
$$ = ast::Node::RangeSubselect(Box::new(n));
}
			| joined_table
				{

// C: 					$$ = (Node *) $1;

$$ = ast::Node::JoinExpr(*$1);
}
			| '(' joined_table ')' alias_clause
				{

// C: 					$2->alias = $4;
// C: 					$$ = (Node *) $2;

// 带括号的连接树可再挂别名：`(t JOIN u ON …) AS x`。
let mut j: ast::JoinExpr = *$2;
j.alias = $4.map(|a| *a);
$$ = ast::Node::JoinExpr(j);
}
		;


/*
 * It may seem silly to separate joined_table from table_ref, but there is
 * method in SQL's madness: if you don't do it this way you get reduce-
 * reduce conflicts, because it's not clear to the parser generator whether
 * to expect alias_clause after ')' or not.  For the same reason we must
 * treat 'JOIN' and 'join_type JOIN' separately, rather than allowing
 * join_type to expand to empty; if we try it, the parser generator can't
 * figure out when to reduce an empty join_type right after table_ref.
 *
 * Note that a CROSS JOIN is the same as an unqualified
 * INNER JOIN, and an INNER JOIN/ON has the same shape
 * but a qualification expression to limit membership.
 * A NATURAL JOIN implicitly matches column names between
 * tables and the shape is determined by which columns are
 * in common. We'll collect columns during the later transformations.
 */

joined_table:
			'(' joined_table ')'
				{

// C: 					$$ = $2;

// 括号不产生 AST 节点（与上游同）：`(a JOIN b ON …)` 直接返回内层树。
$$ = $2;
}
			| table_ref CROSS JOIN table_ref
				{

// C: 					/* CROSS JOIN is same as unqualified inner join */
// C: 					JoinExpr   *n = makeNode(JoinExpr);

// C: 					n->jointype = JOIN_INNER;
// C: 					n->isNatural = false;
// C: 					n->larg = $1;
// C: 					n->rarg = $4;
// C: 					n->usingClause = NIL;
// C: 					n->join_using_alias = NULL;
// C: 					n->quals = NULL;
// C: 					$$ = n;

// 上游把 CROSS JOIN 归为 JOIN_INNER；本镜像保留 Cross 判别值以便
// unparse 区分书写形态（无 ON，见 ast::JoinType 注释与账本 §4.4）。
let mut n = Box::<ast::JoinExpr>::default();
n.jointype = ast::JoinType::Cross;
n.is_natural = false;
n.larg = Box::new($1);
n.rarg = Box::new($4);
n.using_clause = Vec::new();
n.join_using_alias = None;
n.quals = Box::new(ast::Node::Empty);
$$ = n;
}
			| table_ref join_type JOIN table_ref join_qual
				{

// C: 					JoinExpr   *n = makeNode(JoinExpr);

// C: 					n->jointype = $2;
// C: 					n->isNatural = false;
// C: 					n->larg = $1;
// C: 					n->rarg = $4;
// C: 					if ($5 != NULL && IsA($5, List))
// C: 					{
// C: 						 /* USING clause */
// C: 						n->usingClause = linitial_node(List, castNode(List, $5));
// C: 						n->join_using_alias = lsecond_node(Alias, castNode(List, $5));
// C: 					}
// C: 					else
// C: 					{
// C: 						/* ON clause */
// C: 						n->quals = $5;
// C: 					}
// C: 					$$ = n;

// join_qual 的 JoinQual 枚举已区分 USING/ON（等价于上游 IsA(List)）。
let mut n = Box::<ast::JoinExpr>::default();
n.jointype = $2;
n.is_natural = false;
n.larg = Box::new($1);
n.rarg = Box::new($4);
let qual: Box<ast::JoinQual> = $5;
match *qual {
    ast::JoinQual::Using { columns, alias } => {
        n.using_clause = columns;
        n.join_using_alias = alias;
        n.quals = Box::new(ast::Node::Empty);
    }
    ast::JoinQual::On(q) => {
        n.using_clause = Vec::new();
        n.join_using_alias = None;
        n.quals = Box::new(q);
    }
}
$$ = n;
}
			| table_ref JOIN table_ref join_qual
				{

// C: 					/* letting join_type reduce to empty doesn't work */
// C: 					JoinExpr   *n = makeNode(JoinExpr);

// C: 					n->jointype = JOIN_INNER;
// C: 					n->isNatural = false;
// C: 					n->larg = $1;
// C: 					n->rarg = $3;
// C: 					if ($4 != NULL && IsA($4, List))
// C: 					{
// C: 						/* USING clause */
// C: 						n->usingClause = linitial_node(List, castNode(List, $4));
// C: 						n->join_using_alias = lsecond_node(Alias, castNode(List, $4));
// C: 					}
// C: 					else
// C: 					{
// C: 						/* ON clause */
// C: 						n->quals = $4;
// C: 					}
// C: 					$$ = n;

let mut n = Box::<ast::JoinExpr>::default();
n.jointype = ast::JoinType::Inner;
n.is_natural = false;
n.larg = Box::new($1);
n.rarg = Box::new($3);
let qual: Box<ast::JoinQual> = $4;
match *qual {
    ast::JoinQual::Using { columns, alias } => {
        n.using_clause = columns;
        n.join_using_alias = alias;
        n.quals = Box::new(ast::Node::Empty);
    }
    ast::JoinQual::On(q) => {
        n.using_clause = Vec::new();
        n.join_using_alias = None;
        n.quals = Box::new(q);
    }
}
$$ = n;
}
			| table_ref NATURAL join_type JOIN table_ref
				{

// C: 					JoinExpr   *n = makeNode(JoinExpr);

// C: 					n->jointype = $3;
// C: 					n->isNatural = true;
// C: 					n->larg = $1;
// C: 					n->rarg = $5;
// C: 					n->usingClause = NIL; /* figure out which columns later... */
// C: 					n->join_using_alias = NULL;
// C: 					n->quals = NULL; /* fill later */
// C: 					$$ = n;

// NATURAL：列匹配延后到分析阶段，解析期只记录 isNatural 与连接类型。
let mut n = Box::<ast::JoinExpr>::default();
n.jointype = $3;
n.is_natural = true;
n.larg = Box::new($1);
n.rarg = Box::new($5);
n.using_clause = Vec::new();
n.join_using_alias = None;
n.quals = Box::new(ast::Node::Empty);
$$ = n;
}
			| table_ref NATURAL JOIN table_ref
				{

// C: 					/* letting join_type reduce to empty doesn't work */
// C: 					JoinExpr   *n = makeNode(JoinExpr);

// C: 					n->jointype = JOIN_INNER;
// C: 					n->isNatural = true;
// C: 					n->larg = $1;
// C: 					n->rarg = $4;
// C: 					n->usingClause = NIL; /* figure out which columns later... */
// C: 					n->join_using_alias = NULL;
// C: 					n->quals = NULL; /* fill later */
// C: 					$$ = n;

// NATURAL JOIN 无连接类型修饰：jointype = JOIN_INNER。
let mut n = Box::<ast::JoinExpr>::default();
n.jointype = ast::JoinType::Inner;
n.is_natural = true;
n.larg = Box::new($1);
n.rarg = Box::new($4);
n.using_clause = Vec::new();
n.join_using_alias = None;
n.quals = Box::new(ast::Node::Empty);
$$ = n;
}
		;

alias_clause:
			AS ColId '(' name_list ')'
				{

// C: 					$$ = makeNode(Alias);
// C: 					$$->aliasname = $2;
// C: 					$$->colnames = $4;

// 列别名表：colnames = name_list（元素 Node::String，上游 List of String）。
let name: String = $2;
let colnames: Vec<ast::Node> = $4;
let mut a = Box::<ast::Alias>::default();
a.aliasname = name;
a.colnames = colnames;
$$ = Some(a);
}
			| AS ColId
				{

// C: 					$$ = makeNode(Alias);
// C: 					$$->aliasname = $2;
let name: String = $2;
let mut a = Box::<ast::Alias>::default();
a.aliasname = name;
$$ = Some(a);
}
			| ColId '(' name_list ')'
				{

// C: 					$$ = makeNode(Alias);
// C: 					$$->aliasname = $1;
// C: 					$$->colnames = $3;

// 列别名表（无 AS 书写形态）：同上装配。
let name: String = $1;
let colnames: Vec<ast::Node> = $3;
let mut a = Box::<ast::Alias>::default();
a.aliasname = name;
a.colnames = colnames;
$$ = Some(a);
}
			| ColId
				{

// C: 					$$ = makeNode(Alias);
// C: 					$$->aliasname = $1;
let name: String = $1;
let mut a = Box::<ast::Alias>::default();
a.aliasname = name;
$$ = Some(a);
}
		;

opt_alias_clause: alias_clause						{
// C:  $$ = $1;
$$ = $1;
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = None;
}
		;

/*
 * The alias clause after JOIN ... USING only accepts the AS ColId spelling,
 * per SQL standard.  (The grammar could parse the other variants, but they
 * don't seem to be useful, and it might lead to parser problems in the
 * future.)
 */
opt_alias_clause_for_join_using:
			AS ColId
				{

// C: 					$$ = makeNode(Alias);
// C: 					$$->aliasname = $2;
// C: 					/* the column name list will be inserted later */

// 仅在 JOIN … USING 路径可达；作为 JoinQual::Using.alias 传给 JoinExpr。
let mut a = Box::<ast::Alias>::default();
a.aliasname = $2;
$$ = Some(a);
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = None;
}
		;

/*
 * func_alias_clause can include both an Alias and a coldeflist, so we make it
 * return a 2-element list that gets disassembled by calling production.
 */
func_alias_clause:
			alias_clause
				{

// C: 					$$ = list_make2($1, NIL);

// 上游二元素 List [alias, NIL] 的镜像：元素 1 = Node::Alias（第十九片起
// Alias 亦是 Node 变体），元素 2 = 空 Node::List。
let alias = $1;
let alias_node = match alias {
    Some(a) => ast::Node::Alias(*a),
    None => ast::Node::Empty,
};
$$ = vec![alias_node, ast::Node::List(Vec::new())];
}
			| AS '(' TableFuncElementList ')'
				{

// C: 					$$ = list_make2(NULL, $3);

// [NULL, coldeflist]：仅列定义表、无表别名。
let coldefs: Vec<ast::Node> = $3;
$$ = vec![ast::Node::Empty, ast::Node::List(coldefs)];
}
			| AS ColId '(' TableFuncElementList ')'
				{

// C: 					Alias	   *a = makeNode(Alias);

// C: 					a->aliasname = $2;
// C: 					$$ = list_make2(a, $4);

let name: String = $2;
let coldefs: Vec<ast::Node> = $4;
let mut a = Box::<ast::Alias>::default();
a.aliasname = name;
$$ = vec![ast::Node::Alias(*a), ast::Node::List(coldefs)];
}
			| ColId '(' TableFuncElementList ')'
				{

// C: 					Alias	   *a = makeNode(Alias);

// C: 					a->aliasname = $1;
// C: 					$$ = list_make2(a, $3);

let name: String = $1;
let coldefs: Vec<ast::Node> = $3;
let mut a = Box::<ast::Alias>::default();
a.aliasname = name;
$$ = vec![ast::Node::Alias(*a), ast::Node::List(coldefs)];
}
			| /*EMPTY*/
				{

// C: 					$$ = list_make2(NULL, NIL);

$$ = vec![ast::Node::Empty, ast::Node::List(Vec::new())];
}
		;

join_type:	FULL opt_outer							{
// C:  $$ = JOIN_FULL;
$$ = ast::JoinType::Full;
}
			| LEFT opt_outer						{
// C:  $$ = JOIN_LEFT;
$$ = ast::JoinType::Left;
}
			| RIGHT opt_outer						{
// C:  $$ = JOIN_RIGHT;
$$ = ast::JoinType::Right;
}
			| INNER_P								{
// C:  $$ = JOIN_INNER;
$$ = ast::JoinType::Inner;
}
		;

/* OUTER is just noise... */
opt_outer: OUTER_P
			| /*EMPTY*/
		;

/* JOIN qualification clauses
 * Possibilities are:
 *	USING ( column list ) [ AS alias ]
 *						  allows only unqualified column names,
 *						  which must match between tables.
 *	ON expr allows more general qualifications.
 *
 * We return USING as a two-element List (the first item being a sub-List
 * of the common column names, and the second either an Alias item or NULL).
 * An ON-expr will not be a List, so it can be told apart that way.
 */

join_qual: USING '(' name_list ')' opt_alias_clause_for_join_using
				{

// C: 					$$ = (Node *) list_make2($3, $5);

// 上游二元 List = [列名子列表, Alias/NULL]；这里用 JoinQual::Using 显式建模。
let columns: Vec<ast::Node> = $3;
let alias = $5.map(|a| *a);
$$ = Box::new(ast::JoinQual::Using { columns, alias });
}
			| ON a_expr
				{

// C: 					$$ = $2;

$$ = Box::new(ast::JoinQual::On($2));
}
		;


relation_expr:
			qualified_name
				{

// C: 					/* inheritance query, implicitly */
// C: 					$$ = $1;
// C: 					$$->inh = true;
// C: 					$$->alias = NULL;
let mut rv = $1;
rv.inh = true;
rv.alias = None;
$$ = rv;
}
			| extended_relation_expr
				{

// C: 					$$ = $1;
$$ = $1;
}
		;

extended_relation_expr:
			qualified_name '*'
				{

// C: 					/* inheritance query, explicitly */
// C: 					$$ = $1;
// C: 					$$->inh = true;
// C: 					$$->alias = NULL;
let mut rv = $1;
rv.inh = true;
rv.alias = None;
$$ = rv;
}
			| ONLY qualified_name
				{

// C: 					/* no inheritance */
// C: 					$$ = $2;
// C: 					$$->inh = false;
// C: 					$$->alias = NULL;
let mut rv = $2;
rv.inh = false;
rv.alias = None;
$$ = rv;
}
			| ONLY '(' qualified_name ')'
				{

// C: 					/* no inheritance, SQL99-style syntax */
// C: 					$$ = $3;
// C: 					$$->inh = false;
// C: 					$$->alias = NULL;
let mut rv = $3;
rv.inh = false;
rv.alias = None;
$$ = rv;
}
		;


relation_expr_list:
			relation_expr							{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::range_list1(&mut yyframe, 1);
}
			| relation_expr_list ',' relation_expr	{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::range_list(&mut yyframe, 1, Some(1), Some(3));
}
		;


/*
 * Given "UPDATE foo set set ...", we have to decide without looking any
 * further ahead whether the first "set" is an alias or the UPDATE's SET
 * keyword.  Since "set" is allowed as a column name both interpretations
 * are feasible.  We resolve the shift/reduce conflict by giving the first
 * relation_expr_opt_alias production a higher precedence than the SET token
 * has, causing the parser to prefer to reduce, in effect assuming that the
 * SET is not an alias.
 */
relation_expr_opt_alias: relation_expr					%prec UMINUS
				{

// C: 					$$ = $1;

$$ = $1;
}
			| relation_expr ColId
				{

// C: 					Alias	   *alias = makeNode(Alias);

// C: 					alias->aliasname = $2;
// C: 					$1->alias = alias;
// C: 					$$ = $1;
let mut rv = $1;
rv.alias = Some(ast::Alias { aliasname: $2, colnames: Vec::new() });
$$ = rv;
}
			| relation_expr AS ColId
				{

// C: 					Alias	   *alias = makeNode(Alias);

// C: 					alias->aliasname = $3;
// C: 					$1->alias = alias;
// C: 					$$ = $1;
let mut rv = $1;
rv.alias = Some(ast::Alias { aliasname: $3, colnames: Vec::new() });
$$ = rv;
}
		;

/*
 * TABLESAMPLE decoration in a FROM item
 */
tablesample_clause:
			TABLESAMPLE func_name '(' expr_list ')' opt_repeatable_clause
				{

// C: 					RangeTableSample *n = makeNode(RangeTableSample);

// C: 					/* n->relation will be filled in later */
// C: 					n->method = $2;
// C: 					n->args = $4;
// C: 					n->repeatable = $6;
// C: 					n->location = @2;
// C: 					$$ = (Node *) n;

$$ = crate::dialect::pg::actions::tablesample_clause(&mut yyframe, 2, 4, 6, (@2).first as i32);
}
		;

opt_repeatable_clause:
			REPEATABLE '(' a_expr ')'	{
// C:  $$ = (Node *) $3;
$$ = crate::dialect::pg::actions::take_node(&mut yyframe, 3);
}
			| /*EMPTY*/					{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

/*
 * func_table represents a function invocation in a FROM list. It can be
 * a plain function call, like "foo(...)", or a ROWS FROM expression with
 * one or more function calls, "ROWS FROM (foo(...), bar(...))",
 * optionally with WITH ORDINALITY attached.
 * In the ROWS FROM syntax, a column definition list can be given for each
 * function, for example:
 *     ROWS FROM (foo() AS (foo_res_a text, foo_res_b text),
 *                bar() AS (bar_res_a text, bar_res_b text))
 * It's also possible to attach a column definition list to the RangeFunction
 * as a whole, but that's handled by the table_ref production.
 */
func_table: func_expr_windowless opt_ordinality
				{

// C: 					RangeFunction *n = makeNode(RangeFunction);

// C: 					n->lateral = false;
// C: 					n->ordinality = $2;
// C: 					n->is_rowsfrom = false;
// C: 					n->functions = list_make1(list_make2($1, NIL));
// C: 					/* alias and coldeflist are set by table_ref production */
// C: 					$$ = (Node *) n;

// functions 元素 = 上游 (funcexpr, coldeflist) 二元 List 的镜像
// Node::List([funcexpr, Node::List(NIL)])；alias / coldeflist 由 table_ref 装配。
let funcexpr: ast::Node = $1;
let ordinality: bool = $2;
let mut n = ast::RangeFunction::default();
n.lateral = false;
n.ordinality = ordinality;
n.is_rowsfrom = false;
n.functions = vec![ast::Node::List(vec![funcexpr, ast::Node::List(Vec::new())])];
$$ = ast::Node::RangeFunction(Box::new(n));
}
			| ROWS FROM '(' rowsfrom_list ')' opt_ordinality
				{

// C: 					RangeFunction *n = makeNode(RangeFunction);

// C: 					n->lateral = false;
// C: 					n->ordinality = $6;
// C: 					n->is_rowsfrom = true;
// C: 					n->functions = $4;
// C: 					/* alias and coldeflist are set by table_ref production */
// C: 					$$ = (Node *) n;

let functions: Vec<ast::Node> = $4;
let ordinality: bool = $6;
let mut n = ast::RangeFunction::default();
n.lateral = false;
n.ordinality = ordinality;
n.is_rowsfrom = true;
n.functions = functions;
$$ = ast::Node::RangeFunction(Box::new(n));
}
		;

rowsfrom_item: func_expr_windowless opt_col_def_list
				{
// C:  $$ = list_make2($1, $2);
// (funcexpr, coldeflist) 对：<list> 槽位的值是二元素 List（上游同）——
// 这里以 Vec 承载，由 rowsfrom_list 包装为 Node::List（RangeFunction
// .functions 的元素）。
let funcexpr: ast::Node = $1;
let coldefs: Vec<ast::Node> = $2;
$$ = vec![funcexpr, ast::Node::List(coldefs)];
}
		;

rowsfrom_list:
			rowsfrom_item						{
// C:  $$ = list_make1($1);
let item: Vec<ast::Node> = $1;
$$ = vec![ast::Node::List(item)];
}
			| rowsfrom_list ',' rowsfrom_item	{
// C:  $$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
let item: Vec<ast::Node> = $3;
list.push(ast::Node::List(item));
$$ = list;
}
		;

opt_col_def_list: AS '(' TableFuncElementList ')'	{
// C:  $$ = $3;
let coldefs: Vec<ast::Node> = $3;
$$ = coldefs;
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

opt_ordinality: WITH_LA ORDINALITY					{
// C:  $$ = true;
$$ = true;
}
			| /*EMPTY*/								{
// C:  $$ = false;
$$ = false;
}
		;


where_clause:
			WHERE a_expr							{
// C:  $$ = $2;
$$ = $2;
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

/* variant for UPDATE and DELETE */
where_or_current_clause:
			WHERE a_expr							{
// C:  $$ = $2;
$$ = $2;
}
			| WHERE CURRENT_P OF cursor_name
				{

// C: 					CurrentOfExpr *n = makeNode(CurrentOfExpr);

// C: 					/* cvarno is filled in by parse analysis */
// C: 					n->cursor_name = $4;
// C: 					n->cursor_param = 0;
// C: 					$$ = (Node *) n;

// 第十七片起直译（CurrentOfExpr 建模；cvarno 由分析阶段回填，解析期恒 0；
// UPDATE/DELETE 的 where_clause = Node::CurrentOfExpr）。
let cursor_name: String = $4;
let mut n = ast::CurrentOfExpr::default();
n.cvarno = 0;
n.cursor_name = Some(cursor_name);
n.cursor_param = 0;
$$ = ast::Node::CurrentOfExpr(Box::new(n));
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;


OptTableFuncElementList:
			TableFuncElementList				{
// C:  $$ = $1;
let coldefs: Vec<ast::Node> = $1;
$$ = coldefs;
}
			| /*EMPTY*/							{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

TableFuncElementList:
			TableFuncElement
				{

// C: 					$$ = list_make1($1);

let el: ast::Node = $1;
$$ = vec![el];
}
			| TableFuncElementList ',' TableFuncElement
				{

// C: 					$$ = lappend($1, $3);

let mut list: Vec<ast::Node> = $1;
let el: ast::Node = $3;
list.push(el);
$$ = list;
}
		;

TableFuncElement:	ColId Typename opt_collate_clause
				{

// C: 					ColumnDef *n = makeNode(ColumnDef);

// C: 					n->colname = $1;
// C: 					n->typeName = $2;
// C: 					n->inhcount = 0;
// C: 					n->is_local = true;
// C: 					n->is_not_null = false;
// C: 					n->is_from_type = false;
// C: 					n->storage = 0;
// C: 					n->raw_default = NULL;
// C: 					n->cooked_default = NULL;
// C: 					n->collClause = (CollateClause *) $3;
// C: 					n->collOid = InvalidOid;
// C: 					n->constraints = NIL;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;

// 列定义表元素（函数表 `AS (c type, …)` 的列）；COLLATE 形态由
// opt_collate_clause 的既有显式拒绝拦截（见账本 §5.1.1）。
let colname: String = $1;
let type_name: ast::TypeName = *$2;
let coll_clause: ast::Node = $3;
let mut n = ast::ColumnDef::default();
n.colname = colname;
n.type_name = Some(type_name);
n.inhcount = 0;
n.is_local = true;
n.is_not_null = false;
n.is_from_type = false;
n.storage = 0;
n.raw_default = Box::new(ast::Node::Empty);
n.cooked_default = Box::new(ast::Node::Empty);
n.coll_clause = Box::new(coll_clause);
n.constraints = Vec::new();
n.location = @1.first as i32;
$$ = ast::Node::ColumnDef(Box::new(n));
}
		;

/*
 * XMLTABLE
 */
xmltable:
			XMLTABLE '(' c_expr xmlexists_argument COLUMNS xmltable_column_list ')'
				{

// C: 					RangeTableFunc *n = makeNode(RangeTableFunc);

// C: 					n->rowexpr = $3;
// C: 					n->docexpr = $4;
// C: 					n->columns = $6;
// C: 					n->namespaces = NIL;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::xmltable(&mut yyframe, 3, 4, 6, None, @1.first as i32);
}
			| XMLTABLE '(' XMLNAMESPACES '(' xml_namespace_list ')' ','
				c_expr xmlexists_argument COLUMNS xmltable_column_list ')'
				{

// C: 					RangeTableFunc *n = makeNode(RangeTableFunc);

// C: 					n->rowexpr = $8;
// C: 					n->docexpr = $9;
// C: 					n->columns = $11;
// C: 					n->namespaces = $5;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;


$$ = crate::dialect::pg::actions::xmltable(&mut yyframe, 8, 9, 11, Some(5), @1.first as i32);
}
		;

xmltable_column_list: xmltable_column_el					{
// C:  $$ = list_make1($1);

$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| xmltable_column_list ',' xmltable_column_el	{
// C:  $$ = lappend($1, $3);

$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

xmltable_column_el:
			ColId Typename
				{

// C: 					RangeTableFuncCol *fc = makeNode(RangeTableFuncCol);

// C: 					fc->colname = $1;
// C: 					fc->for_ordinality = false;
// C: 					fc->typeName = $2;
// C: 					fc->is_not_null = false;
// C: 					fc->colexpr = NULL;
// C: 					fc->coldefexpr = NULL;
// C: 					fc->location = @1;

// C: 					$$ = (Node *) fc;


$$ = crate::dialect::pg::actions::xmltable_column_basic(&mut yyframe, 1, 2, @1.first as i32);
}
			| ColId Typename xmltable_column_option_list
				{

// C: 					RangeTableFuncCol *fc = makeNode(RangeTableFuncCol);
// C: 					ListCell   *option;
// C: 					bool		nullability_seen = false;

// C: 					fc->colname = $1;
// C: 					fc->typeName = $2;
// C: 					fc->for_ordinality = false;
// C: 					fc->is_not_null = false;
// C: 					fc->colexpr = NULL;
// C: 					fc->coldefexpr = NULL;
// C: 					fc->location = @1;

// C: 					foreach(option, $3)
// C: 					{
// C: 						DefElem   *defel = (DefElem *) lfirst(option);

// C: 						if (strcmp(defel->defname, "default") == 0)
// C: 						{
// C: 							if (fc->coldefexpr != NULL)
// C: 								ereport(ERROR,
// C: 										(errcode(ERRCODE_SYNTAX_ERROR),
// C: 										 errmsg("only one DEFAULT value is allowed"),
// C: 										 parser_errposition(defel->location)));
// C: 							fc->coldefexpr = defel->arg;
// C: 						}
// C: 						else if (strcmp(defel->defname, "path") == 0)
// C: 						{
// C: 							if (fc->colexpr != NULL)
// C: 								ereport(ERROR,
// C: 										(errcode(ERRCODE_SYNTAX_ERROR),
// C: 										 errmsg("only one PATH value per column is allowed"),
// C: 										 parser_errposition(defel->location)));
// C: 							fc->colexpr = defel->arg;
// C: 						}
// C: 						else if (strcmp(defel->defname, "__pg__is_not_null") == 0)
// C: 						{
// C: 							if (nullability_seen)
// C: 								ereport(ERROR,
// C: 										(errcode(ERRCODE_SYNTAX_ERROR),
// C: 										 errmsg("conflicting or redundant NULL / NOT NULL declarations for column \"%s\"", fc->colname),
// C: 										 parser_errposition(defel->location)));
// C: 							fc->is_not_null = boolVal(defel->arg);
// C: 							nullability_seen = true;
// C: 						}
// C: 						else
// C: 						{
// C: 							ereport(ERROR,
// C: 									(errcode(ERRCODE_SYNTAX_ERROR),
// C: 									 errmsg("unrecognized column option \"%s\"",
// C: 											defel->defname),
// C: 									 parser_errposition(defel->location)));
// C: 						}
// C: 					}
// C: 					$$ = (Node *) fc;


$$ = match crate::dialect::pg::actions::xmltable_column_options(&mut yyframe, 1, 2, 3, @1.first as i32) {
    Ok(node) => node,
    Err((msg, loc)) => {
        let mut errloc = yyflocs[(3) - 1];
        errloc.first = loc as usize;
        errloc.last = loc as usize;
        yyerror(&errloc, &msg);
        YYERROR();
        ast::Node::Empty
    }
};
}
			| ColId FOR ORDINALITY
				{

// C: 					RangeTableFuncCol *fc = makeNode(RangeTableFuncCol);

// C: 					fc->colname = $1;
// C: 					fc->for_ordinality = true;
// C: 					/* other fields are ignored, initialized by makeNode */
// C: 					fc->location = @1;

// C: 					$$ = (Node *) fc;


$$ = crate::dialect::pg::actions::xmltable_column_ordinality(&mut yyframe, 1, @1.first as i32);
}
		;

xmltable_column_option_list:
			xmltable_column_option_el
				{
// C:  $$ = list_make1($1);

$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| xmltable_column_option_list xmltable_column_option_el
				{
// C:  $$ = lappend($1, $2);

$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
		;

xmltable_column_option_el:
			IDENT b_expr
				{

// C: 					if (strcmp($1, "__pg__is_not_null") == 0)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_SYNTAX_ERROR),
// C: 								 errmsg("option name \"%s\" cannot be used in XMLTABLE", $1),
// C: 								 parser_errposition(@1)));
// C: 					$$ = makeDefElem($1, $2, @1);


$$ = match crate::dialect::pg::actions::xmltable_column_option_ident(&mut yyframe, 1, 2, @1.first as i32) {
    Ok(node) => node,
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], &msg);
        YYERROR();
        ast::Node::Empty
    }
};
}
			| DEFAULT b_expr
				{
// C:  $$ = makeDefElem("default", $2, @1);

$$ = crate::dialect::pg::actions::xmltable_option_expr(&mut yyframe, "default", 2, @1.first as i32);
}
			| NOT NULL_P
				{
// C:  $$ = makeDefElem("__pg__is_not_null", (Node *) makeBoolean(true), @1);

$$ = crate::dialect::pg::actions::xmltable_option_bool("__pg__is_not_null", true, @1.first as i32);
}
			| NULL_P
				{
// C:  $$ = makeDefElem("__pg__is_not_null", (Node *) makeBoolean(false), @1);

$$ = crate::dialect::pg::actions::xmltable_option_bool("__pg__is_not_null", false, @1.first as i32);
}
		;

xml_namespace_list:
			xml_namespace_el
				{
// C:  $$ = list_make1($1);

$$ = crate::dialect::pg::actions::xml_namespace_list1(&mut yyframe, 1);
}
			| xml_namespace_list ',' xml_namespace_el
				{
// C:  $$ = lappend($1, $3);

$$ = crate::dialect::pg::actions::xml_namespace_list_push(&mut yyframe, 1, 3);
}
		;

xml_namespace_el:
			b_expr AS ColLabel
				{

// C: 					$$ = makeNode(ResTarget);
// C: 					$$->name = $3;
// C: 					$$->indirection = NIL;
// C: 					$$->val = $1;
// C: 					$$->location = @1;


$$ = crate::dialect::pg::actions::xml_namespace_named(&mut yyframe, 1, 3, @1.first as i32);
}
			| DEFAULT b_expr
				{

// C: 					$$ = makeNode(ResTarget);
// C: 					$$->name = NULL;
// C: 					$$->indirection = NIL;
// C: 					$$->val = $2;
// C: 					$$->location = @1;


$$ = crate::dialect::pg::actions::xml_namespace_default(&mut yyframe, 2, @1.first as i32);
}
		;

/*****************************************************************************
 *
 *	Type syntax
 *		SQL introduces a large amount of type-specific syntax.
 *		Define individual clauses to handle these cases, and use
 *		 the generic case to handle regular type-extensible Postgres syntax.
 *		- thomas 1997-10-10
 *
 *****************************************************************************/

Typename:	SimpleTypename opt_array_bounds
				{

// C: 					$$ = $1;
// C: 					$$->arrayBounds = $2;
let mut t = $1;
let bounds: Vec<ast::Node> = $2;
t.array_bounds = bounds;
$$ = t;
}
			| SETOF SimpleTypename opt_array_bounds
				{

// C: 					$$ = $2;
// C: 					$$->arrayBounds = $3;
// C: 					$$->setof = true;
$$ = crate::dialect::pg::actions::typename_setof_bounds(&mut yyframe, 2, 3);
}
			/* SQL standard syntax, currently only one-dimensional */
			| SimpleTypename ARRAY '[' Iconst ']'
				{

// C: 					$$ = $1;
// C: 					$$->arrayBounds = list_make1(makeInteger($4));
// makeInteger 无 location（上游 Integer 节点）；以 -1 占位。
let mut t = $1;
let n: i64 = $4;
t.array_bounds = vec![ast::make_int_const(n, -1)];
$$ = t;
}
			| SETOF SimpleTypename ARRAY '[' Iconst ']'
				{

// C: 					$$ = $2;
// C: 					$$->arrayBounds = list_make1(makeInteger($5));
// C: 					$$->setof = true;
$$ = crate::dialect::pg::actions::typename_setof_array_n(&mut yyframe, 2, 5);
}
			| SimpleTypename ARRAY
				{

// C: 					$$ = $1;
// C: 					$$->arrayBounds = list_make1(makeInteger(-1));
let mut t = $1;
t.array_bounds = vec![ast::make_int_const(-1, -1)];
$$ = t;
}
			| SETOF SimpleTypename ARRAY
				{

// C: 					$$ = $2;
// C: 					$$->arrayBounds = list_make1(makeInteger(-1));
// C: 					$$->setof = true;
$$ = crate::dialect::pg::actions::typename_setof_array(&mut yyframe, 2);
}
		;

opt_array_bounds:
			opt_array_bounds '[' ']'
					{
// C:   $$ = lappend($1, makeInteger(-1));
let mut list: Vec<ast::Node> = $1;
list.push(ast::make_int_const(-1, -1));
$$ = list;
}
			| opt_array_bounds '[' Iconst ']'
					{
// C:   $$ = lappend($1, makeInteger($3));
let mut list: Vec<ast::Node> = $1;
let n: i64 = $3;
list.push(ast::make_int_const(n, -1));
$$ = list;
}
			| /*EMPTY*/
					{
// C:   $$ = NIL;
$$ = Vec::new();
}
		;

SimpleTypename:
			GenericType								{
// C:  $$ = $1;
$$ = $1;
}
			| Numeric								{
// C:  $$ = $1;
$$ = $1;
}
			| Bit									{
// C:  $$ = $1;
// 第二十二片起直译：Bit 族（BIT/BIT VARYING + 可选长度）放行。
$$ = $1;
}
			| Character								{
// C:  $$ = $1;
$$ = $1;
}
			| ConstDatetime							{
// C:  $$ = $1;
$$ = $1;
}
			| ConstInterval opt_interval
				{

// C: 					$$ = $1;
// C: 					$$->typmods = $2;
let mut t = $1;
let mods: Vec<ast::Node> = $2;
// 字段限定（YEAR/MONTH/…）在 opt_interval 动作里显式拒绝。
if !mods.is_empty() {
    yyerror(&yyflocs[(2) - 1], "INTERVAL field qualifiers are not supported");
    YYERROR();
}
t.typmods = Vec::new();
$$ = t;
}
			| ConstInterval '(' Iconst ')'
				{

// C: 					$$ = $1;
// C: 					$$->typmods = list_make2(makeIntConst(INTERVAL_FULL_RANGE, -1),
// C: 											 makeIntConst($3, @3));
// 秒精度形态需要 INTERVAL_FULL_RANGE 掩码建模，暂显式拒绝。
yyerror(&yyflocs[(1) - 1], "INTERVAL precision is not supported");
YYERROR();
$$ = Box::new(ast::system_type_name("interval", @1.first as i32));
}
		;

/* We have a separate ConstTypename to allow defaulting fixed-length
 * types such as CHAR() and BIT() to an unspecified length.
 * SQL9x requires that these default to a length of one, but this
 * makes no sense for constructs like CHAR 'hi' and BIT '0101',
 * where there is an obvious better choice to make.
 * Note that ConstInterval is not included here since it must
 * be pushed up higher in the rules to accommodate the postfix
 * options (e.g. INTERVAL '1' YEAR). Likewise, we have to handle
 * the generic-type-name case in AexprConst to avoid premature
 * reduce/reduce conflicts against function names.
 */
ConstTypename:
			Numeric									{
// C:  $$ = $1;
$$ = $1;
}
			| ConstBit								{
// C:  $$ = $1;
// 第二十二片起直译：ConstBit 族放行（typed literal `BIT '…'` 白名单，
// ConstBit 已清 bit(1) 哨兵 typmods）。
$$ = $1;
}
			| ConstCharacter						{
// C:  $$ = $1;
$$ = $1;
}
			| ConstDatetime							{
// C:  $$ = $1;
$$ = $1;
}
		;

/*
 * GenericType covers all type names that don't have special syntax mandated
 * by the standard, including qualified names.  We also allow type modifiers.
 * To avoid parsing conflicts against function invocations, the modifiers
 * have to be shown as expr_list here, but parse analysis will only accept
 * constants for them.
 */
GenericType:
			type_function_name opt_type_modifiers
				{

// C: 					$$ = makeTypeName($1);
// C: 					$$->typmods = $2;
// C: 					$$->location = @1;
// 通用类型名（TEXT/BYTEA/JSON/SERIAL/用户自定义 …）：保留为 simple TypeName
// 文本；仅接受整数常量修饰符（`NUMERIC`/`VARCHAR` 等专用规则不经过这里）。
let name: String = $1;
let typmods: Vec<ast::Node> = $2;
if !typmods.is_empty() && ast::typmod_ints(&typmods).is_none() {
    yyerror(&yyflocs[(2) - 1], "type modifier must be an integer constant");
    YYERROR();
}
let mut t = Box::new(ast::simple_type_name(&name, @1.first as i32));
t.typmods = typmods;
$$ = t;
}
			| type_function_name attrs opt_type_modifiers
				{

// C: 					$$ = makeTypeNameFromNameList(lcons(makeString($1), $2));
// C: 					$$->typmods = $3;
// C: 					$$->location = @1;
// 限定类型名（`pg_catalog.int4` / `myschema.mytype`）：各段原样保留。
let first: String = $1;
let rest: Vec<ast::Node> = $2;
let typmods: Vec<ast::Node> = $3;
if !typmods.is_empty() && ast::typmod_ints(&typmods).is_none() {
    yyerror(&yyflocs[(3) - 1], "type modifier must be an integer constant");
    YYERROR();
}
let mut names: Vec<ast::Node> = Vec::with_capacity(rest.len() + 1);
names.push(ast::Node::String(first));
names.extend(rest);
let mut t = Box::new(ast::type_name_from_names(names, @1.first as i32));
t.typmods = typmods;
$$ = t;
}
		;

opt_type_modifiers: '(' expr_list ')'				{
// C:  $$ = $2;
$$ = $2;
}
					| /* EMPTY */					{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

/*
 * SQL numeric data types
 */
Numeric:	INT_P
				{

// C: 					$$ = SystemTypeName("int4");
// C: 					$$->location = @1;
$$ = Box::new(ast::system_type_name("int4", @1.first as i32));
}
			| INTEGER
				{

// C: 					$$ = SystemTypeName("int4");
// C: 					$$->location = @1;
$$ = Box::new(ast::system_type_name("int4", @1.first as i32));
}
			| SMALLINT
				{

// C: 					$$ = SystemTypeName("int2");
// C: 					$$->location = @1;
$$ = Box::new(ast::system_type_name("int2", @1.first as i32));
}
			| BIGINT
				{

// C: 					$$ = SystemTypeName("int8");
// C: 					$$->location = @1;
$$ = Box::new(ast::system_type_name("int8", @1.first as i32));
}
			| REAL
				{

// C: 					$$ = SystemTypeName("float4");
// C: 					$$->location = @1;
$$ = Box::new(ast::system_type_name("float4", @1.first as i32));
}
			| FLOAT_P opt_float
				{

// C: 					$$ = $2;
// C: 					$$->location = @1;
let mut t = $2;
t.location = @1.first as i32;
$$ = t;
}
			| DOUBLE_P PRECISION
				{

// C: 					$$ = SystemTypeName("float8");
// C: 					$$->location = @1;
$$ = Box::new(ast::system_type_name("float8", @1.first as i32));
}
			| DECIMAL_P opt_type_modifiers
				{

// C: 					$$ = SystemTypeName("numeric");
// C: 					$$->typmods = $2;
// C: 					$$->location = @1;
let typmods: Vec<ast::Node> = $2;
if ast::typmod_ints(&typmods).is_none() && !typmods.is_empty() {
    yyerror(&yyflocs[(1) - 1], "type modifier must be an integer constant");
    YYERROR();
}
let mut t = Box::new(ast::system_type_name("numeric", @1.first as i32));
t.typmods = typmods;
$$ = t;
}
			| DEC opt_type_modifiers
				{

// C: 					$$ = SystemTypeName("numeric");
// C: 					$$->typmods = $2;
// C: 					$$->location = @1;
let typmods: Vec<ast::Node> = $2;
if ast::typmod_ints(&typmods).is_none() && !typmods.is_empty() {
    yyerror(&yyflocs[(1) - 1], "type modifier must be an integer constant");
    YYERROR();
}
let mut t = Box::new(ast::system_type_name("numeric", @1.first as i32));
t.typmods = typmods;
$$ = t;
}
			| NUMERIC opt_type_modifiers
				{

// C: 					$$ = SystemTypeName("numeric");
// C: 					$$->typmods = $2;
// C: 					$$->location = @1;
let typmods: Vec<ast::Node> = $2;
if ast::typmod_ints(&typmods).is_none() {
    yyerror(&yyflocs[(1) - 1], "type modifier must be an integer constant");
    YYERROR();
}
let mut t = Box::new(ast::system_type_name("numeric", @1.first as i32));
t.typmods = typmods;
$$ = t;
}
			| BOOLEAN_P
				{

// C: 					$$ = SystemTypeName("bool");
// C: 					$$->location = @1;
$$ = Box::new(ast::system_type_name("bool", @1.first as i32));
}
		;

opt_float:	'(' Iconst ')'
				{

// C: 					/*
// C: 					 * Check FLOAT() precision limits assuming IEEE floating
// C: 					 * types - thomas 1997-09-18
// C: 					 */
// C: 					if ($2 < 1)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_INVALID_PARAMETER_VALUE),
// C: 								 errmsg("precision for type float must be at least 1 bit"),
// C: 								 parser_errposition(@2)));
// C: 					else if ($2 <= 24)
// C: 						$$ = SystemTypeName("float4");
// C: 					else if ($2 <= 53)
// C: 						$$ = SystemTypeName("float8");
// C: 					else
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_INVALID_PARAMETER_VALUE),
// C: 								 errmsg("precision for type float must be less than 54 bits"),
// C: 								 parser_errposition(@2)));
let p: i64 = $2;
let mut t = if p < 1 {
    yyerror(&yyflocs[(2) - 1], "precision for type float must be at least 1 bit");
    YYERROR();
    Box::new(ast::system_type_name("float8", -1))
} else if p <= 24 {
    Box::new(ast::system_type_name("float4", -1))
} else if p <= 53 {
    Box::new(ast::system_type_name("float8", -1))
} else {
    yyerror(&yyflocs[(2) - 1], "precision for type float must be less than 54 bits");
    YYERROR();
    Box::new(ast::system_type_name("float8", -1))
};
t.typmods = Vec::new();
$$ = t;
}
			| /*EMPTY*/
				{

// C: 					$$ = SystemTypeName("float8");
$$ = Box::new(ast::system_type_name("float8", -1));
}
		;

/*
 * SQL bit-field data types
 * The following implements BIT() and BIT VARYING().
 */
Bit:		BitWithLength
				{

// C: 					$$ = $1;
$$ = $1;
}
			| BitWithoutLength
				{

// C: 					$$ = $1;
$$ = $1;
}
		;

/* ConstBit is like Bit except "BIT" defaults to unspecified length */
/* See notes for ConstCharacter, which addresses same issue for "CHAR" */
ConstBit:	BitWithLength
				{

// C: 					$$ = $1;
$$ = $1;
}
			| BitWithoutLength
				{

// C: 					$$ = $1;
// C: 					$$->typmods = NIL;
// ConstTypename 语境：BIT 缺省为未知长度（清掉 BitWithoutLength 的
// bit(1) 哨兵 typmods）。
$$ = crate::dialect::pg::actions::const_bit_without_length(&mut yyframe);
}
		;

BitWithLength:
			BIT opt_varying '(' expr_list ')'
				{

// C: 					char *typname;

// C: 					typname = $2 ? "varbit" : "bit";
// C: 					$$ = SystemTypeName(typname);
// C: 					$$->typmods = $4;
// C: 					$$->location = @1;
// 第二十二片起直译：bit/varbit 系统类型名（typmods = expr_list）。
let varying: bool = $2;
$$ = crate::dialect::pg::actions::bit_with_length(&mut yyframe, varying, 4, @1.first as i32);
}
		;

BitWithoutLength:
			BIT opt_varying
				{

// C: 					/* bit defaults to bit(1), varbit to no limit */
// C: 					if ($2)
// C: 					{
// C: 						$$ = SystemTypeName("varbit");
// C: 					}
// C: 					else
// C: 					{
// C: 						$$ = SystemTypeName("bit");
// C: 						$$->typmods = list_make1(makeIntConst(1, -1));
// C: 					}
// C: 					$$->location = @1;
// 第二十二片起直译：bit 缺省 bit(1)（makeIntConst(1, -1) 哨兵），varbit
// 无 typmods。
$$ = crate::dialect::pg::actions::bit_without_length($2, @1.first as i32);
}
		;


/*
 * SQL character data types
 * The following implements CHAR() and VARCHAR().
 */
Character:  CharacterWithLength
				{

// C: 					$$ = $1;
$$ = $1;
}
			| CharacterWithoutLength
				{

// C: 					$$ = $1;
$$ = $1;
}
		;

ConstCharacter:  CharacterWithLength
				{

// C: 					$$ = $1;
$$ = $1;
}
			| CharacterWithoutLength
				{

// C: 					/* Length was not specified so allow to be unrestricted.
// C: 					 * This handles problems with fixed-length (bpchar) strings
// C: 					 * which in column definitions must default to a length
// C: 					 * of one, but should not be constrained if the length
// C: 					 * was not specified.
// C: 					 */
// C: 					$$ = $1;
// C: 					$$->typmods = NIL;
let mut t = $1;
t.typmods = Vec::new();
$$ = t;
}
		;

CharacterWithLength:  character '(' Iconst ')'
				{

// C: 					$$ = SystemTypeName($1);
// C: 					$$->typmods = list_make1(makeIntConst($3, @3));
// C: 					$$->location = @1;
let name: String = $1;
let value: i64 = $3;
let mut t = Box::new(ast::system_type_name(&name, @1.first as i32));
t.typmods = vec![ast::make_int_const(value, @3.first as i32)];
$$ = t;
}
		;

CharacterWithoutLength:	 character
				{

// C: 					$$ = SystemTypeName($1);
// C: 					/* char defaults to char(1), varchar to no limit */
// C: 					if (strcmp($1, "bpchar") == 0)
// C: 						$$->typmods = list_make1(makeIntConst(1, -1));
// C: 					$$->location = @1;
let name: String = $1;
let mut t = Box::new(ast::system_type_name(&name, @1.first as i32));
if name == "bpchar" {
    t.typmods = vec![ast::make_int_const(1, -1)];
}
$$ = t;
}
		;

character:	CHARACTER opt_varying
										{
// C:  $$ = $2 ? "varchar": "bpchar";
let varying: bool = $2;
$$ = if varying { String::from("varchar") } else { String::from("bpchar") };
}
			| CHAR_P opt_varying
										{
// C:  $$ = $2 ? "varchar": "bpchar";
let varying: bool = $2;
$$ = if varying { String::from("varchar") } else { String::from("bpchar") };
}
			| VARCHAR
										{
// C:  $$ = "varchar";
$$ = String::from("varchar");
}
			| NATIONAL CHARACTER opt_varying
										{
// C:  $$ = $3 ? "varchar": "bpchar";
yyerror(&yyflocs[(1) - 1], "NATIONAL CHARACTER is not supported");
YYERROR();
}
			| NATIONAL CHAR_P opt_varying
										{
// C:  $$ = $3 ? "varchar": "bpchar";
yyerror(&yyflocs[(1) - 1], "NATIONAL CHAR is not supported");
YYERROR();
}
			| NCHAR opt_varying
										{
// C:  $$ = $2 ? "varchar": "bpchar";
yyerror(&yyflocs[(1) - 1], "NCHAR is not supported");
YYERROR();
}
		;

opt_varying:
			VARYING									{
// C:  $$ = true;
$$ = true;
}
			| /*EMPTY*/								{
// C:  $$ = false;
$$ = false;
}
		;

/*
 * SQL date/time types
 */
ConstDatetime:
			TIMESTAMP '(' Iconst ')' opt_timezone
				{

// C: 					if ($5)
// C: 						$$ = SystemTypeName("timestamptz");
// C: 					else
// C: 						$$ = SystemTypeName("timestamp");
// C: 					$$->typmods = list_make1(makeIntConst($3, @3));
// C: 					$$->location = @1;
let tz: bool = $5;
let value: i64 = $3;
let name = if tz { "timestamptz" } else { "timestamp" };
let mut t = Box::new(ast::system_type_name(name, @1.first as i32));
t.typmods = vec![ast::make_int_const(value, @3.first as i32)];
$$ = t;
}
			| TIMESTAMP opt_timezone
				{

// C: 					if ($2)
// C: 						$$ = SystemTypeName("timestamptz");
// C: 					else
// C: 						$$ = SystemTypeName("timestamp");
// C: 					$$->location = @1;
let tz: bool = $2;
let name = if tz { "timestamptz" } else { "timestamp" };
$$ = Box::new(ast::system_type_name(name, @1.first as i32));
}
			| TIME '(' Iconst ')' opt_timezone
				{

// C: 					if ($5)
// C: 						$$ = SystemTypeName("timetz");
// C: 					else
// C: 						$$ = SystemTypeName("time");
// C: 					$$->typmods = list_make1(makeIntConst($3, @3));
// C: 					$$->location = @1;
let tz: bool = $5;
let value: i64 = $3;
let name = if tz { "timetz" } else { "time" };
let mut t = Box::new(ast::system_type_name(name, @1.first as i32));
t.typmods = vec![ast::make_int_const(value, @3.first as i32)];
$$ = t;
}
			| TIME opt_timezone
				{

// C: 					if ($2)
// C: 						$$ = SystemTypeName("timetz");
// C: 					else
// C: 						$$ = SystemTypeName("time");
// C: 					$$->location = @1;
let tz: bool = $2;
let name = if tz { "timetz" } else { "time" };
$$ = Box::new(ast::system_type_name(name, @1.first as i32));
}
		;

ConstInterval:
			INTERVAL
				{

// C: 					$$ = SystemTypeName("interval");
// C: 					$$->location = @1;
$$ = Box::new(ast::system_type_name("interval", @1.first as i32));
}
		;

opt_timezone:
			WITH_LA TIME ZONE						{
// C:  $$ = true;
$$ = true;
}
			| WITHOUT_LA TIME ZONE					{
// C:  $$ = false;
$$ = false;
}
			| /*EMPTY*/								{
// C:  $$ = false;
$$ = false;
}
		;

opt_interval:
			YEAR_P
				{
// C:  $$ = list_make1(makeIntConst(INTERVAL_MASK(YEAR), @1));
// 字段限定（YEAR/MONTH/DAY/HOUR/MINUTE/SECOND）未建模：显式拒绝。
yyerror(&yyflocs[(1) - 1], "INTERVAL field qualifiers are not supported");
YYERROR();
$$ = Vec::new();
}
			| MONTH_P
				{
// C:  $$ = list_make1(makeIntConst(INTERVAL_MASK(MONTH), @1));
// 字段限定（YEAR/MONTH/DAY/HOUR/MINUTE/SECOND）未建模：显式拒绝。
yyerror(&yyflocs[(1) - 1], "INTERVAL field qualifiers are not supported");
YYERROR();
$$ = Vec::new();
}
			| DAY_P
				{
// C:  $$ = list_make1(makeIntConst(INTERVAL_MASK(DAY), @1));
// 字段限定（YEAR/MONTH/DAY/HOUR/MINUTE/SECOND）未建模：显式拒绝。
yyerror(&yyflocs[(1) - 1], "INTERVAL field qualifiers are not supported");
YYERROR();
$$ = Vec::new();
}
			| HOUR_P
				{
// C:  $$ = list_make1(makeIntConst(INTERVAL_MASK(HOUR), @1));
// 字段限定（YEAR/MONTH/DAY/HOUR/MINUTE/SECOND）未建模：显式拒绝。
yyerror(&yyflocs[(1) - 1], "INTERVAL field qualifiers are not supported");
YYERROR();
$$ = Vec::new();
}
			| MINUTE_P
				{
// C:  $$ = list_make1(makeIntConst(INTERVAL_MASK(MINUTE), @1));
// 字段限定（YEAR/MONTH/DAY/HOUR/MINUTE/SECOND）未建模：显式拒绝。
yyerror(&yyflocs[(1) - 1], "INTERVAL field qualifiers are not supported");
YYERROR();
$$ = Vec::new();
}
			| interval_second
				{
// C:  $$ = $1;
// 字段限定（YEAR/MONTH/DAY/HOUR/MINUTE/SECOND）未建模：显式拒绝。
yyerror(&yyflocs[(1) - 1], "INTERVAL field qualifiers are not supported");
YYERROR();
$$ = Vec::new();
}
			| YEAR_P TO MONTH_P
				{

// C: 					$$ = list_make1(makeIntConst(INTERVAL_MASK(YEAR) |
// C: 												 INTERVAL_MASK(MONTH), @1));

// 字段限定（YEAR/MONTH/DAY/HOUR/MINUTE/SECOND）未建模：显式拒绝。
yyerror(&yyflocs[(1) - 1], "INTERVAL field qualifiers are not supported");
YYERROR();
$$ = Vec::new();
}
			| DAY_P TO HOUR_P
				{

// C: 					$$ = list_make1(makeIntConst(INTERVAL_MASK(DAY) |
// C: 												 INTERVAL_MASK(HOUR), @1));

// 字段限定（YEAR/MONTH/DAY/HOUR/MINUTE/SECOND）未建模：显式拒绝。
yyerror(&yyflocs[(1) - 1], "INTERVAL field qualifiers are not supported");
YYERROR();
$$ = Vec::new();
}
			| DAY_P TO MINUTE_P
				{

// C: 					$$ = list_make1(makeIntConst(INTERVAL_MASK(DAY) |
// C: 												 INTERVAL_MASK(HOUR) |
// C: 												 INTERVAL_MASK(MINUTE), @1));

// 字段限定（YEAR/MONTH/DAY/HOUR/MINUTE/SECOND）未建模：显式拒绝。
yyerror(&yyflocs[(1) - 1], "INTERVAL field qualifiers are not supported");
YYERROR();
$$ = Vec::new();
}
			| DAY_P TO interval_second
				{

// C: 					$$ = $3;
// C: 					linitial($$) = makeIntConst(INTERVAL_MASK(DAY) |
// C: 												INTERVAL_MASK(HOUR) |
// C: 												INTERVAL_MASK(MINUTE) |
// C: 												INTERVAL_MASK(SECOND), @1);

// 字段限定（YEAR/MONTH/DAY/HOUR/MINUTE/SECOND）未建模：显式拒绝。
yyerror(&yyflocs[(1) - 1], "INTERVAL field qualifiers are not supported");
YYERROR();
$$ = Vec::new();
}
			| HOUR_P TO MINUTE_P
				{

// C: 					$$ = list_make1(makeIntConst(INTERVAL_MASK(HOUR) |
// C: 												 INTERVAL_MASK(MINUTE), @1));

// 字段限定（YEAR/MONTH/DAY/HOUR/MINUTE/SECOND）未建模：显式拒绝。
yyerror(&yyflocs[(1) - 1], "INTERVAL field qualifiers are not supported");
YYERROR();
$$ = Vec::new();
}
			| HOUR_P TO interval_second
				{

// C: 					$$ = $3;
// C: 					linitial($$) = makeIntConst(INTERVAL_MASK(HOUR) |
// C: 												INTERVAL_MASK(MINUTE) |
// C: 												INTERVAL_MASK(SECOND), @1);

// 字段限定（YEAR/MONTH/DAY/HOUR/MINUTE/SECOND）未建模：显式拒绝。
yyerror(&yyflocs[(1) - 1], "INTERVAL field qualifiers are not supported");
YYERROR();
$$ = Vec::new();
}
			| MINUTE_P TO interval_second
				{

// C: 					$$ = $3;
// C: 					linitial($$) = makeIntConst(INTERVAL_MASK(MINUTE) |
// C: 												INTERVAL_MASK(SECOND), @1);

// 字段限定（YEAR/MONTH/DAY/HOUR/MINUTE/SECOND）未建模：显式拒绝。
yyerror(&yyflocs[(1) - 1], "INTERVAL field qualifiers are not supported");
YYERROR();
$$ = Vec::new();
}
			| /*EMPTY*/
				{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

interval_second:
			SECOND_P
				{

// C: 					$$ = list_make1(makeIntConst(INTERVAL_MASK(SECOND), @1));

// 秒精度限定未建模：显式拒绝。
yyerror(&yyflocs[(1) - 1], "INTERVAL field qualifiers are not supported");
YYERROR();
$$ = Vec::new();
}
			| SECOND_P '(' Iconst ')'
				{

// C: 					$$ = list_make2(makeIntConst(INTERVAL_MASK(SECOND), @1),
// C: 									makeIntConst($3, @3));

// 秒精度限定未建模：显式拒绝。
yyerror(&yyflocs[(1) - 1], "INTERVAL field qualifiers are not supported");
YYERROR();
$$ = Vec::new();
}
		;


/*****************************************************************************
 *
 *	expression grammar
 *
 *****************************************************************************/

/*
 * General expressions
 * This is the heart of the expression syntax.
 *
 * We have two expression types: a_expr is the unrestricted kind, and
 * b_expr is a subset that must be used in some places to avoid shift/reduce
 * conflicts.  For example, we can't do BETWEEN as "BETWEEN a_expr AND a_expr"
 * because that use of AND conflicts with AND as a boolean operator.  So,
 * b_expr is used in BETWEEN and we remove boolean keywords from b_expr.
 *
 * Note that '(' a_expr ')' is a b_expr, so an unrestricted expression can
 * always be used by surrounding it with parens.
 *
 * c_expr is all the productions that are common to a_expr and b_expr;
 * it's factored out just to eliminate redundant coding.
 *
 * Be careful of productions involving more than one terminal token.
 * By default, bison will assign such productions the precedence of their
 * last terminal, but in nearly all cases you want it to be the precedence
 * of the first terminal instead; otherwise you will not get the behavior
 * you expect!  So we use %prec annotations freely to set precedences.
 */
a_expr:		c_expr									{
// C:  $$ = $1;
$$ = $1;
}
			| a_expr TYPECAST Typename
					{
// C:  $$ = makeTypeCast($1, $3, @2);
let arg: ast::Node = $1;
let ty: ast::TypeName = *$3;
$$ = ast::make_type_cast(arg, ty, @2.first as i32);
}
			| a_expr COLLATE any_name
				{

// C: 					CollateClause *n = makeNode(CollateClause);

// C: 					n->arg = $1;
// C: 					n->collname = $3;
// C: 					n->location = @2;
// C: 					$$ = (Node *) n;

let arg: ast::Node = $1;
let collname: Vec<ast::Node> = $3;
let mut n = ast::CollateClause::default();
n.arg = Box::new(arg);
n.collname = collname;
n.location = @2.first as i32;
$$ = ast::Node::CollateClause(Box::new(n));
}
			| a_expr AT TIME ZONE a_expr			%prec AT
				{

// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("timezone"),
// C: 											   list_make2($5, $1),
// C: 											   COERCE_SQL_SYNTAX,
// C: 											   @2);

let zone: ast::Node = $5;
let expr: ast::Node = $1;
// makeFuncCall(SystemFuncName("timezone"), [zone, expr], COERCE_SQL_SYNTAX, @2)。
let call = ast::make_func_call(
    ast::system_func_name("timezone"),
    vec![zone, expr],
    ast::CoercionForm::SqlSyntax,
    @2.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
		/*
		 * These operators must be called out explicitly in order to make use
		 * of bison's automatic operator-precedence handling.  All other
		 * operator names are handled by the generic productions using "Op",
		 * below; and all those operators will have the same precedence.
		 *
		 * If you add more explicitly-known operators, be sure to add them
		 * also to b_expr and to the MathOp list below.
		 */
			| '+' a_expr					%prec UMINUS
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "+", NULL, $2, @1);
let operand: ast::Node = $2;
$$ = ast::make_simple_a_expr(
    ast::AExprKind::Op, "+", ast::Node::Empty, operand, @1.first as i32);
}
			| '-' a_expr					%prec UMINUS
				{
// C:  $$ = doNegate($2, @1);
let operand: ast::Node = $2;
$$ = ast::do_negate(operand, @1.first as i32);
}
			| a_expr '+' a_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "+", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, "+", l, r, @2.first as i32);
}
			| a_expr '-' a_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "-", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, "-", l, r, @2.first as i32);
}
			| a_expr '*' a_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "*", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, "*", l, r, @2.first as i32);
}
			| a_expr '/' a_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "/", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, "/", l, r, @2.first as i32);
}
			| a_expr '%' a_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "%", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, "%", l, r, @2.first as i32);
}
			| a_expr '^' a_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "^", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, "^", l, r, @2.first as i32);
}
			| a_expr '<' a_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "<", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
let mut e = ast::AExpr::default();
e.kind = ast::AExprKind::Op;
e.name = vec![ast::Node::String("<".to_string())];
e.lexpr = Box::new(l);
e.rexpr = Box::new(r);
e.location = @2.first as i32;
$$ = ast::Node::AExpr(e);
}
			| a_expr '>' a_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, ">", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
let mut e = ast::AExpr::default();
e.kind = ast::AExprKind::Op;
e.name = vec![ast::Node::String(">".to_string())];
e.lexpr = Box::new(l);
e.rexpr = Box::new(r);
e.location = @2.first as i32;
$$ = ast::Node::AExpr(e);
}
			| a_expr '=' a_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "=", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
let mut e = ast::AExpr::default();
e.kind = ast::AExprKind::Op;
e.name = vec![ast::Node::String("=".to_string())];
e.lexpr = Box::new(l);
e.rexpr = Box::new(r);
e.location = @2.first as i32;
$$ = ast::Node::AExpr(e);
}
			| a_expr LESS_EQUALS a_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "<=", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
let mut e = ast::AExpr::default();
e.kind = ast::AExprKind::Op;
e.name = vec![ast::Node::String("<=".to_string())];
e.lexpr = Box::new(l);
e.rexpr = Box::new(r);
e.location = @2.first as i32;
$$ = ast::Node::AExpr(e);
}
			| a_expr GREATER_EQUALS a_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, ">=", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
let mut e = ast::AExpr::default();
e.kind = ast::AExprKind::Op;
e.name = vec![ast::Node::String(">=".to_string())];
e.lexpr = Box::new(l);
e.rexpr = Box::new(r);
e.location = @2.first as i32;
$$ = ast::Node::AExpr(e);
}
			| a_expr NOT_EQUALS a_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "<>", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
let mut e = ast::AExpr::default();
e.kind = ast::AExprKind::Op;
e.name = vec![ast::Node::String("<>".to_string())];
e.lexpr = Box::new(l);
e.rexpr = Box::new(r);
e.location = @2.first as i32;
$$ = ast::Node::AExpr(e);
}

			| a_expr qual_Op a_expr				%prec Op
				{
// C:  $$ = (Node *) makeA_Expr(AEXPR_OP, $2, $1, $3, @2);
// 第二十二片起直译：限定运算符（OPERATOR (schema.op) / 自定义拼写）。
let l: ast::Node = $1;
let r: ast::Node = $3;
let name: Vec<ast::Node> = $2;
$$ = ast::make_a_expr(ast::AExprKind::Op, name, l, r, @2.first as i32);
}
			| qual_Op a_expr					%prec Op
				{
// C:  $$ = (Node *) makeA_Expr(AEXPR_OP, $1, NULL, $2, @1);
// 第二十二片起直译：限定前缀运算符。
let r: ast::Node = $2;
let name: Vec<ast::Node> = $1;
$$ = ast::make_a_expr(ast::AExprKind::Op, name, ast::Node::Empty, r, @1.first as i32);
}

			| a_expr AND a_expr
				{
// C:  $$ = makeAndExpr($1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_and_expr(l, r, @2.first as i32);
}
			| a_expr OR a_expr
				{
// C:  $$ = makeOrExpr($1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_or_expr(l, r, @2.first as i32);
}
			| NOT a_expr
				{
// C:  $$ = makeNotExpr($2, @1);
let e: ast::Node = $2;
$$ = ast::make_not_expr(e, @1.first as i32);
}
			| NOT_LA a_expr						%prec NOT
				{
// C:  $$ = makeNotExpr($2, @1);
let e: ast::Node = $2;
$$ = ast::make_not_expr(e, @1.first as i32);
}

			| a_expr LIKE a_expr
				{

// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_LIKE, "~~",
// C: 												   $1, $3, @2);

let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Like, "~~", l, r, @2.first as i32);
}
			| a_expr LIKE a_expr ESCAPE a_expr					%prec LIKE
				{

// C: 					FuncCall   *n = makeFuncCall(SystemFuncName("like_escape"),
// C: 												 list_make2($3, $5),
// C: 												 COERCE_EXPLICIT_CALL,
// C: 												 @2);
// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_LIKE, "~~",
// C: 												   $1, (Node *) n, @2);

let l: ast::Node = $1;
let pat: ast::Node = $3;
let esc: ast::Node = $5;
let call = ast::make_func_call(
    ast::system_func_name("like_escape"),
    vec![pat, esc],
    ast::CoercionForm::ExplicitCall,
    @2.first as i32,
);
$$ = ast::make_simple_a_expr(
    ast::AExprKind::Like, "~~", l, ast::Node::FuncCall(call), @2.first as i32);
}
			| a_expr NOT_LA LIKE a_expr							%prec NOT_LA
				{

// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_LIKE, "!~~",
// C: 												   $1, $4, @2);

let l: ast::Node = $1;
let r: ast::Node = $4;
$$ = ast::make_simple_a_expr(ast::AExprKind::Like, "!~~", l, r, @2.first as i32);
}
			| a_expr NOT_LA LIKE a_expr ESCAPE a_expr			%prec NOT_LA
				{

// C: 					FuncCall   *n = makeFuncCall(SystemFuncName("like_escape"),
// C: 												 list_make2($4, $6),
// C: 												 COERCE_EXPLICIT_CALL,
// C: 												 @2);
// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_LIKE, "!~~",
// C: 												   $1, (Node *) n, @2);

let l: ast::Node = $1;
let pat: ast::Node = $4;
let esc: ast::Node = $6;
let call = ast::make_func_call(
    ast::system_func_name("like_escape"),
    vec![pat, esc],
    ast::CoercionForm::ExplicitCall,
    @2.first as i32,
);
$$ = ast::make_simple_a_expr(
    ast::AExprKind::Like, "!~~", l, ast::Node::FuncCall(call), @2.first as i32);
}
			| a_expr ILIKE a_expr
				{

// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_ILIKE, "~~*",
// C: 												   $1, $3, @2);

let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::ILike, "~~*", l, r, @2.first as i32);
}
			| a_expr ILIKE a_expr ESCAPE a_expr					%prec ILIKE
				{

// C: 					FuncCall   *n = makeFuncCall(SystemFuncName("like_escape"),
// C: 												 list_make2($3, $5),
// C: 												 COERCE_EXPLICIT_CALL,
// C: 												 @2);
// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_ILIKE, "~~*",
// C: 												   $1, (Node *) n, @2);

let l: ast::Node = $1;
let pat: ast::Node = $3;
let esc: ast::Node = $5;
let call = ast::make_func_call(
    ast::system_func_name("like_escape"),
    vec![pat, esc],
    ast::CoercionForm::ExplicitCall,
    @2.first as i32,
);
$$ = ast::make_simple_a_expr(
    ast::AExprKind::ILike, "~~*", l, ast::Node::FuncCall(call), @2.first as i32);
}
			| a_expr NOT_LA ILIKE a_expr						%prec NOT_LA
				{

// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_ILIKE, "!~~*",
// C: 												   $1, $4, @2);

let l: ast::Node = $1;
let r: ast::Node = $4;
$$ = ast::make_simple_a_expr(ast::AExprKind::ILike, "!~~*", l, r, @2.first as i32);
}
			| a_expr NOT_LA ILIKE a_expr ESCAPE a_expr			%prec NOT_LA
				{

// C: 					FuncCall   *n = makeFuncCall(SystemFuncName("like_escape"),
// C: 												 list_make2($4, $6),
// C: 												 COERCE_EXPLICIT_CALL,
// C: 												 @2);
// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_ILIKE, "!~~*",
// C: 												   $1, (Node *) n, @2);

let l: ast::Node = $1;
let pat: ast::Node = $4;
let esc: ast::Node = $6;
let call = ast::make_func_call(
    ast::system_func_name("like_escape"),
    vec![pat, esc],
    ast::CoercionForm::ExplicitCall,
    @2.first as i32,
);
$$ = ast::make_simple_a_expr(
    ast::AExprKind::ILike, "!~~*", l, ast::Node::FuncCall(call), @2.first as i32);
}

			| a_expr SIMILAR TO a_expr							%prec SIMILAR
				{

// C: 					FuncCall   *n = makeFuncCall(SystemFuncName("similar_to_escape"),
// C: 												 list_make1($4),
// C: 												 COERCE_EXPLICIT_CALL,
// C: 												 @2);
// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_SIMILAR, "~",
// C: 												   $1, (Node *) n, @2);

let l: ast::Node = $1;
let pat: ast::Node = $4;
let call = ast::make_func_call(
    ast::system_func_name("similar_to_escape"),
    vec![pat],
    ast::CoercionForm::ExplicitCall,
    @2.first as i32,
);
$$ = ast::make_simple_a_expr(
    ast::AExprKind::Similar, "~", l, ast::Node::FuncCall(call), @2.first as i32);
}
			| a_expr SIMILAR TO a_expr ESCAPE a_expr			%prec SIMILAR
				{

// C: 					FuncCall   *n = makeFuncCall(SystemFuncName("similar_to_escape"),
// C: 												 list_make2($4, $6),
// C: 												 COERCE_EXPLICIT_CALL,
// C: 												 @2);
// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_SIMILAR, "~",
// C: 												   $1, (Node *) n, @2);

let l: ast::Node = $1;
let pat: ast::Node = $4;
let esc: ast::Node = $6;
let call = ast::make_func_call(
    ast::system_func_name("similar_to_escape"),
    vec![pat, esc],
    ast::CoercionForm::ExplicitCall,
    @2.first as i32,
);
$$ = ast::make_simple_a_expr(
    ast::AExprKind::Similar, "~", l, ast::Node::FuncCall(call), @2.first as i32);
}
			| a_expr NOT_LA SIMILAR TO a_expr					%prec NOT_LA
				{

// C: 					FuncCall   *n = makeFuncCall(SystemFuncName("similar_to_escape"),
// C: 												 list_make1($5),
// C: 												 COERCE_EXPLICIT_CALL,
// C: 												 @2);
// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_SIMILAR, "!~",
// C: 												   $1, (Node *) n, @2);

let l: ast::Node = $1;
let pat: ast::Node = $5;
let call = ast::make_func_call(
    ast::system_func_name("similar_to_escape"),
    vec![pat],
    ast::CoercionForm::ExplicitCall,
    @2.first as i32,
);
$$ = ast::make_simple_a_expr(
    ast::AExprKind::Similar, "!~", l, ast::Node::FuncCall(call), @2.first as i32);
}
			| a_expr NOT_LA SIMILAR TO a_expr ESCAPE a_expr		%prec NOT_LA
				{

// C: 					FuncCall   *n = makeFuncCall(SystemFuncName("similar_to_escape"),
// C: 												 list_make2($5, $7),
// C: 												 COERCE_EXPLICIT_CALL,
// C: 												 @2);
// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_SIMILAR, "!~",
// C: 												   $1, (Node *) n, @2);

let l: ast::Node = $1;
let pat: ast::Node = $5;
let esc: ast::Node = $7;
let call = ast::make_func_call(
    ast::system_func_name("similar_to_escape"),
    vec![pat, esc],
    ast::CoercionForm::ExplicitCall,
    @2.first as i32,
);
$$ = ast::make_simple_a_expr(
    ast::AExprKind::Similar, "!~", l, ast::Node::FuncCall(call), @2.first as i32);
}

			/* NullTest clause
			 * Define SQL-style Null test clause.
			 * Allow two forms described in the standard:
			 *	a IS NULL
			 *	a IS NOT NULL
			 * Allow two SQL extensions
			 *	a ISNULL
			 *	a NOTNULL
			 */
			| a_expr IS NULL_P							%prec IS
				{

// C: 					NullTest   *n = makeNode(NullTest);

// C: 					n->arg = (Expr *) $1;
// C: 					n->nulltesttype = IS_NULL;
// C: 					n->location = @2;
// C: 					$$ = (Node *) n;

let arg: ast::Node = $1;
let mut n = ast::NullTest::default();
n.arg = Box::new(arg);
n.nulltesttype = ast::NullTestType::IsNull;
n.location = @2.first as i32;
$$ = ast::Node::NullTest(n);
}
			| a_expr ISNULL
				{

// C: 					NullTest   *n = makeNode(NullTest);

// C: 					n->arg = (Expr *) $1;
// C: 					n->nulltesttype = IS_NULL;
// C: 					n->location = @2;
// C: 					$$ = (Node *) n;

let arg: ast::Node = $1;
let mut n = ast::NullTest::default();
n.arg = Box::new(arg);
n.nulltesttype = ast::NullTestType::IsNull;
n.location = @2.first as i32;
$$ = ast::Node::NullTest(n);
}
			| a_expr IS NOT NULL_P						%prec IS
				{

// C: 					NullTest   *n = makeNode(NullTest);

// C: 					n->arg = (Expr *) $1;
// C: 					n->nulltesttype = IS_NOT_NULL;
// C: 					n->location = @2;
// C: 					$$ = (Node *) n;

let arg: ast::Node = $1;
let mut n = ast::NullTest::default();
n.arg = Box::new(arg);
n.nulltesttype = ast::NullTestType::IsNotNull;
n.location = @2.first as i32;
$$ = ast::Node::NullTest(n);
}
			| a_expr NOTNULL
				{

// C: 					NullTest   *n = makeNode(NullTest);

// C: 					n->arg = (Expr *) $1;
// C: 					n->nulltesttype = IS_NOT_NULL;
// C: 					n->location = @2;
// C: 					$$ = (Node *) n;

let arg: ast::Node = $1;
let mut n = ast::NullTest::default();
n.arg = Box::new(arg);
n.nulltesttype = ast::NullTestType::IsNotNull;
n.location = @2.first as i32;
$$ = ast::Node::NullTest(n);
}
			| row OVERLAPS row
				{

// C: 					if (list_length($1) != 2)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_SYNTAX_ERROR),
// C: 								 errmsg("wrong number of parameters on left side of OVERLAPS expression"),
// C: 								 parser_errposition(@1)));
// C: 					if (list_length($3) != 2)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_SYNTAX_ERROR),
// C: 								 errmsg("wrong number of parameters on right side of OVERLAPS expression"),
// C: 								 parser_errposition(@3)));
// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("overlaps"),
// C: 											   list_concat($1, $3),
// C: 											   COERCE_SQL_SYNTAX,
// C: 											   @2);

  // 未翻译的 a_expr 形式：显式拒绝（上游 C 动作未直译，不能静默用默认值）。
  yyerror(&yyflocs[(1) - 1], "a_expr form is not supported");
  YYERROR();
}
			| a_expr IS TRUE_P							%prec IS
				{

// C: 					BooleanTest *b = makeNode(BooleanTest);

// C: 					b->arg = (Expr *) $1;
// C: 					b->booltesttype = IS_TRUE;
// C: 					b->location = @2;
// C: 					$$ = (Node *) b;

let arg: ast::Node = $1;
let mut b = ast::BooleanTest::default();
b.arg = Box::new(arg);
b.booltesttype = ast::BoolTestType::IsTrue;
b.location = @2.first as i32;
$$ = ast::Node::BooleanTest(Box::new(b));
}
			| a_expr IS NOT TRUE_P						%prec IS
				{

// C: 					BooleanTest *b = makeNode(BooleanTest);

// C: 					b->arg = (Expr *) $1;
// C: 					b->booltesttype = IS_NOT_TRUE;
// C: 					b->location = @2;
// C: 					$$ = (Node *) b;

let arg: ast::Node = $1;
let mut b = ast::BooleanTest::default();
b.arg = Box::new(arg);
b.booltesttype = ast::BoolTestType::IsNotTrue;
b.location = @2.first as i32;
$$ = ast::Node::BooleanTest(Box::new(b));
}
			| a_expr IS FALSE_P							%prec IS
				{

// C: 					BooleanTest *b = makeNode(BooleanTest);

// C: 					b->arg = (Expr *) $1;
// C: 					b->booltesttype = IS_FALSE;
// C: 					b->location = @2;
// C: 					$$ = (Node *) b;

let arg: ast::Node = $1;
let mut b = ast::BooleanTest::default();
b.arg = Box::new(arg);
b.booltesttype = ast::BoolTestType::IsFalse;
b.location = @2.first as i32;
$$ = ast::Node::BooleanTest(Box::new(b));
}
			| a_expr IS NOT FALSE_P						%prec IS
				{

// C: 					BooleanTest *b = makeNode(BooleanTest);

// C: 					b->arg = (Expr *) $1;
// C: 					b->booltesttype = IS_NOT_FALSE;
// C: 					b->location = @2;
// C: 					$$ = (Node *) b;

let arg: ast::Node = $1;
let mut b = ast::BooleanTest::default();
b.arg = Box::new(arg);
b.booltesttype = ast::BoolTestType::IsNotFalse;
b.location = @2.first as i32;
$$ = ast::Node::BooleanTest(Box::new(b));
}
			| a_expr IS UNKNOWN							%prec IS
				{

// C: 					BooleanTest *b = makeNode(BooleanTest);

// C: 					b->arg = (Expr *) $1;
// C: 					b->booltesttype = IS_UNKNOWN;
// C: 					b->location = @2;
// C: 					$$ = (Node *) b;

let arg: ast::Node = $1;
let mut b = ast::BooleanTest::default();
b.arg = Box::new(arg);
b.booltesttype = ast::BoolTestType::IsUnknown;
b.location = @2.first as i32;
$$ = ast::Node::BooleanTest(Box::new(b));
}
			| a_expr IS NOT UNKNOWN						%prec IS
				{

// C: 					BooleanTest *b = makeNode(BooleanTest);

// C: 					b->arg = (Expr *) $1;
// C: 					b->booltesttype = IS_NOT_UNKNOWN;
// C: 					b->location = @2;
// C: 					$$ = (Node *) b;

let arg: ast::Node = $1;
let mut b = ast::BooleanTest::default();
b.arg = Box::new(arg);
b.booltesttype = ast::BoolTestType::IsNotUnknown;
b.location = @2.first as i32;
$$ = ast::Node::BooleanTest(Box::new(b));
}
			| a_expr IS DISTINCT FROM a_expr			%prec IS
				{

// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_DISTINCT, "=", $1, $5, @2);

let l: ast::Node = $1;
let r: ast::Node = $5;
$$ = ast::make_simple_a_expr(ast::AExprKind::Distinct, "=", l, r, @2.first as i32);
}
			| a_expr IS NOT DISTINCT FROM a_expr		%prec IS
				{

// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_NOT_DISTINCT, "=", $1, $6, @2);

let l: ast::Node = $1;
let r: ast::Node = $6;
$$ = ast::make_simple_a_expr(ast::AExprKind::NotDistinct, "=", l, r, @2.first as i32);
}
			| a_expr BETWEEN opt_asymmetric b_expr AND a_expr		%prec BETWEEN
				{

// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_BETWEEN,
// C: 												   "BETWEEN",
// C: 												   $1,
// C: 												   (Node *) list_make2($4, $6),
// C: 												   @2);

let l: ast::Node = $1;
let low: ast::Node = $4;
let high: ast::Node = $6;
$$ = ast::make_simple_a_expr(
    ast::AExprKind::Between,
    "BETWEEN",
    l,
    ast::Node::List(vec![low, high]),
    @2.first as i32,
);
}
			| a_expr NOT_LA BETWEEN opt_asymmetric b_expr AND a_expr %prec NOT_LA
				{

// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_NOT_BETWEEN,
// C: 												   "NOT BETWEEN",
// C: 												   $1,
// C: 												   (Node *) list_make2($5, $7),
// C: 												   @2);

let l: ast::Node = $1;
let low: ast::Node = $5;
let high: ast::Node = $7;
$$ = ast::make_simple_a_expr(
    ast::AExprKind::NotBetween,
    "NOT BETWEEN",
    l,
    ast::Node::List(vec![low, high]),
    @2.first as i32,
);
}
			| a_expr BETWEEN SYMMETRIC b_expr AND a_expr			%prec BETWEEN
				{

// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_BETWEEN_SYM,
// C: 												   "BETWEEN SYMMETRIC",
// C: 												   $1,
// C: 												   (Node *) list_make2($4, $6),
// C: 												   @2);

let l: ast::Node = $1;
let low: ast::Node = $4;
let high: ast::Node = $6;
$$ = ast::make_simple_a_expr(
    ast::AExprKind::BetweenSym,
    "BETWEEN SYMMETRIC",
    l,
    ast::Node::List(vec![low, high]),
    @2.first as i32,
);
}
			| a_expr NOT_LA BETWEEN SYMMETRIC b_expr AND a_expr		%prec NOT_LA
				{

// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_NOT_BETWEEN_SYM,
// C: 												   "NOT BETWEEN SYMMETRIC",
// C: 												   $1,
// C: 												   (Node *) list_make2($5, $7),
// C: 												   @2);

let l: ast::Node = $1;
let low: ast::Node = $5;
let high: ast::Node = $7;
$$ = ast::make_simple_a_expr(
    ast::AExprKind::NotBetweenSym,
    "NOT BETWEEN SYMMETRIC",
    l,
    ast::Node::List(vec![low, high]),
    @2.first as i32,
);
}
			| a_expr IN_P in_expr
				{

// C: 					/* in_expr returns a SubLink or a list of a_exprs */
// C: 					if (IsA($3, SubLink))
// C: 					{
// C: 						/* generate foo = ANY (subquery) */
// C: 						SubLink	   *n = (SubLink *) $3;

// C: 						n->subLinkType = ANY_SUBLINK;
// C: 						n->subLinkId = 0;
// C: 						n->testexpr = $1;
// C: 						n->operName = NIL;		/* show it's IN not = ANY */
// C: 						n->location = @2;
// C: 						$$ = (Node *) n;
// C: 					}
// C: 					else
// C: 					{
// C: 						/* generate scalar IN expression */
// C: 						$$ = (Node *) makeSimpleA_Expr(AEXPR_IN, "=", $1, $3, @2);
// C: 					}

// in_expr 返回 SubLink（子查询）或表达式列表：
// - SubLink：生成 `foo = ANY (subquery)`（type=ANY、testexpr=左值、operName
//   NIL 表示 IN 而非 = ANY、location=@2 即 IN）。
// - 列表：生成标量 IN 的 A_Expr（`=`）。
let l: ast::Node = $1;
let mut rhs: ast::Node = $3;
if let ast::Node::SubLink(n) = &mut rhs {
    n.sub_link_type = ast::SubLinkType::Any;
    n.sub_link_id = 0;
    n.testexpr = Box::new(l);
    n.oper_name = Vec::new();
    n.location = yyflocs[(2) - 1].first as i32;
    $$ = rhs;
} else {
    $$ = ast::make_simple_a_expr(ast::AExprKind::In, "=", l, rhs, @2.first as i32);
}
}
			| a_expr NOT_LA IN_P in_expr						%prec NOT_LA
				{

// C: 					/* in_expr returns a SubLink or a list of a_exprs */
// C: 					if (IsA($4, SubLink))
// C: 					{
// C: 						/* generate NOT (foo = ANY (subquery)) */
// C: 						/* Make an = ANY node */
// C: 						SubLink	   *n = (SubLink *) $4;

// C: 						n->subLinkType = ANY_SUBLINK;
// C: 						n->subLinkId = 0;
// C: 						n->testexpr = $1;
// C: 						n->operName = NIL;		/* show it's IN not = ANY */
// C: 						n->location = @2;
// C: 						/* Stick a NOT on top; must have same parse location */
// C: 						$$ = makeNotExpr((Node *) n, @2);
// C: 					}
// C: 					else
// C: 					{
// C: 						/* generate scalar NOT IN expression */
// C: 						$$ = (Node *) makeSimpleA_Expr(AEXPR_IN, "<>", $1, $4, @2);
// C: 					}

// in_expr 返回 SubLink（子查询）或表达式列表：
// - SubLink：生成 `NOT (foo = ANY (subquery))`，location 仍取 @2（NOT），
//   与上游 `makeNotExpr((Node *) n, @2)` 同一位置。
// - 列表：生成标量 NOT IN 的 A_Expr（`<>`）。
let l: ast::Node = $1;
let mut rhs: ast::Node = $4;
if let ast::Node::SubLink(n) = &mut rhs {
    n.sub_link_type = ast::SubLinkType::Any;
    n.sub_link_id = 0;
    n.testexpr = Box::new(l);
    n.oper_name = Vec::new();
    n.location = yyflocs[(2) - 1].first as i32;
    $$ = ast::make_not_expr(rhs, @2.first as i32);
} else {
    $$ = ast::make_simple_a_expr(ast::AExprKind::In, "<>", l, rhs, @2.first as i32);
}
}
			| a_expr subquery_Op sub_type select_with_parens	%prec Op
				{

// C: 					SubLink	   *n = makeNode(SubLink);

// C: 					n->subLinkType = $3;
// C: 					n->subLinkId = 0;
// C: 					n->testexpr = $1;
// C: 					n->operName = $2;
// C: 					n->subselect = $4;
// C: 					n->location = @2;
// C: 					$$ = (Node *) n;

// 第十七片起直译：`<expr> <op> ANY|SOME|ALL (subquery)`（operName 携带
// 运算符名；`IN` 特例 operName=NIL 仍由 IN_P/in_expr 两条产生式处理）。
let testexpr: ast::Node = $1;
let oper_name: Vec<ast::Node> = $2;
let sub_link_type = ast::SubLinkType::from_code($3);
let subselect: ast::Node = $4;
let mut n = ast::SubLink::default();
n.sub_link_type = sub_link_type;
n.sub_link_id = 0;
n.testexpr = Box::new(testexpr);
n.oper_name = oper_name;
n.subselect = Box::new(subselect);
n.location = yyflocs[(2) - 1].first as i32;
$$ = ast::Node::SubLink(Box::new(n));
}
			| a_expr subquery_Op sub_type '(' a_expr ')'		%prec Op
				{

// C: 					if ($3 == ANY_SUBLINK)
// C: 						$$ = (Node *) makeA_Expr(AEXPR_OP_ANY, $2, $1, $5, @2);
// C: 					else
// C: 						$$ = (Node *) makeA_Expr(AEXPR_OP_ALL, $2, $1, $5, @2);

// 第十七片起直译：`= ANY (expr)` / `= ALL (expr)` 数组形态
// （A_Expr kind = OpAny/OpAll，运算符名取整个 subquery_Op 列表）。
let lexpr: ast::Node = $1;
let oper_name: Vec<ast::Node> = $2;
let kind = if $3 == ast::SubLinkType::Any.code() {
    ast::AExprKind::OpAny
} else {
    ast::AExprKind::OpAll
};
let rexpr: ast::Node = $5;
$$ = ast::make_a_expr(
    kind,
    oper_name,
    lexpr,
    rexpr,
    yyflocs[(2) - 1].first as i32,
);
}
			| UNIQUE opt_unique_null_treatment select_with_parens
				{

// C: 					/* Not sure how to get rid of the parentheses
// C: 					 * but there are lots of shift/reduce errors without them.
// C: 					 *
// C: 					 * Should be able to implement this by plopping the entire
// C: 					 * select into a node, then transforming the target expressions
// C: 					 * from whatever they are into count(*), and testing the
// C: 					 * entire result equal to one.
// C: 					 * But, will probably implement a separate node in the executor.
// C: 					 */
// C: 					ereport(ERROR,
// C: 							(errcode(ERRCODE_FEATURE_NOT_SUPPORTED),
// C: 							 errmsg("UNIQUE predicate is not yet implemented"),
// C: 							 parser_errposition(@1)));

  // 未翻译的 a_expr 形式：显式拒绝（上游 C 动作未直译，不能静默用默认值）。
  yyerror(&yyflocs[(1) - 1], "a_expr form is not supported");
  YYERROR();
}
			| a_expr IS DOCUMENT_P					%prec IS
				{

// C: 					$$ = makeXmlExpr(IS_DOCUMENT, NULL, NIL,
// C: 									 list_make1($1), @2);

// 第十八片放行：XmlExpr{IsDocument}（makeXmlExpr 等价构造）。
let arg: ast::Node = $1;
$$ = ast::Node::XmlExpr(Box::new(ast::XmlExpr {
    op: ast::XmlExprOp::IsDocument,
    name: None,
    named_args: Vec::new(),
    arg_names: Vec::new(),
    args: vec![arg],
    xmloption: ast::XmlOptionType::Document,
    location: @2.first as i32,
}));
}
			| a_expr IS NOT DOCUMENT_P				%prec IS
				{

// C: 					$$ = makeNotExpr(makeXmlExpr(IS_DOCUMENT, NULL, NIL,
// C: 												 list_make1($1), @2),
// C: 									 @2);

// 第十八片放行：NOT 包装与 XmlExpr 共用同一位置（@2 = IS），unparse
// 据此还原中缀 `IS NOT DOCUMENT`。
let arg: ast::Node = $1;
let xml = ast::Node::XmlExpr(Box::new(ast::XmlExpr {
    op: ast::XmlExprOp::IsDocument,
    name: None,
    named_args: Vec::new(),
    arg_names: Vec::new(),
    args: vec![arg],
    xmloption: ast::XmlOptionType::Document,
    location: @2.first as i32,
}));
$$ = ast::make_not_expr(xml, @2.first as i32);
}
			| a_expr IS NORMALIZED								%prec IS
				{

// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("is_normalized"),
// C: 											   list_make1($1),
// C: 											   COERCE_SQL_SYNTAX,
// C: 											   @2);

// 第十八片放行：pg_catalog.is_normalized（COERCE_SQL_SYNTAX，位置 @2）。
let arg: ast::Node = $1;
let call = ast::make_func_call(
    ast::system_func_name("is_normalized"),
    vec![arg],
    ast::CoercionForm::SqlSyntax,
    @2.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| a_expr IS unicode_normal_form NORMALIZED			%prec IS
				{

// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("is_normalized"),
// C: 											   list_make2($1, makeStringConst($3, @3)),
// C: 											   COERCE_SQL_SYNTAX,
// C: 											   @2);

// 第十八片放行：规范化形式是 A_Const 字符串常量（makeStringConst 镜像）。
let arg: ast::Node = $1;
let form: String = $3;
let mut c = ast::AConst::default();
c.sval = Some(form);
c.location = @3.first as i32;
let call = ast::make_func_call(
    ast::system_func_name("is_normalized"),
    vec![arg, ast::Node::AConst(c)],
    ast::CoercionForm::SqlSyntax,
    @2.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| a_expr IS NOT NORMALIZED							%prec IS
				{

// C: 					$$ = makeNotExpr((Node *) makeFuncCall(SystemFuncName("is_normalized"),
// C: 														   list_make1($1),
// C: 														   COERCE_SQL_SYNTAX,
// C: 														   @2),
// C: 									 @2);

// 第十八片放行：NOT 包装与 FuncCall 共用同一位置（@2 = IS）。
let arg: ast::Node = $1;
let call = ast::make_func_call(
    ast::system_func_name("is_normalized"),
    vec![arg],
    ast::CoercionForm::SqlSyntax,
    @2.first as i32,
);
$$ = ast::make_not_expr(ast::Node::FuncCall(call), @2.first as i32);
}
			| a_expr IS NOT unicode_normal_form NORMALIZED		%prec IS
				{

// C: 					$$ = makeNotExpr((Node *) makeFuncCall(SystemFuncName("is_normalized"),
// C: 														   list_make2($1, makeStringConst($4, @4)),
// C: 														   COERCE_SQL_SYNTAX,
// C: 														   @2),
// C: 									 @2);

// 第十八片放行：同上，形式常量记 @4。
let arg: ast::Node = $1;
let form: String = $4;
let mut c = ast::AConst::default();
c.sval = Some(form);
c.location = @4.first as i32;
let call = ast::make_func_call(
    ast::system_func_name("is_normalized"),
    vec![arg, ast::Node::AConst(c)],
    ast::CoercionForm::SqlSyntax,
    @2.first as i32,
);
$$ = ast::make_not_expr(ast::Node::FuncCall(call), @2.first as i32);
}
			| a_expr IS json_predicate_type_constraint
					json_key_uniqueness_constraint_opt		%prec IS
				{

// C: 					JsonFormat *format = makeJsonFormat(JS_FORMAT_DEFAULT, JS_ENC_DEFAULT, -1);

// C: 					$$ = makeJsonIsPredicate($1, format, $3, $4, @1);
// 第二十二片起直译：IS JSON 谓词（format 恒为缺省哨兵；位置 = 主语起点）。
let item_type: i64 = $3;
let unique: bool = $4;
$$ = crate::dialect::pg::actions::json_is_predicate(&mut yyframe, 1, ast::JsonValueType::from_code(item_type), unique, @1.first as i32);
}
			/*
			 * Required by SQL/JSON, but there are conflicts
			| a_expr
				FORMAT_LA JSON json_encoding_clause_opt
				IS  json_predicate_type_constraint
					json_key_uniqueness_constraint_opt		%prec IS
				{

// C: 					$3.location = @2;
// C: 					$$ = makeJsonIsPredicate($1, $3, $5, $6, @1);

}
			*/
			| a_expr IS NOT
					json_predicate_type_constraint
					json_key_uniqueness_constraint_opt		%prec IS
				{

// C: 					JsonFormat *format = makeJsonFormat(JS_FORMAT_DEFAULT, JS_ENC_DEFAULT, -1);

// C: 					$$ = makeNotExpr(makeJsonIsPredicate($1, format, $4, $5, @1), @1);
// 第二十二片起直译：IS NOT JSON（NOT 与谓词共用主语起点 @1，
// unparse 按同位置哨兵还原中缀 `IS NOT JSON`）。
let item_type: i64 = $4;
let unique: bool = $5;
let pred = crate::dialect::pg::actions::json_is_predicate(&mut yyframe, 1, ast::JsonValueType::from_code(item_type), unique, @1.first as i32);
$$ = ast::make_not_expr(pred, @1.first as i32);
}
			/*
			 * Required by SQL/JSON, but there are conflicts
			| a_expr
				FORMAT_LA JSON json_encoding_clause_opt
				IS NOT
					json_predicate_type_constraint
					json_key_uniqueness_constraint_opt		%prec IS
				{

// C: 					$3.location = @2;
// C: 					$$ = makeNotExpr(makeJsonIsPredicate($1, $3, $6, $7, @1), @1);

}
			*/
			| DEFAULT
				{

// C: 					/*
// C: 					 * The SQL spec only allows DEFAULT in "contextually typed
// C: 					 * expressions", but for us, it's easier to allow it in
// C: 					 * any a_expr and then throw error during parse analysis
// C: 					 * if it's in an inappropriate context.  This way also
// C: 					 * lets us say something smarter than "syntax error".
// C: 					 */
// C: 					SetToDefault *n = makeNode(SetToDefault);

// C: 					/* parse analysis will fill in the rest */
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;

  // 未翻译的 a_expr 形式：显式拒绝（上游 C 动作未直译，不能静默用默认值）。
  yyerror(&yyflocs[(1) - 1], "a_expr form is not supported");
  YYERROR();
}
		;

/*
 * Restricted expressions
 *
 * b_expr is a subset of the complete expression syntax defined by a_expr.
 *
 * Presently, AND, NOT, IS, and IN are the a_expr keywords that would
 * cause trouble in the places where b_expr is used.  For simplicity, we
 * just eliminate all the boolean-keyword-operator productions from b_expr.
 */
b_expr:		c_expr
				{
// C:  $$ = $1;
$$ = $1;
}
			| b_expr TYPECAST Typename
				{
// C:  $$ = makeTypeCast($1, $3, @2);
let arg: ast::Node = $1;
let ty: ast::TypeName = *$3;
$$ = ast::make_type_cast(arg, ty, @2.first as i32);
}
			| '+' b_expr					%prec UMINUS
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "+", NULL, $2, @1);
let operand: ast::Node = $2;
$$ = ast::make_simple_a_expr(
    ast::AExprKind::Op, "+", ast::Node::Empty, operand, @1.first as i32);
}
			| '-' b_expr					%prec UMINUS
				{
// C:  $$ = doNegate($2, @1);
let operand: ast::Node = $2;
$$ = ast::do_negate(operand, @1.first as i32);
}
			| b_expr '+' b_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "+", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, "+", l, r, @2.first as i32);
}
			| b_expr '-' b_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "-", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, "-", l, r, @2.first as i32);
}
			| b_expr '*' b_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "*", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, "*", l, r, @2.first as i32);
}
			| b_expr '/' b_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "/", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, "/", l, r, @2.first as i32);
}
			| b_expr '%' b_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "%", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, "%", l, r, @2.first as i32);
}
			| b_expr '^' b_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "^", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, "^", l, r, @2.first as i32);
}
			| b_expr '<' b_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "<", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, "<", l, r, @2.first as i32);
}
			| b_expr '>' b_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, ">", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, ">", l, r, @2.first as i32);
}
			| b_expr '=' b_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "=", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, "=", l, r, @2.first as i32);
}
			| b_expr LESS_EQUALS b_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "<=", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, "<=", l, r, @2.first as i32);
}
			| b_expr GREATER_EQUALS b_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, ">=", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, ">=", l, r, @2.first as i32);
}
			| b_expr NOT_EQUALS b_expr
				{
// C:  $$ = (Node *) makeSimpleA_Expr(AEXPR_OP, "<>", $1, $3, @2);
let l: ast::Node = $1;
let r: ast::Node = $3;
$$ = ast::make_simple_a_expr(ast::AExprKind::Op, "<>", l, r, @2.first as i32);
}
			| b_expr qual_Op b_expr				%prec Op
				{
// C:  $$ = (Node *) makeA_Expr(AEXPR_OP, $2, $1, $3, @2);
// 第二十二片起直译：限定运算符（CHECK/DEFAULT 上下文的 b_expr 侧）。
let l: ast::Node = $1;
let r: ast::Node = $3;
let name: Vec<ast::Node> = $2;
$$ = ast::make_a_expr(ast::AExprKind::Op, name, l, r, @2.first as i32);
}
			| qual_Op b_expr					%prec Op
				{
// C:  $$ = (Node *) makeA_Expr(AEXPR_OP, $1, NULL, $2, @1);
// 第二十二片起直译：限定前缀运算符（b_expr 侧）。
let r: ast::Node = $2;
let name: Vec<ast::Node> = $1;
$$ = ast::make_a_expr(ast::AExprKind::Op, name, ast::Node::Empty, r, @1.first as i32);
}
			| b_expr IS DISTINCT FROM b_expr		%prec IS
				{

// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_DISTINCT, "=", $1, $5, @2);

let l: ast::Node = $1;
let r: ast::Node = $5;
$$ = ast::make_simple_a_expr(ast::AExprKind::Distinct, "=", l, r, @2.first as i32);
}
			| b_expr IS NOT DISTINCT FROM b_expr	%prec IS
				{

// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_NOT_DISTINCT, "=", $1, $6, @2);

let l: ast::Node = $1;
let r: ast::Node = $6;
$$ = ast::make_simple_a_expr(ast::AExprKind::NotDistinct, "=", l, r, @2.first as i32);
}
			| b_expr IS DOCUMENT_P					%prec IS
				{

// C: 					$$ = makeXmlExpr(IS_DOCUMENT, NULL, NIL,
// C: 									 list_make1($1), @2);

// 第十八片放行：与 a_expr 形态同构（XmlExpr{IsDocument}，位置 @2）。
let arg: ast::Node = $1;
$$ = ast::Node::XmlExpr(Box::new(ast::XmlExpr {
    op: ast::XmlExprOp::IsDocument,
    name: None,
    named_args: Vec::new(),
    arg_names: Vec::new(),
    args: vec![arg],
    xmloption: ast::XmlOptionType::Document,
    location: @2.first as i32,
}));
}
			| b_expr IS NOT DOCUMENT_P				%prec IS
				{

// C: 					$$ = makeNotExpr(makeXmlExpr(IS_DOCUMENT, NULL, NIL,
// C: 												 list_make1($1), @2),
// C: 									 @2);

// 第十八片放行：NOT 外包同位置 BoolExpr（unparse 还原中缀书写）。
let arg: ast::Node = $1;
let xml = ast::Node::XmlExpr(Box::new(ast::XmlExpr {
    op: ast::XmlExprOp::IsDocument,
    name: None,
    named_args: Vec::new(),
    arg_names: Vec::new(),
    args: vec![arg],
    xmloption: ast::XmlOptionType::Document,
    location: @2.first as i32,
}));
$$ = ast::make_not_expr(xml, @2.first as i32);
}
		;

/*
 * Productions that can be used in both a_expr and b_expr.
 *
 * Note: productions that refer recursively to a_expr or b_expr mostly
 * cannot appear here.	However, it's OK to refer to a_exprs that occur
 * inside parentheses, such as function arguments; that cannot introduce
 * ambiguity to the b_expr syntax.
 */
c_expr:		columnref								{
// C:  $$ = $1;
$$ = $1;
}
			| AexprConst							{
// C:  $$ = $1;
$$ = $1;
}
			| PARAM opt_indirection
				{

// C: 					ParamRef   *p = makeNode(ParamRef);

// C: 					p->number = $1;
// C: 					p->location = @1;
// C: 					if ($2)
// C: 					{
// C: 						A_Indirection *n = makeNode(A_Indirection);

// C: 						n->arg = (Node *) p;
// C: 						n->indirection = check_indirection($2, yyscanner);
// C: 						$$ = (Node *) n;
// C: 					}
// C: 					else
// C: 						$$ = (Node *) p;

  // 未翻译的 c_expr 形式：显式拒绝（上游 C 动作未直译，不能静默用默认值）。
  yyerror(&yyflocs[(1) - 1], "c_expr form is not supported");
  YYERROR();
}
			| '(' a_expr ')' opt_indirection
				{

// C: 					if ($4)
// C: 					{
// C: 						A_Indirection *n = makeNode(A_Indirection);

// C: 						n->arg = $2;
// C: 						n->indirection = check_indirection($4, yyscanner);
// C: 						$$ = (Node *) n;
// C: 					}
// C: 					else
// C: 						$$ = $2;
// 第二十二片起直译：括号表达式带下标/字段选择（A_Indirection）。
let expr: ast::Node = $2;
let indirection: Vec<ast::Node> = $4;
match crate::dialect::pg::actions::expr_with_indirection(expr, indirection) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(4) - 1], msg);
        YYERROR();
    }
}
}
			| case_expr
				{
// C:  $$ = $1;
$$ = $1;
}
			| func_expr
				{
// C:  $$ = $1;
$$ = $1;
}
			| select_with_parens			%prec UMINUS
				{

// C: 					SubLink	   *n = makeNode(SubLink);

// C: 					n->subLinkType = EXPR_SUBLINK;
// C: 					n->subLinkId = 0;
// C: 					n->testexpr = NULL;
// C: 					n->operName = NIL;
// C: 					n->subselect = $1;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;

// 标量子查询：SubLink{EXPR_SUBLINK}，testexpr = NULL，operName = NIL，
// location = @1（`(` 的位置）。
let subselect: ast::Node = $1;
let mut n = ast::SubLink::default();
n.sub_link_type = ast::SubLinkType::Expr;
n.sub_link_id = 0;
n.testexpr = Box::new(ast::Node::Empty);
n.oper_name = Vec::new();
n.subselect = Box::new(subselect);
n.location = yyflocs[(1) - 1].first as i32;
$$ = ast::Node::SubLink(Box::new(n));
}
			| select_with_parens indirection
				{

// C: 					/*
// C: 					 * Because the select_with_parens nonterminal is designed
// C: 					 * to "eat" as many levels of parens as possible, the
// C: 					 * '(' a_expr ')' opt_indirection production above will
// C: 					 * fail to match a sub-SELECT with indirection decoration;
// C: 					 * the sub-SELECT won't be regarded as an a_expr as long
// C: 					 * as there are parens around it.  To support applying
// C: 					 * subscripting or field selection to a sub-SELECT result,
// C: 					 * we need this redundant-looking production.
// C: 					 */
// C: 					SubLink	   *n = makeNode(SubLink);
// C: 					A_Indirection *a = makeNode(A_Indirection);

// C: 					n->subLinkType = EXPR_SUBLINK;
// C: 					n->subLinkId = 0;
// C: 					n->testexpr = NULL;
// C: 					n->operName = NIL;
// C: 					n->subselect = $1;
// C: 					n->location = @1;
// C: 					a->arg = (Node *) n;
// C: 					a->indirection = check_indirection($2, yyscanner);
// C: 					$$ = (Node *) a;
// 第二十二片起直译：子查询结果带下标/字段选择（`(SELECT …)[1]`）。
match crate::dialect::pg::actions::sub_link_indirection(&mut yyframe, 1, 2, @1.first as i32) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(2) - 1], msg);
        YYERROR();
    }
}
}
			| EXISTS select_with_parens
				{

// C: 					SubLink	   *n = makeNode(SubLink);

// C: 					n->subLinkType = EXISTS_SUBLINK;
// C: 					n->subLinkId = 0;
// C: 					n->testexpr = NULL;
// C: 					n->operName = NIL;
// C: 					n->subselect = $2;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;

// EXISTS (select)：SubLink{EXISTS_SUBLINK}，location = @1（EXISTS 关键字）。
let subselect: ast::Node = $2;
let mut n = ast::SubLink::default();
n.sub_link_type = ast::SubLinkType::Exists;
n.sub_link_id = 0;
n.testexpr = Box::new(ast::Node::Empty);
n.oper_name = Vec::new();
n.subselect = Box::new(subselect);
n.location = yyflocs[(1) - 1].first as i32;
$$ = ast::Node::SubLink(Box::new(n));
}
			| ARRAY select_with_parens
				{

// C: 					SubLink	   *n = makeNode(SubLink);

// C: 					n->subLinkType = ARRAY_SUBLINK;
// C: 					n->subLinkId = 0;
// C: 					n->testexpr = NULL;
// C: 					n->operName = NIL;
// C: 					n->subselect = $2;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;

// 第十七片起直译：PG 16 的 `ARRAY (subquery)` 产物就是 SubLink
// （ARRAY_SUBLINK），不是独立节点——与 EXISTS 同形，无需新 AST 族。
let subselect: ast::Node = $2;
let mut n = ast::SubLink::default();
n.sub_link_type = ast::SubLinkType::Array;
n.sub_link_id = 0;
n.testexpr = Box::new(ast::Node::Empty);
n.oper_name = Vec::new();
n.subselect = Box::new(subselect);
n.location = yyflocs[(1) - 1].first as i32;
$$ = ast::Node::SubLink(Box::new(n));
}
			| ARRAY array_expr
				{

// C: 					A_ArrayExpr *n = castNode(A_ArrayExpr, $2);

// C: 					/* point outermost A_ArrayExpr to the ARRAY keyword */
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;
// 第二十二片起直译：ARRAY[...] 数组字面量（最外层 A_ArrayExpr 的
// location 改指 ARRAY 关键字）。
match crate::dialect::pg::actions::array_expr_outer(&mut yyframe, 2, @1.first as i32) {
    Some(node) => $$ = node,
    None => {
        yyerror(&yyflocs[(1) - 1], "internal: ARRAY literal shape");
        YYERROR();
    }
}
}
			| explicit_row
				{

// C: 					RowExpr	   *r = makeNode(RowExpr);

// C: 					r->args = $1;
// C: 					r->row_typeid = InvalidOid;	/* not analyzed yet */
// C: 					r->colnames = NIL;	/* to be filled in during analysis */
// C: 					r->row_format = COERCE_EXPLICIT_CALL; /* abuse */
// C: 					r->location = @1;
// C: 					$$ = (Node *) r;

let args: Vec<ast::Node> = $1;
let mut r = ast::RowExpr::default();
r.args = args;
r.row_typeid = 0;
r.row_format = ast::CoercionForm::ExplicitCall;
r.location = @1.first as i32;
$$ = ast::Node::RowExpr(Box::new(r));
}
			| implicit_row
				{

// C: 					RowExpr	   *r = makeNode(RowExpr);

// C: 					r->args = $1;
// C: 					r->row_typeid = InvalidOid;	/* not analyzed yet */
// C: 					r->colnames = NIL;	/* to be filled in during analysis */
// C: 					r->row_format = COERCE_IMPLICIT_CAST; /* abuse */
// C: 					r->location = @1;
// C: 					$$ = (Node *) r;

let args: Vec<ast::Node> = $1;
let mut r = ast::RowExpr::default();
r.args = args;
r.row_typeid = 0;
r.row_format = ast::CoercionForm::ImplicitCast;
r.location = @1.first as i32;
$$ = ast::Node::RowExpr(Box::new(r));
}
			| GROUPING '(' expr_list ')'
			  {

// C: 				  GroupingFunc *g = makeNode(GroupingFunc);

// C: 				  g->args = $3;
// C: 				  g->location = @1;
// C: 				  $$ = (Node *) g;

// GROUPING() 聚合函数：解析期只填 args / location（refs / coltypes 由
// 分析阶段填充，上游同，解析期恒空）。
let args: Vec<ast::Node> = $3;
let mut g = ast::GroupingFunc::default();
g.args = args;
g.location = @1.first as i32;
$$ = ast::Node::GroupingFunc(Box::new(g));
}
		;

func_application: func_name '(' ')'
				{

// C: 					$$ = (Node *) makeFuncCall($1, NIL,
// C: 											   COERCE_EXPLICIT_CALL,
// C: 											   @1);

let name: Vec<ast::Node> = $1;
let call = ast::make_func_call(
    name, Vec::new(), ast::CoercionForm::ExplicitCall, @1.first as i32);
$$ = ast::Node::FuncCall(call);
}
			| func_name '(' func_arg_list opt_sort_clause ')'
				{

// C: 					FuncCall   *n = makeFuncCall($1, $3,
// C: 												 COERCE_EXPLICIT_CALL,
// C: 												 @1);

// C: 					n->agg_order = $4;
// C: 					$$ = (Node *) n;

let name: Vec<ast::Node> = $1;
let args: Vec<ast::Node> = $3;
let order: Vec<ast::Node> = $4;
let mut call = ast::make_func_call(
    name, args, ast::CoercionForm::ExplicitCall, @1.first as i32);
call.agg_order = order;
$$ = ast::Node::FuncCall(call);
}
			| func_name '(' VARIADIC func_arg_expr opt_sort_clause ')'
				{

// C: 					FuncCall   *n = makeFuncCall($1, list_make1($4),
// C: 												 COERCE_EXPLICIT_CALL,
// C: 												 @1);

// C: 					n->func_variadic = true;
// C: 					n->agg_order = $5;
// C: 					$$ = (Node *) n;

  // VARIADIC 实参未翻译：显式拒绝（不静默丢标志）。
  yyerror(&yyflocs[(3) - 1], "VARIADIC function arguments are not supported");
  YYERROR();
}
			| func_name '(' func_arg_list ',' VARIADIC func_arg_expr opt_sort_clause ')'
				{

// C: 					FuncCall   *n = makeFuncCall($1, lappend($3, $6),
// C: 												 COERCE_EXPLICIT_CALL,
// C: 												 @1);

// C: 					n->func_variadic = true;
// C: 					n->agg_order = $7;
// C: 					$$ = (Node *) n;

  // VARIADIC 实参未翻译：显式拒绝（不静默丢标志）。
  yyerror(&yyflocs[(5) - 1], "VARIADIC function arguments are not supported");
  YYERROR();
}
			| func_name '(' ALL func_arg_list opt_sort_clause ')'
				{

// C: 					FuncCall   *n = makeFuncCall($1, $4,
// C: 												 COERCE_EXPLICIT_CALL,
// C: 												 @1);

// C: 					n->agg_order = $5;
// C: 					/* Ideally we'd mark the FuncCall node to indicate
// C: 					 * "must be an aggregate", but there's no provision
// C: 					 * for that in FuncCall at the moment.
// C: 					 */
// C: 					$$ = (Node *) n;

let name: Vec<ast::Node> = $1;
let args: Vec<ast::Node> = $4;
let order: Vec<ast::Node> = $5;
let mut call = ast::make_func_call(
    name, args, ast::CoercionForm::ExplicitCall, @1.first as i32);
call.agg_order = order;
$$ = ast::Node::FuncCall(call);
}
			| func_name '(' DISTINCT func_arg_list opt_sort_clause ')'
				{

// C: 					FuncCall   *n = makeFuncCall($1, $4,
// C: 												 COERCE_EXPLICIT_CALL,
// C: 												 @1);

// C: 					n->agg_order = $5;
// C: 					n->agg_distinct = true;
// C: 					$$ = (Node *) n;

let name: Vec<ast::Node> = $1;
let args: Vec<ast::Node> = $4;
let order: Vec<ast::Node> = $5;
let mut call = ast::make_func_call(
    name, args, ast::CoercionForm::ExplicitCall, @1.first as i32);
call.agg_order = order;
call.agg_distinct = true;
$$ = ast::Node::FuncCall(call);
}
			| func_name '(' '*' ')'
				{

// C: 					/*
// C: 					 * We consider AGGREGATE(*) to invoke a parameterless
// C: 					 * aggregate.  This does the right thing for COUNT(*),
// C: 					 * and there are no other aggregates in SQL that accept
// C: 					 * '*' as parameter.
// C: 					 *
// C: 					 * The FuncCall node is also marked agg_star = true,
// C: 					 * so that later processing can detect what the argument
// C: 					 * really was.
// C: 					 */
// C: 					FuncCall   *n = makeFuncCall($1, NIL,
// C: 												 COERCE_EXPLICIT_CALL,
// C: 												 @1);

// C: 					n->agg_star = true;
// C: 					$$ = (Node *) n;

let name: Vec<ast::Node> = $1;
let mut call = ast::make_func_call(
    name, Vec::new(), ast::CoercionForm::ExplicitCall, @1.first as i32);
call.agg_star = true;
$$ = ast::Node::FuncCall(call);
}
		;


/*
 * func_expr and its cousin func_expr_windowless are split out from c_expr just
 * so that we have classifications for "everything that is a function call or
 * looks like one".  This isn't very important, but it saves us having to
 * document which variants are legal in places like "FROM function()" or the
 * backwards-compatible functional-index syntax for CREATE INDEX.
 * (Note that many of the special SQL functions wouldn't actually make any
 * sense as functional index entries, but we ignore that consideration here.)
 */
func_expr: func_application within_group_clause filter_clause over_clause
				{

// C: 					FuncCall   *n = (FuncCall *) $1;

// C: 					/*
// C: 					 * The order clause for WITHIN GROUP and the one for
// C: 					 * plain-aggregate ORDER BY share a field, so we have to
// C: 					 * check here that at most one is present.  We also check
// C: 					 * for DISTINCT and VARIADIC here to give a better error
// C: 					 * location.  Other consistency checks are deferred to
// C: 					 * parse analysis.
// C: 					 */
// C: 					if ($2 != NIL)
// C: 					{
// C: 						if (n->agg_order != NIL)
// C: 							ereport(ERROR,
// C: 									(errcode(ERRCODE_SYNTAX_ERROR),
// C: 									 errmsg("cannot use multiple ORDER BY clauses with WITHIN GROUP"),
// C: 									 parser_errposition(@2)));
// C: 						if (n->agg_distinct)
// C: 							ereport(ERROR,
// C: 									(errcode(ERRCODE_SYNTAX_ERROR),
// C: 									 errmsg("cannot use DISTINCT with WITHIN GROUP"),
// C: 									 parser_errposition(@2)));
// C: 						if (n->func_variadic)
// C: 							ereport(ERROR,
// C: 									(errcode(ERRCODE_SYNTAX_ERROR),
// C: 									 errmsg("cannot use VARIADIC with WITHIN GROUP"),
// C: 									 parser_errposition(@2)));
// C: 						n->agg_order = $2;
// C: 						n->agg_within_group = true;
// C: 					}
// C: 					n->agg_filter = $3;
// C: 					n->over = $4;
// C: 					$$ = (Node *) n;

// 装饰子句：WITHIN GROUP 与聚合内 ORDER BY 共用 agg_order 字段，互斥检查
// 按上游顺序进行；FILTER / OVER 直接落到 FuncCall。$1 由 func_application
// 产出，恒为 FuncCall（其余 c_expr 形态不进入本产生式）。
let node: ast::Node = $1;
let within: Vec<ast::Node> = $2;
let filter: ast::Node = $3;
let over = $4.map(|b| *b);
let mut call = match node {
    ast::Node::FuncCall(call) => call,
    _ => {
        yyerror(&yyflocs[(1) - 1], "internal: func_expr without FuncCall");
        YYERROR();
        ast::make_func_call(
            Vec::new(), Vec::new(), ast::CoercionForm::ExplicitCall, -1)
    }
};
if !within.is_empty() {
    if !call.agg_order.is_empty() {
        yyerror(&yyflocs[(2) - 1], "cannot use multiple ORDER BY clauses with WITHIN GROUP");
        YYERROR();
    }
    if call.agg_distinct {
        yyerror(&yyflocs[(2) - 1], "cannot use DISTINCT with WITHIN GROUP");
        YYERROR();
    }
    if call.func_variadic {
        yyerror(&yyflocs[(2) - 1], "cannot use VARIADIC with WITHIN GROUP");
        YYERROR();
    }
    call.agg_order = within;
    call.agg_within_group = true;
}
call.agg_filter = Box::new(filter);
call.over = over;
$$ = ast::Node::FuncCall(call);
}
			| json_aggregate_func filter_clause over_clause
				{

// C: 					JsonAggConstructor *n = IsA($1, JsonObjectAgg) ?
// C: 						((JsonObjectAgg *) $1)->constructor :
// C: 						((JsonArrayAgg *) $1)->constructor;

// C: 					n->agg_filter = $2;
// C: 					n->over = $3;
// C: 					$$ = (Node *) $1;
// 第二十二片起直译：JSON 聚合的 FILTER/OVER 装饰（over_clause 空形态
// 恒 None，与 FuncCall 同通道）。
match crate::dialect::pg::actions::json_agg_filter_over(&mut yyframe, 1, 2, Some(3)) {
    Some(node) => $$ = node,
    None => {
        yyerror(&yyflocs[(1) - 1], "internal: JSON aggregate shape");
        YYERROR();
    }
}
}
			| func_expr_common_subexpr
				{
// C:  $$ = $1;
// 第十六片起放行：CAST（TypeCast）、COALESCE（CoalesceExpr）、NULLIF
//（A_Expr Nullif）、GREATEST/LEAST（MinMaxExpr）与 EXTRACT/SUBSTRING/
// TRIM/POSITION/OVERLAY（FuncCall SqlSyntax/ExplicitCall）；第十八片起
// 放行 SQL 值函数（SQLValueFunction）、XML 表达式（XmlExpr/XmlSerialize）
// 与 COLLATION FOR/NORMALIZE/TREAT/IS NORMALIZED/XMLEXISTS/legacy
// JSON_OBJECT（FuncCall）；其余 SQL 特殊函数语法（SQL/JSON 构造器族）
// 仍显式拒绝。
let node: ast::Node = $1;
let supported = matches!(
    node,
    ast::Node::TypeCast(_)
        | ast::Node::FuncCall(_)
        | ast::Node::CoalesceExpr(_)
        | ast::Node::MinMaxExpr(_)
        | ast::Node::SQLValueFunction(_)
        | ast::Node::XmlExpr(_)
        | ast::Node::XmlSerialize(_)
        | ast::Node::JsonObjectConstructor(_)
        | ast::Node::JsonArrayConstructor(_)
        | ast::Node::JsonArrayQueryConstructor(_)
) || matches!(&node, ast::Node::AExpr(e) if e.kind == ast::AExprKind::Nullif);
if supported {
    $$ = node;
} else {
    yyerror(&yyflocs[(1) - 1], "SQL function syntax is not supported (only generic function calls, CAST, COALESCE, NULLIF, GREATEST/LEAST, EXTRACT, SUBSTRING, TRIM, POSITION, OVERLAY, SQL value functions, XML expressions)");
    YYERROR();
}
}
		;

/*
 * As func_expr but does not accept WINDOW functions directly
 * (but they can still be contained in arguments for functions etc).
 * Use this when window expressions are not allowed, where needed to
 * disambiguate the grammar (e.g. in CREATE INDEX).
 */
func_expr_windowless:
			func_application						{
// C:  $$ = $1;
$$ = $1;
}
			| func_expr_common_subexpr				{
// C:  $$ = $1;
// 第十六片起与 func_expr 同口径放行 SQL 特殊函数直译子集（见上）。
let node: ast::Node = $1;
let supported = matches!(
    node,
    ast::Node::TypeCast(_)
        | ast::Node::FuncCall(_)
        | ast::Node::CoalesceExpr(_)
        | ast::Node::MinMaxExpr(_)
        | ast::Node::SQLValueFunction(_)
        | ast::Node::XmlExpr(_)
        | ast::Node::XmlSerialize(_)
        | ast::Node::JsonObjectConstructor(_)
        | ast::Node::JsonArrayConstructor(_)
        | ast::Node::JsonArrayQueryConstructor(_)
) || matches!(&node, ast::Node::AExpr(e) if e.kind == ast::AExprKind::Nullif);
if supported {
    $$ = node;
} else {
    yyerror(&yyflocs[(1) - 1], "SQL function syntax is not supported (only generic function calls, CAST, COALESCE, NULLIF, GREATEST/LEAST, EXTRACT, SUBSTRING, TRIM, POSITION, OVERLAY, SQL value functions, XML expressions)");
    YYERROR();
}
}
			| json_aggregate_func					{
// C:  $$ = $1;
// 第二十二片起直译：JSON_OBJECTAGG/JSON_ARRAYAGG 无装饰形态。
$$ = $1;
}
		;

/*
 * Special expressions that are considered to be functions.
 */
func_expr_common_subexpr:
			COLLATION FOR '(' a_expr ')'
				{

// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("pg_collation_for"),
// C: 											   list_make1($4),
// C: 											   COERCE_SQL_SYNTAX,
// C: 											   @1);

// 第十八片放行：pg_catalog.pg_collation_for（SqlSyntax）。
let arg: ast::Node = $4;
let call = ast::make_func_call(
    ast::system_func_name("pg_collation_for"),
    vec![arg],
    ast::CoercionForm::SqlSyntax,
    @1.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| CURRENT_DATE
				{

// C: 					$$ = makeSQLValueFunction(SVFOP_CURRENT_DATE, -1, @1);

// 第十八片放行：SQLValueFunction（第十八片建模）。
$$ = ast::Node::SQLValueFunction(ast::SQLValueFunction {
    op: ast::SQLValueFunctionOp::CurrentDate,
    typmod: -1,
    location: @1.first as i32,
});
}
			| CURRENT_TIME
				{

// C: 					$$ = makeSQLValueFunction(SVFOP_CURRENT_TIME, -1, @1);

$$ = ast::Node::SQLValueFunction(ast::SQLValueFunction {
    op: ast::SQLValueFunctionOp::CurrentTime,
    typmod: -1,
    location: @1.first as i32,
});
}
			| CURRENT_TIME '(' Iconst ')'
				{

// C: 					$$ = makeSQLValueFunction(SVFOP_CURRENT_TIME_N, $3, @1);

let prec: i64 = $3;
$$ = ast::Node::SQLValueFunction(ast::SQLValueFunction {
    op: ast::SQLValueFunctionOp::CurrentTimeN,
    typmod: prec as i32,
    location: @1.first as i32,
});
}
			| CURRENT_TIMESTAMP
				{

// C: 					$$ = makeSQLValueFunction(SVFOP_CURRENT_TIMESTAMP, -1, @1);

$$ = ast::Node::SQLValueFunction(ast::SQLValueFunction {
    op: ast::SQLValueFunctionOp::CurrentTimestamp,
    typmod: -1,
    location: @1.first as i32,
});
}
			| CURRENT_TIMESTAMP '(' Iconst ')'
				{

// C: 					$$ = makeSQLValueFunction(SVFOP_CURRENT_TIMESTAMP_N, $3, @1);

let prec: i64 = $3;
$$ = ast::Node::SQLValueFunction(ast::SQLValueFunction {
    op: ast::SQLValueFunctionOp::CurrentTimestampN,
    typmod: prec as i32,
    location: @1.first as i32,
});
}
			| LOCALTIME
				{

// C: 					$$ = makeSQLValueFunction(SVFOP_LOCALTIME, -1, @1);

$$ = ast::Node::SQLValueFunction(ast::SQLValueFunction {
    op: ast::SQLValueFunctionOp::Localtime,
    typmod: -1,
    location: @1.first as i32,
});
}
			| LOCALTIME '(' Iconst ')'
				{

// C: 					$$ = makeSQLValueFunction(SVFOP_LOCALTIME_N, $3, @1);

let prec: i64 = $3;
$$ = ast::Node::SQLValueFunction(ast::SQLValueFunction {
    op: ast::SQLValueFunctionOp::LocaltimeN,
    typmod: prec as i32,
    location: @1.first as i32,
});
}
			| LOCALTIMESTAMP
				{

// C: 					$$ = makeSQLValueFunction(SVFOP_LOCALTIMESTAMP, -1, @1);

$$ = ast::Node::SQLValueFunction(ast::SQLValueFunction {
    op: ast::SQLValueFunctionOp::Localtimestamp,
    typmod: -1,
    location: @1.first as i32,
});
}
			| LOCALTIMESTAMP '(' Iconst ')'
				{

// C: 					$$ = makeSQLValueFunction(SVFOP_LOCALTIMESTAMP_N, $3, @1);

let prec: i64 = $3;
$$ = ast::Node::SQLValueFunction(ast::SQLValueFunction {
    op: ast::SQLValueFunctionOp::LocaltimestampN,
    typmod: prec as i32,
    location: @1.first as i32,
});
}
			| CURRENT_ROLE
				{

// C: 					$$ = makeSQLValueFunction(SVFOP_CURRENT_ROLE, -1, @1);

$$ = ast::Node::SQLValueFunction(ast::SQLValueFunction {
    op: ast::SQLValueFunctionOp::CurrentRole,
    typmod: -1,
    location: @1.first as i32,
});
}
			| CURRENT_USER
				{

// C: 					$$ = makeSQLValueFunction(SVFOP_CURRENT_USER, -1, @1);

$$ = ast::Node::SQLValueFunction(ast::SQLValueFunction {
    op: ast::SQLValueFunctionOp::CurrentUser,
    typmod: -1,
    location: @1.first as i32,
});
}
			| SESSION_USER
				{

// C: 					$$ = makeSQLValueFunction(SVFOP_SESSION_USER, -1, @1);

$$ = ast::Node::SQLValueFunction(ast::SQLValueFunction {
    op: ast::SQLValueFunctionOp::SessionUser,
    typmod: -1,
    location: @1.first as i32,
});
}
			| SYSTEM_USER
				{

// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("system_user"),
// C: 											   NIL,
// C: 											   COERCE_SQL_SYNTAX,
// C: 											   @1);

// 第十八片放行：SYSTEM_USER 不在 SQLValueFunction 族（上游注释：与
// 会话用户无关），按 FuncCall(system_user) 直译。
let call = ast::make_func_call(
    ast::system_func_name("system_user"),
    Vec::new(),
    ast::CoercionForm::SqlSyntax,
    @1.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| USER
				{

// C: 					$$ = makeSQLValueFunction(SVFOP_USER, -1, @1);

$$ = ast::Node::SQLValueFunction(ast::SQLValueFunction {
    op: ast::SQLValueFunctionOp::User,
    typmod: -1,
    location: @1.first as i32,
});
}
			| CURRENT_CATALOG
				{

// C: 					$$ = makeSQLValueFunction(SVFOP_CURRENT_CATALOG, -1, @1);

$$ = ast::Node::SQLValueFunction(ast::SQLValueFunction {
    op: ast::SQLValueFunctionOp::CurrentCatalog,
    typmod: -1,
    location: @1.first as i32,
});
}
			| CURRENT_SCHEMA
				{

// C: 					$$ = makeSQLValueFunction(SVFOP_CURRENT_SCHEMA, -1, @1);

$$ = ast::Node::SQLValueFunction(ast::SQLValueFunction {
    op: ast::SQLValueFunctionOp::CurrentSchema,
    typmod: -1,
    location: @1.first as i32,
});
}
			| CAST '(' a_expr AS Typename ')'
				{
// C:  $$ = makeTypeCast($3, $5, @1);
let arg: ast::Node = $3;
let ty: ast::TypeName = *$5;
$$ = ast::make_type_cast(arg, ty, @1.first as i32);
}
			| EXTRACT '(' extract_list ')'
				{

// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("extract"),
// C: 											   $3,
// C: 											   COERCE_SQL_SYNTAX,
// C: 											   @1);

let args: Vec<ast::Node> = $3;
let call = ast::make_func_call(
    ast::system_func_name("extract"),
    args,
    ast::CoercionForm::SqlSyntax,
    @1.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| NORMALIZE '(' a_expr ')'
				{

// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("normalize"),
// C: 											   list_make1($3),
// C: 											   COERCE_SQL_SYNTAX,
// C: 											   @1);

// 第十八片放行：pg_catalog.normalize（SqlSyntax）。
let arg: ast::Node = $3;
let call = ast::make_func_call(
    ast::system_func_name("normalize"),
    vec![arg],
    ast::CoercionForm::SqlSyntax,
    @1.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| NORMALIZE '(' a_expr ',' unicode_normal_form ')'
				{

// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("normalize"),
// C: 											   list_make2($3, makeStringConst($5, @5)),
// C: 											   COERCE_SQL_SYNTAX,
// C: 											   @1);

// 第十八片放行：规范化形式是 A_Const 字符串常量（makeStringConst 镜像）。
let arg: ast::Node = $3;
let form: String = $5;
let mut c = ast::AConst::default();
c.sval = Some(form);
c.location = @5.first as i32;
let call = ast::make_func_call(
    ast::system_func_name("normalize"),
    vec![arg, ast::Node::AConst(c)],
    ast::CoercionForm::SqlSyntax,
    @1.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| OVERLAY '(' overlay_list ')'
				{

// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("overlay"),
// C: 											   $3,
// C: 											   COERCE_SQL_SYNTAX,
// C: 											   @1);

let args: Vec<ast::Node> = $3;
let call = ast::make_func_call(
    ast::system_func_name("overlay"),
    args,
    ast::CoercionForm::SqlSyntax,
    @1.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| OVERLAY '(' func_arg_list_opt ')'
				{

// C: 					/*
// C: 					 * allow functions named overlay() to be called without
// C: 					 * special syntax
// C: 					 */
// C: 					$$ = (Node *) makeFuncCall(list_make1(makeString("overlay")),
// C: 											   $3,
// C: 											   COERCE_EXPLICIT_CALL,
// C: 											   @1);

let args: Vec<ast::Node> = $3;
let call = ast::make_func_call(
    vec![ast::Node::String("overlay".to_string())],
    args,
    ast::CoercionForm::ExplicitCall,
    @1.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| POSITION '(' position_list ')'
				{

// C: 					/*
// C: 					 * position(A in B) is converted to position(B, A)
// C: 					 *
// C: 					 * We deliberately don't offer a "plain syntax" option
// C: 					 * for position(), because the reversal of the arguments
// C: 					 * creates too much risk of confusion.
// C: 					 */
// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("position"),
// C: 											   $3,
// C: 											   COERCE_SQL_SYNTAX,
// C: 											   @1);

let args: Vec<ast::Node> = $3;
let call = ast::make_func_call(
    ast::system_func_name("position"),
    args,
    ast::CoercionForm::SqlSyntax,
    @1.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| SUBSTRING '(' substr_list ')'
				{

// C: 					/* substring(A from B for C) is converted to
// C: 					 * substring(A, B, C) - thomas 2000-11-28
// C: 					 */
// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("substring"),
// C: 											   $3,
// C: 											   COERCE_SQL_SYNTAX,
// C: 											   @1);

let args: Vec<ast::Node> = $3;
let call = ast::make_func_call(
    ast::system_func_name("substring"),
    args,
    ast::CoercionForm::SqlSyntax,
    @1.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| SUBSTRING '(' func_arg_list_opt ')'
				{

// C: 					/*
// C: 					 * allow functions named substring() to be called without
// C: 					 * special syntax
// C: 					 */
// C: 					$$ = (Node *) makeFuncCall(list_make1(makeString("substring")),
// C: 											   $3,
// C: 											   COERCE_EXPLICIT_CALL,
// C: 											   @1);

let args: Vec<ast::Node> = $3;
let call = ast::make_func_call(
    vec![ast::Node::String("substring".to_string())],
    args,
    ast::CoercionForm::ExplicitCall,
    @1.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| TREAT '(' a_expr AS Typename ')'
				{

// C: 					/* TREAT(expr AS target) converts expr of a particular type to target,
// C: 					 * which is defined to be a subtype of the original expression.
// C: 					 * In SQL99, this is intended for use with structured UDTs,
// C: 					 * but let's make this a generally useful form allowing stronger
// C: 					 * coercions than are handled by implicit casting.
// C: 					 *
// C: 					 * Convert SystemTypeName() to SystemFuncName() even though
// C: 					 * at the moment they result in the same thing.
// C: 					 */
// C: 					$$ = (Node *) makeFuncCall(SystemFuncName(strVal(llast($5->names))),
// C: 											   list_make1($3),
// C: 											   COERCE_EXPLICIT_CALL,
// C: 											   @1);

// 第十八片放行：上游产物是 FuncCall（目标类型名末段 + pg_catalog 前缀，
// ExplicitCall），不是 TypeCast。类型名末段非 String（语法上不可达）
// 显式拒绝，不静默。
let arg: ast::Node = $3;
let ty: ast::TypeName = *$5;
let name = match ty.names.last() {
    Some(ast::Node::String(name)) => name.clone(),
    _ => {
        yyerror(&yyflocs[(5) - 1], "TREAT target type without a name is not supported");
        YYERROR();
        String::new()
    }
};
let call = ast::make_func_call(
    ast::system_func_name(&name),
    vec![arg],
    ast::CoercionForm::ExplicitCall,
    @1.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| TRIM '(' BOTH trim_list ')'
				{

// C: 					/* various trim expressions are defined in SQL
// C: 					 * - thomas 1997-07-19
// C: 					 */
// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("btrim"),
// C: 											   $4,
// C: 											   COERCE_SQL_SYNTAX,
// C: 											   @1);

let args: Vec<ast::Node> = $4;
let call = ast::make_func_call(
    ast::system_func_name("btrim"),
    args,
    ast::CoercionForm::SqlSyntax,
    @1.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| TRIM '(' LEADING trim_list ')'
				{

// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("ltrim"),
// C: 											   $4,
// C: 											   COERCE_SQL_SYNTAX,
// C: 											   @1);

let args: Vec<ast::Node> = $4;
let call = ast::make_func_call(
    ast::system_func_name("ltrim"),
    args,
    ast::CoercionForm::SqlSyntax,
    @1.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| TRIM '(' TRAILING trim_list ')'
				{

// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("rtrim"),
// C: 											   $4,
// C: 											   COERCE_SQL_SYNTAX,
// C: 											   @1);

let args: Vec<ast::Node> = $4;
let call = ast::make_func_call(
    ast::system_func_name("rtrim"),
    args,
    ast::CoercionForm::SqlSyntax,
    @1.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| TRIM '(' trim_list ')'
				{

// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("btrim"),
// C: 											   $3,
// C: 											   COERCE_SQL_SYNTAX,
// C: 											   @1);

let args: Vec<ast::Node> = $3;
let call = ast::make_func_call(
    ast::system_func_name("btrim"),
    args,
    ast::CoercionForm::SqlSyntax,
    @1.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| NULLIF '(' a_expr ',' a_expr ')'
				{

// C: 					$$ = (Node *) makeSimpleA_Expr(AEXPR_NULLIF, "=", $3, $5, @1);

let l: ast::Node = $3;
let r: ast::Node = $5;
$$ = ast::make_simple_a_expr(ast::AExprKind::Nullif, "=", l, r, @1.first as i32);
}
			| COALESCE '(' expr_list ')'
				{

// C: 					CoalesceExpr *c = makeNode(CoalesceExpr);

// C: 					c->args = $3;
// C: 					c->location = @1;
// C: 					$$ = (Node *) c;

let args: Vec<ast::Node> = $3;
let mut c = ast::CoalesceExpr::default();
c.args = args;
c.location = @1.first as i32;
$$ = ast::Node::CoalesceExpr(Box::new(c));
}
			| GREATEST '(' expr_list ')'
				{

// C: 					MinMaxExpr *v = makeNode(MinMaxExpr);

// C: 					v->args = $3;
// C: 					v->op = IS_GREATEST;
// C: 					v->location = @1;
// C: 					$$ = (Node *) v;

let args: Vec<ast::Node> = $3;
let mut v = ast::MinMaxExpr::default();
v.args = args;
v.op = ast::MinMaxOp::Greatest;
v.location = @1.first as i32;
$$ = ast::Node::MinMaxExpr(Box::new(v));
}
			| LEAST '(' expr_list ')'
				{

// C: 					MinMaxExpr *v = makeNode(MinMaxExpr);

// C: 					v->args = $3;
// C: 					v->op = IS_LEAST;
// C: 					v->location = @1;
// C: 					$$ = (Node *) v;

let args: Vec<ast::Node> = $3;
let mut v = ast::MinMaxExpr::default();
v.args = args;
v.op = ast::MinMaxOp::Least;
v.location = @1.first as i32;
$$ = ast::Node::MinMaxExpr(Box::new(v));
}
			| XMLCONCAT '(' expr_list ')'
				{

// C: 					$$ = makeXmlExpr(IS_XMLCONCAT, NULL, NIL, $3, @1);

// 第十八片放行：XmlExpr{IsXmlConcat}（makeXmlExpr 等价构造）。
let args: Vec<ast::Node> = $3;
$$ = ast::Node::XmlExpr(Box::new(ast::XmlExpr {
    op: ast::XmlExprOp::IsXmlConcat,
    name: None,
    named_args: Vec::new(),
    arg_names: Vec::new(),
    args,
    xmloption: ast::XmlOptionType::Document,
    location: @1.first as i32,
}));
}
			| XMLELEMENT '(' NAME_P ColLabel ')'
				{

// C: 					$$ = makeXmlExpr(IS_XMLELEMENT, $4, NIL, NIL, @1);

$$ = ast::Node::XmlExpr(Box::new(ast::XmlExpr {
    op: ast::XmlExprOp::IsXmlElement,
    name: Some($4),
    named_args: Vec::new(),
    arg_names: Vec::new(),
    args: Vec::new(),
    xmloption: ast::XmlOptionType::Document,
    location: @1.first as i32,
}));
}
			| XMLELEMENT '(' NAME_P ColLabel ',' xml_attributes ')'
				{

// C: 					$$ = makeXmlExpr(IS_XMLELEMENT, $4, $6, NIL, @1);

let named: Vec<ast::Node> = $6;
$$ = ast::Node::XmlExpr(Box::new(ast::XmlExpr {
    op: ast::XmlExprOp::IsXmlElement,
    name: Some($4),
    named_args: named,
    arg_names: Vec::new(),
    args: Vec::new(),
    xmloption: ast::XmlOptionType::Document,
    location: @1.first as i32,
}));
}
			| XMLELEMENT '(' NAME_P ColLabel ',' expr_list ')'
				{

// C: 					$$ = makeXmlExpr(IS_XMLELEMENT, $4, NIL, $6, @1);

let args: Vec<ast::Node> = $6;
$$ = ast::Node::XmlExpr(Box::new(ast::XmlExpr {
    op: ast::XmlExprOp::IsXmlElement,
    name: Some($4),
    named_args: Vec::new(),
    arg_names: Vec::new(),
    args,
    xmloption: ast::XmlOptionType::Document,
    location: @1.first as i32,
}));
}
			| XMLELEMENT '(' NAME_P ColLabel ',' xml_attributes ',' expr_list ')'
				{

// C: 					$$ = makeXmlExpr(IS_XMLELEMENT, $4, $6, $8, @1);

let named: Vec<ast::Node> = $6;
let args: Vec<ast::Node> = $8;
$$ = ast::Node::XmlExpr(Box::new(ast::XmlExpr {
    op: ast::XmlExprOp::IsXmlElement,
    name: Some($4),
    named_args: named,
    arg_names: Vec::new(),
    args,
    xmloption: ast::XmlOptionType::Document,
    location: @1.first as i32,
}));
}
			| XMLEXISTS '(' c_expr xmlexists_argument ')'
				{

// C: 					/* xmlexists(A PASSING [BY REF] B [BY REF]) is
// C: 					 * converted to xmlexists(A, B)*/
// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("xmlexists"),
// C: 											   list_make2($3, $4),
// C: 											   COERCE_SQL_SYNTAX,
// C: 											   @1);

// 第十八片放行：xmlexists(A, B)（SqlSyntax；BY REF/VALUE 装饰仅语法）。
let doc: ast::Node = $3;
let passing: ast::Node = $4;
let call = ast::make_func_call(
    ast::system_func_name("xmlexists"),
    vec![doc, passing],
    ast::CoercionForm::SqlSyntax,
    @1.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| XMLFOREST '(' xml_attribute_list ')'
				{

// C: 					$$ = makeXmlExpr(IS_XMLFOREST, NULL, $3, NIL, @1);

let named: Vec<ast::Node> = $3;
$$ = ast::Node::XmlExpr(Box::new(ast::XmlExpr {
    op: ast::XmlExprOp::IsXmlForest,
    name: None,
    named_args: named,
    arg_names: Vec::new(),
    args: Vec::new(),
    xmloption: ast::XmlOptionType::Document,
    location: @1.first as i32,
}));
}
			| XMLPARSE '(' document_or_content a_expr xml_whitespace_option ')'
				{

// C: 					XmlExpr *x = (XmlExpr *)
// C: 						makeXmlExpr(IS_XMLPARSE, NULL, NIL,
// C: 									list_make2($4, makeBoolAConst($5, -1)),
// C: 									@1);

// C: 					x->xmloption = $3;
// C: 					$$ = (Node *) x;

// 第十八片放行：保留空白标志是 makeBoolAConst(bool, -1) 哨兵常量。
let xmloption: i64 = $3;
let arg: ast::Node = $4;
let whitespace: bool = $5;
let mut c = ast::AConst::default();
c.bool = Some(whitespace);
c.location = -1;
$$ = ast::Node::XmlExpr(Box::new(ast::XmlExpr {
    op: ast::XmlExprOp::IsXmlParse,
    name: None,
    named_args: Vec::new(),
    arg_names: Vec::new(),
    args: vec![arg, ast::Node::AConst(c)],
    xmloption: ast::XmlOptionType::from_code(xmloption),
    location: @1.first as i32,
}));
}
			| XMLPI '(' NAME_P ColLabel ')'
				{

// C: 					$$ = makeXmlExpr(IS_XMLPI, $4, NULL, NIL, @1);

$$ = ast::Node::XmlExpr(Box::new(ast::XmlExpr {
    op: ast::XmlExprOp::IsXmlPi,
    name: Some($4),
    named_args: Vec::new(),
    arg_names: Vec::new(),
    args: Vec::new(),
    xmloption: ast::XmlOptionType::Document,
    location: @1.first as i32,
}));
}
			| XMLPI '(' NAME_P ColLabel ',' a_expr ')'
				{

// C: 					$$ = makeXmlExpr(IS_XMLPI, $4, NULL, list_make1($6), @1);

let arg: ast::Node = $6;
$$ = ast::Node::XmlExpr(Box::new(ast::XmlExpr {
    op: ast::XmlExprOp::IsXmlPi,
    name: Some($4),
    named_args: Vec::new(),
    arg_names: Vec::new(),
    args: vec![arg],
    xmloption: ast::XmlOptionType::Document,
    location: @1.first as i32,
}));
}
			| XMLROOT '(' a_expr ',' xml_root_version opt_xml_root_standalone ')'
				{

// C: 					$$ = makeXmlExpr(IS_XMLROOT, NULL, NIL,
// C: 									 list_make3($3, $5, $6), @1);

// 第十八片放行：version/standalone 是哨兵常量（VERSION NO VALUE =
// isnull A_Const@-1；STANDALONE … = ival A_Const@-1，见
// ast::XML_STANDALONE_*），unparse 据哨兵还原 OMITTED 省略形态。
let arg: ast::Node = $3;
let version: ast::Node = $5;
let standalone: ast::Node = $6;
$$ = ast::Node::XmlExpr(Box::new(ast::XmlExpr {
    op: ast::XmlExprOp::IsXmlRoot,
    name: None,
    named_args: Vec::new(),
    arg_names: Vec::new(),
    args: vec![arg, version, standalone],
    xmloption: ast::XmlOptionType::Document,
    location: @1.first as i32,
}));
}
			| XMLSERIALIZE '(' document_or_content a_expr AS SimpleTypename xml_indent_option ')'
				{

// C: 					XmlSerialize *n = makeNode(XmlSerialize);

// C: 					n->xmloption = $3;
// C: 					n->expr = $4;
// C: 					n->typeName = $6;
// C: 					n->indent = $7;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;

// 第十八片放行：XmlSerialize 独立节点（PG 16 形态）。
let xmloption: i64 = $3;
let arg: ast::Node = $4;
let ty: ast::TypeName = *$6;
let indent: bool = $7;
$$ = ast::Node::XmlSerialize(Box::new(ast::XmlSerialize {
    xmloption: ast::XmlOptionType::from_code(xmloption),
    expr: Box::new(arg),
    type_name: ty,
    indent,
    location: @1.first as i32,
}));
}
			| JSON_OBJECT '(' func_arg_list ')'
				{

// C: 					/* Support for legacy (non-standard) json_object() */
// C: 					$$ = (Node *) makeFuncCall(SystemFuncName("json_object"),
// C: 											   $3, COERCE_EXPLICIT_CALL, @1);

// 第十八片放行：legacy json_object()（普通实参列表，ExplicitCall）。
let args: Vec<ast::Node> = $3;
let call = ast::make_func_call(
    ast::system_func_name("json_object"),
    args,
    ast::CoercionForm::ExplicitCall,
    @1.first as i32,
);
$$ = ast::Node::FuncCall(call);
}
			| JSON_OBJECT '(' json_name_and_value_list
				json_object_constructor_null_clause_opt
				json_key_uniqueness_constraint_opt
				json_output_clause_opt ')'
				{

// C: 					JsonObjectConstructor *n = makeNode(JsonObjectConstructor);

// C: 					n->exprs = $3;
// C: 					n->absent_on_null = $4;
// C: 					n->unique = $5;
// C: 					n->output = (JsonOutput *) $6;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;
// 第二十二片起直译：SQL/JSON 对象构造器（键值对/NULL 处理/UNIQUE/
// RETURNING 全形）。
let absent: bool = $4;
let unique: bool = $5;
$$ = crate::dialect::pg::actions::json_object_constructor(&mut yyframe, Some(3), absent, unique, 6, @1.first as i32);
}
			| JSON_OBJECT '(' json_output_clause_opt ')'
				{

// C: 					JsonObjectConstructor *n = makeNode(JsonObjectConstructor);

// C: 					n->exprs = NULL;
// C: 					n->absent_on_null = false;
// C: 					n->unique = false;
// C: 					n->output = (JsonOutput *) $3;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;
// 第二十二片起直译：空对形态（exprs = NULL）。
$$ = crate::dialect::pg::actions::json_object_constructor(&mut yyframe, None, false, false, 3, @1.first as i32);
}
			| JSON_ARRAY '('
				json_value_expr_list
				json_array_constructor_null_clause_opt
				json_output_clause_opt
			')'
				{

// C: 					JsonArrayConstructor *n = makeNode(JsonArrayConstructor);

// C: 					n->exprs = $3;
// C: 					n->absent_on_null = $4;
// C: 					n->output = (JsonOutput *) $5;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;
// 第二十二片起直译：SQL/JSON 数组构造器（元素列表形态）。
let absent: bool = $4;
$$ = crate::dialect::pg::actions::json_array_constructor(&mut yyframe, Some(3), absent, 5, @1.first as i32);
}
			| JSON_ARRAY '('
				select_no_parens
				json_format_clause_opt
				/* json_array_constructor_null_clause_opt */
				json_output_clause_opt
			')'
				{

// C: 					JsonArrayQueryConstructor *n = makeNode(JsonArrayQueryConstructor);

// C: 					n->query = $3;
// C: 					n->format = (JsonFormat *) $4;
// C: 					n->absent_on_null = true;	/* XXX */
// C: 					n->output = (JsonOutput *) $5;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;
// 第二十二片起直译：子查询形态（absent_on_null 恒 true，上游 XXX 注记）。
$$ = crate::dialect::pg::actions::json_array_query_constructor(&mut yyframe, 3, 4, 5, @1.first as i32);
}
			| JSON_ARRAY '('
				json_output_clause_opt
			')'
				{

// C: 					JsonArrayConstructor *n = makeNode(JsonArrayConstructor);

// C: 					n->exprs = NIL;
// C: 					n->absent_on_null = true;
// C: 					n->output = (JsonOutput *) $3;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;
// 第二十二片起直译：空数组形态（exprs = NIL）。
$$ = crate::dialect::pg::actions::json_array_constructor(&mut yyframe, None, true, 3, @1.first as i32);
}
		;

/*
 * SQL/XML support
 */
xml_root_version: VERSION_P a_expr
				{
// C:  $$ = $2;
// 第十八片放行：版本表达式原样（XmlExpr.args[1]）。
$$ = $2;
}
			| VERSION_P NO VALUE_P
				{
// C:  $$ = makeNullAConst(-1);
// 第十八片放行：`NO VALUE` 是 isnull A_Const 哨兵（location = -1）。
$$ = ast::Node::AConst(ast::AConst {
    isnull: true,
    location: -1,
    ..ast::AConst::default()
});
}
		;

opt_xml_root_standalone: ',' STANDALONE_P YES_P
				{
// C:  $$ = makeIntConst(XML_STANDALONE_YES, -1);
// 第十八片放行：standalone 哨兵常量（utils/xml.h 序号 + location = -1）。
$$ = ast::make_int_const(ast::XML_STANDALONE_YES, -1);
}
			| ',' STANDALONE_P NO
				{
// C:  $$ = makeIntConst(XML_STANDALONE_NO, -1);
$$ = ast::make_int_const(ast::XML_STANDALONE_NO, -1);
}
			| ',' STANDALONE_P NO VALUE_P
				{
// C:  $$ = makeIntConst(XML_STANDALONE_NO_VALUE, -1);
$$ = ast::make_int_const(ast::XML_STANDALONE_NO_VALUE, -1);
}
			| /*EMPTY*/
				{
// C:  $$ = makeIntConst(XML_STANDALONE_OMITTED, -1);
$$ = ast::make_int_const(ast::XML_STANDALONE_OMITTED, -1);
}
		;

xml_attributes: XMLATTRIBUTES '(' xml_attribute_list ')'	{
// C:  $$ = $3;
$$ = $3;
}
		;

xml_attribute_list:	xml_attribute_el					{
// C:  $$ = list_make1($1);
let el: ast::ResTarget = *$1;
$$ = vec![ast::Node::ResTarget(el)];
}
			| xml_attribute_list ',' xml_attribute_el	{
// C:  $$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
let el: ast::ResTarget = *$3;
list.push(ast::Node::ResTarget(el));
$$ = list;
}
		;

xml_attribute_el: a_expr AS ColLabel
				{

// C: 					$$ = makeNode(ResTarget);
// C: 					$$->name = $3;
// C: 					$$->indirection = NIL;
// C: 					$$->val = (Node *) $1;
// C: 					$$->location = @1;

// 第十八片放行：XML 属性 = ResTarget{name, val}（XmlExpr.named_args 元素）。
let val: ast::Node = $1;
let name: String = $3;
let mut rt = Box::<ast::ResTarget>::default();
rt.name = Some(name);
rt.val = Box::new(val);
rt.location = @1.first as i32;
$$ = rt;
}
			| a_expr
				{

// C: 					$$ = makeNode(ResTarget);
// C: 					$$->name = NULL;
// C: 					$$->indirection = NIL;
// C: 					$$->val = (Node *) $1;
// C: 					$$->location = @1;

let val: ast::Node = $1;
let mut rt = Box::<ast::ResTarget>::default();
rt.val = Box::new(val);
rt.location = @1.first as i32;
$$ = rt;
}
		;

document_or_content: DOCUMENT_P						{
// C:  $$ = XMLOPTION_DOCUMENT;
// 第十八片放行：上游枚举序号（<ival> 通道）。
$$ = ast::XmlOptionType::Document as i64;
}
			| CONTENT_P								{
// C:  $$ = XMLOPTION_CONTENT;
$$ = ast::XmlOptionType::Content as i64;
}
		;

xml_indent_option: INDENT							{
// C:  $$ = true;
$$ = true;
}
			| NO INDENT								{
// C:  $$ = false;
$$ = false;
}
			| /*EMPTY*/								{
// C:  $$ = false;
$$ = false;
}
		;

xml_whitespace_option: PRESERVE WHITESPACE_P		{
// C:  $$ = true;
$$ = true;
}
			| STRIP_P WHITESPACE_P					{
// C:  $$ = false;
$$ = false;
}
			| /*EMPTY*/								{
// C:  $$ = false;
$$ = false;
}
		;

/* We allow several variants for SQL and other compatibility. */
xmlexists_argument:
			PASSING c_expr
				{

// C: 					$$ = $2;

// 第十八片放行：PASSING 实参（BY REF/VALUE 装饰仅语法，上游动作丢弃）。
let arg: ast::Node = $2;
$$ = arg;
}
			| PASSING c_expr xml_passing_mech
				{

// C: 					$$ = $2;

let arg: ast::Node = $2;
$$ = arg;
}
			| PASSING xml_passing_mech c_expr
				{

// C: 					$$ = $3;

let arg: ast::Node = $3;
$$ = arg;
}
			| PASSING xml_passing_mech c_expr xml_passing_mech
				{

// C: 					$$ = $3;

let arg: ast::Node = $3;
$$ = arg;
}
		;

xml_passing_mech:
			BY REF_P
			| BY VALUE_P
		;


/*
 * Aggregate decoration clauses
 */
within_group_clause:
			WITHIN GROUP_P '(' sort_clause ')'		{
// C:  $$ = $4;
// `WITHIN GROUP` 的排序子句（有序集聚合）；与聚合内 ORDER BY 的互斥检查
// 在 func_expr 动作里完成（上游同一位置）。
let order: Vec<ast::Node> = $4;
$$ = order;
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

filter_clause:
			FILTER '(' WHERE a_expr ')'				{
// C:  $$ = $4;
// `FILTER (WHERE expr)` 的过滤表达式（对应 FuncCall.agg_filter）。
let filter: ast::Node = $4;
$$ = filter;
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;


/*
 * Window Definitions
 */
window_clause:
			WINDOW window_definition_list			{
// C:  $$ = $2;
// `WINDOW w AS (…), …` 的定义列表（SelectStmt.windowClause）。
let defs: Vec<ast::Node> = $2;
$$ = defs;
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

window_definition_list:
			window_definition						{
// C:  $$ = list_make1($1);
let def = $1;
match def {
    Some(n) => $$ = vec![ast::Node::WindowDef(n)],
    None => {
        yyerror(&yyflocs[(1) - 1], "internal: empty window definition");
        YYERROR();
        $$ = Vec::new();
    }
}
}
			| window_definition_list ',' window_definition
													{
// C:  $$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
let def = $3;
match def {
    Some(n) => list.push(ast::Node::WindowDef(n)),
    None => {
        yyerror(&yyflocs[(1) - 1], "internal: empty window definition");
        YYERROR();
    }
}
$$ = list;
}
		;

window_definition:
			ColId AS window_specification
				{

// C: 					WindowDef  *n = $3;

// C: 					n->name = $1;
// C: 					$$ = n;

let name: String = $1;
let spec = $3;
match spec {
    Some(mut n) => {
        n.name = Some(name);
        $$ = Some(n);
    }
    None => {
        yyerror(&yyflocs[(1) - 1], "internal: empty window specification");
        YYERROR();
        $$ = None;
    }
}
}
		;

over_clause: OVER window_specification
				{
// C:  $$ = $2;
// OVER (…)：窗口定义直接来自 window_specification（name = NULL）。
let spec = $2;
$$ = spec;
}
			| OVER ColId
				{

// C: 					WindowDef  *n = makeNode(WindowDef);

// C: 					n->name = $2;
// C: 					n->refname = NULL;
// C: 					n->partitionClause = NIL;
// C: 					n->orderClause = NIL;
// C: 					n->frameOptions = FRAMEOPTION_DEFAULTS;
// C: 					n->startOffset = NULL;
// C: 					n->endOffset = NULL;
// C: 					n->location = @2;
// C: 					$$ = n;

let name: String = $2;
let mut n = Box::<ast::WindowDef>::default();
n.name = Some(name);
n.refname = None;
n.partition_clause = Vec::new();
n.order_clause = Vec::new();
n.frame_options = ast::FRAMEOPTION_DEFAULTS;
n.start_offset = Box::new(ast::Node::Empty);
n.end_offset = Box::new(ast::Node::Empty);
n.location = @2.first as i32;
$$ = Some(n);
}
			| /*EMPTY*/
				{
// C:  $$ = NULL;
$$ = None;
}
		;

window_specification: '(' opt_existing_window_name opt_partition_clause
						opt_sort_clause opt_frame_clause ')'
				{

// C: 					WindowDef  *n = makeNode(WindowDef);

// C: 					n->name = NULL;
// C: 					n->refname = $2;
// C: 					n->partitionClause = $3;
// C: 					n->orderClause = $4;
// C: 					/* copy relevant fields of opt_frame_clause */
// C: 					n->frameOptions = $5->frameOptions;
// C: 					n->startOffset = $5->startOffset;
// C: 					n->endOffset = $5->endOffset;
// C: 					n->location = @1;
// C: 					$$ = n;

// refname 的上游 NULL 用空串哨兵承载（ColId 不可能是空标识符）；
// opt_frame_clause 空形态返回 DEFAULTS 的 WindowDef（永不 None）。
let refname: String = $2;
let partition: Vec<ast::Node> = $3;
let order: Vec<ast::Node> = $4;
let frame = $5;
let f = match frame {
    Some(f) => f,
    None => {
        yyerror(&yyflocs[(5) - 1], "internal: empty frame clause");
        YYERROR();
        Box::<ast::WindowDef>::default()
    }
};
let mut n = Box::<ast::WindowDef>::default();
n.name = None;
n.refname = if refname.is_empty() { None } else { Some(refname) };
n.partition_clause = partition;
n.order_clause = order;
n.frame_options = f.frame_options;
n.start_offset = f.start_offset;
n.end_offset = f.end_offset;
n.location = @1.first as i32;
$$ = Some(n);
}
		;

/*
 * If we see PARTITION, RANGE, ROWS or GROUPS as the first token after the '('
 * of a window_specification, we want the assumption to be that there is
 * no existing_window_name; but those keywords are unreserved and so could
 * be ColIds.  We fix this by making them have the same precedence as IDENT
 * and giving the empty production here a slightly higher precedence, so
 * that the shift/reduce conflict is resolved in favor of reducing the rule.
 * These keywords are thus precluded from being an existing_window_name but
 * are not reserved for any other purpose.
 */
opt_existing_window_name: ColId						{
// C:  $$ = $1;
let name: String = $1;
$$ = name;
}
			| /*EMPTY*/				%prec Op		{
// C:  $$ = NULL;
// NULL 用空串哨兵（window_specification 再转回 None）。
$$ = String::new();
}
		;

opt_partition_clause: PARTITION BY expr_list		{
// C:  $$ = $3;
let exprs: Vec<ast::Node> = $3;
$$ = exprs;
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

/*
 * For frame clauses, we return a WindowDef, but only some fields are used:
 * frameOptions, startOffset, and endOffset.
 */
opt_frame_clause:
			RANGE frame_extent opt_window_exclusion_clause
				{

// C: 					WindowDef  *n = $2;

// C: 					n->frameOptions |= FRAMEOPTION_NONDEFAULT | FRAMEOPTION_RANGE;
// C: 					n->frameOptions |= $3;
// C: 					$$ = n;

let extent = $2;
let exclude: i64 = $3;
let mut n = match extent {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(2) - 1], "internal: empty frame extent");
        YYERROR();
        Box::<ast::WindowDef>::default()
    }
};
n.frame_options |= ast::FRAMEOPTION_NONDEFAULT | ast::FRAMEOPTION_RANGE;
n.frame_options |= exclude as i32;
$$ = Some(n);
}
			| ROWS frame_extent opt_window_exclusion_clause
				{

// C: 					WindowDef  *n = $2;

// C: 					n->frameOptions |= FRAMEOPTION_NONDEFAULT | FRAMEOPTION_ROWS;
// C: 					n->frameOptions |= $3;
// C: 					$$ = n;

let extent = $2;
let exclude: i64 = $3;
let mut n = match extent {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(2) - 1], "internal: empty frame extent");
        YYERROR();
        Box::<ast::WindowDef>::default()
    }
};
n.frame_options |= ast::FRAMEOPTION_NONDEFAULT | ast::FRAMEOPTION_ROWS;
n.frame_options |= exclude as i32;
$$ = Some(n);
}
			| GROUPS frame_extent opt_window_exclusion_clause
				{

// C: 					WindowDef  *n = $2;

// C: 					n->frameOptions |= FRAMEOPTION_NONDEFAULT | FRAMEOPTION_GROUPS;
// C: 					n->frameOptions |= $3;
// C: 					$$ = n;

let extent = $2;
let exclude: i64 = $3;
let mut n = match extent {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(2) - 1], "internal: empty frame extent");
        YYERROR();
        Box::<ast::WindowDef>::default()
    }
};
n.frame_options |= ast::FRAMEOPTION_NONDEFAULT | ast::FRAMEOPTION_GROUPS;
n.frame_options |= exclude as i32;
$$ = Some(n);
}
			| /*EMPTY*/
				{

// C: 					WindowDef  *n = makeNode(WindowDef);

// C: 					n->frameOptions = FRAMEOPTION_DEFAULTS;
// C: 					n->startOffset = NULL;
// C: 					n->endOffset = NULL;
// C: 					$$ = n;

let mut n = Box::<ast::WindowDef>::default();
n.frame_options = ast::FRAMEOPTION_DEFAULTS;
n.start_offset = Box::new(ast::Node::Empty);
n.end_offset = Box::new(ast::Node::Empty);
$$ = Some(n);
}
		;

frame_extent: frame_bound
				{

// C: 					WindowDef  *n = $1;

// C: 					/* reject invalid cases */
// C: 					if (n->frameOptions & FRAMEOPTION_START_UNBOUNDED_FOLLOWING)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_WINDOWING_ERROR),
// C: 								 errmsg("frame start cannot be UNBOUNDED FOLLOWING"),
// C: 								 parser_errposition(@1)));
// C: 					if (n->frameOptions & FRAMEOPTION_START_OFFSET_FOLLOWING)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_WINDOWING_ERROR),
// C: 								 errmsg("frame starting from following row cannot end with current row"),
// C: 								 parser_errposition(@1)));
// C: 					n->frameOptions |= FRAMEOPTION_END_CURRENT_ROW;
// C: 					$$ = n;

let mut n = match $1 {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(1) - 1], "internal: empty frame bound");
        YYERROR();
        Box::<ast::WindowDef>::default()
    }
};
if n.frame_options & ast::FRAMEOPTION_START_UNBOUNDED_FOLLOWING != 0 {
    yyerror(&yyflocs[(1) - 1], "frame start cannot be UNBOUNDED FOLLOWING");
    YYERROR();
}
if n.frame_options & ast::FRAMEOPTION_START_OFFSET_FOLLOWING != 0 {
    yyerror(&yyflocs[(1) - 1], "frame starting from following row cannot end with current row");
    YYERROR();
}
n.frame_options |= ast::FRAMEOPTION_END_CURRENT_ROW;
$$ = Some(n);
}
			| BETWEEN frame_bound AND frame_bound
				{

// C: 					WindowDef  *n1 = $2;
// C: 					WindowDef  *n2 = $4;

// C: 					/* form merged options */
// C: 					int		frameOptions = n1->frameOptions;
// C: 					/* shift converts START_ options to END_ options */
// C: 					frameOptions |= n2->frameOptions << 1;
// C: 					frameOptions |= FRAMEOPTION_BETWEEN;
// C: 					/* reject invalid cases */
// C: 					if (frameOptions & FRAMEOPTION_START_UNBOUNDED_FOLLOWING)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_WINDOWING_ERROR),
// C: 								 errmsg("frame start cannot be UNBOUNDED FOLLOWING"),
// C: 								 parser_errposition(@2)));
// C: 					if (frameOptions & FRAMEOPTION_END_UNBOUNDED_PRECEDING)
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_WINDOWING_ERROR),
// C: 								 errmsg("frame end cannot be UNBOUNDED PRECEDING"),
// C: 								 parser_errposition(@4)));
// C: 					if ((frameOptions & FRAMEOPTION_START_CURRENT_ROW) &&
// C: 						(frameOptions & FRAMEOPTION_END_OFFSET_PRECEDING))
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_WINDOWING_ERROR),
// C: 								 errmsg("frame starting from current row cannot have preceding rows"),
// C: 								 parser_errposition(@4)));
// C: 					if ((frameOptions & FRAMEOPTION_START_OFFSET_FOLLOWING) &&
// C: 						(frameOptions & (FRAMEOPTION_END_OFFSET_PRECEDING |
// C: 										 FRAMEOPTION_END_CURRENT_ROW)))
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_WINDOWING_ERROR),
// C: 								 errmsg("frame starting from following row cannot have preceding rows"),
// C: 								 parser_errposition(@4)));
// C: 					n1->frameOptions = frameOptions;
// C: 					n1->endOffset = n2->startOffset;
// C: 					$$ = n1;

let n1 = match $2 {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(2) - 1], "internal: empty frame bound");
        YYERROR();
        Box::<ast::WindowDef>::default()
    }
};
let n2 = match $4 {
    Some(n) => n,
    None => {
        yyerror(&yyflocs[(4) - 1], "internal: empty frame bound");
        YYERROR();
        Box::<ast::WindowDef>::default()
    }
};
let mut frame_options = n1.frame_options;
// 左移把 START_ 选项转成 END_ 选项（与上游一致）。
frame_options |= n2.frame_options << 1;
frame_options |= ast::FRAMEOPTION_BETWEEN;
if frame_options & ast::FRAMEOPTION_START_UNBOUNDED_FOLLOWING != 0 {
    yyerror(&yyflocs[(2) - 1], "frame start cannot be UNBOUNDED FOLLOWING");
    YYERROR();
}
if frame_options & ast::FRAMEOPTION_END_UNBOUNDED_PRECEDING != 0 {
    yyerror(&yyflocs[(4) - 1], "frame end cannot be UNBOUNDED PRECEDING");
    YYERROR();
}
if frame_options & ast::FRAMEOPTION_START_CURRENT_ROW != 0
    && frame_options & ast::FRAMEOPTION_END_OFFSET_PRECEDING != 0
{
    yyerror(&yyflocs[(4) - 1], "frame starting from current row cannot have preceding rows");
    YYERROR();
}
if frame_options & ast::FRAMEOPTION_START_OFFSET_FOLLOWING != 0
    && frame_options
        & (ast::FRAMEOPTION_END_OFFSET_PRECEDING | ast::FRAMEOPTION_END_CURRENT_ROW)
        != 0
{
    yyerror(&yyflocs[(4) - 1], "frame starting from following row cannot have preceding rows");
    YYERROR();
}
let mut out = n1;
out.frame_options = frame_options;
out.end_offset = n2.start_offset;
$$ = Some(out);
}
		;

/*
 * This is used for both frame start and frame end, with output set up on
 * the assumption it's frame start; the frame_extent productions must reject
 * invalid cases.
 */
frame_bound:
			UNBOUNDED PRECEDING
				{

// C: 					WindowDef  *n = makeNode(WindowDef);

// C: 					n->frameOptions = FRAMEOPTION_START_UNBOUNDED_PRECEDING;
// C: 					n->startOffset = NULL;
// C: 					n->endOffset = NULL;
// C: 					$$ = n;

let mut n = Box::<ast::WindowDef>::default();
n.frame_options = ast::FRAMEOPTION_START_UNBOUNDED_PRECEDING;
n.start_offset = Box::new(ast::Node::Empty);
n.end_offset = Box::new(ast::Node::Empty);
$$ = Some(n);
}
			| UNBOUNDED FOLLOWING
				{

// C: 					WindowDef  *n = makeNode(WindowDef);

// C: 					n->frameOptions = FRAMEOPTION_START_UNBOUNDED_FOLLOWING;
// C: 					n->startOffset = NULL;
// C: 					n->endOffset = NULL;
// C: 					$$ = n;

let mut n = Box::<ast::WindowDef>::default();
n.frame_options = ast::FRAMEOPTION_START_UNBOUNDED_FOLLOWING;
n.start_offset = Box::new(ast::Node::Empty);
n.end_offset = Box::new(ast::Node::Empty);
$$ = Some(n);
}
			| CURRENT_P ROW
				{

// C: 					WindowDef  *n = makeNode(WindowDef);

// C: 					n->frameOptions = FRAMEOPTION_START_CURRENT_ROW;
// C: 					n->startOffset = NULL;
// C: 					n->endOffset = NULL;
// C: 					$$ = n;

let mut n = Box::<ast::WindowDef>::default();
n.frame_options = ast::FRAMEOPTION_START_CURRENT_ROW;
n.start_offset = Box::new(ast::Node::Empty);
n.end_offset = Box::new(ast::Node::Empty);
$$ = Some(n);
}
			| a_expr PRECEDING
				{

// C: 					WindowDef  *n = makeNode(WindowDef);

// C: 					n->frameOptions = FRAMEOPTION_START_OFFSET_PRECEDING;
// C: 					n->startOffset = $1;
// C: 					n->endOffset = NULL;
// C: 					$$ = n;

let offset: ast::Node = $1;
let mut n = Box::<ast::WindowDef>::default();
n.frame_options = ast::FRAMEOPTION_START_OFFSET_PRECEDING;
n.start_offset = Box::new(offset);
n.end_offset = Box::new(ast::Node::Empty);
$$ = Some(n);
}
			| a_expr FOLLOWING
				{

// C: 					WindowDef  *n = makeNode(WindowDef);

// C: 					n->frameOptions = FRAMEOPTION_START_OFFSET_FOLLOWING;
// C: 					n->startOffset = $1;
// C: 					n->endOffset = NULL;
// C: 					$$ = n;

let offset: ast::Node = $1;
let mut n = Box::<ast::WindowDef>::default();
n.frame_options = ast::FRAMEOPTION_START_OFFSET_FOLLOWING;
n.start_offset = Box::new(offset);
n.end_offset = Box::new(ast::Node::Empty);
$$ = Some(n);
}
		;

opt_window_exclusion_clause:
			EXCLUDE CURRENT_P ROW	{
// C:  $$ = FRAMEOPTION_EXCLUDE_CURRENT_ROW;
$$ = ast::FRAMEOPTION_EXCLUDE_CURRENT_ROW as i64;
}
			| EXCLUDE GROUP_P		{
// C:  $$ = FRAMEOPTION_EXCLUDE_GROUP;
$$ = ast::FRAMEOPTION_EXCLUDE_GROUP as i64;
}
			| EXCLUDE TIES			{
// C:  $$ = FRAMEOPTION_EXCLUDE_TIES;
$$ = ast::FRAMEOPTION_EXCLUDE_TIES as i64;
}
			| EXCLUDE NO OTHERS		{
// C:  $$ = 0;
$$ = 0;
}
			| /*EMPTY*/				{
// C:  $$ = 0;
$$ = 0;
}
		;


/*
 * Supporting nonterminals for expressions.
 */

/* Explicit row production.
 *
 * SQL99 allows an optional ROW keyword, so we can now do single-element rows
 * without conflicting with the parenthesized a_expr production.  Without the
 * ROW keyword, there must be more than one a_expr inside the parens.
 */
row:		ROW '(' expr_list ')'					{
// C:  $$ = $3;
let items: Vec<ast::Node> = $3;
$$ = items;
}
			| ROW '(' ')'							{
// C:  $$ = NIL;
$$ = Vec::new();
}
			| '(' expr_list ',' a_expr ')'			{
// C:  $$ = lappend($2, $4);
let mut items: Vec<ast::Node> = $2;
let last: ast::Node = $4;
items.push(last);
$$ = items;
}
		;

explicit_row:	ROW '(' expr_list ')'				{
// C:  $$ = $3;
let items: Vec<ast::Node> = $3;
$$ = items;
}
			| ROW '(' ')'							{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

implicit_row:	'(' expr_list ',' a_expr ')'		{
// C:  $$ = lappend($2, $4);
let mut items: Vec<ast::Node> = $2;
let last: ast::Node = $4;
items.push(last);
$$ = items;
}
		;

sub_type:	ANY										{
// C:  $$ = ANY_SUBLINK;
// 第十七片起直译：上游枚举序号经 <ival> 传递（a_expr 消费端还原）。
$$ = ast::SubLinkType::Any.code();
}
			| SOME									{
// C:  $$ = ANY_SUBLINK;
// SOME 与 ANY 同一 SubLink 判别值（上游同）。
$$ = ast::SubLinkType::Any.code();
}
			| ALL									{
// C:  $$ = ALL_SUBLINK;
$$ = ast::SubLinkType::All.code();
}
		;

all_Op:		Op										{
// C:  $$ = $1;
// 第十七片起直译（运算符原文，subquery_Op / any_operator 名列表的单元）。
$$ = $1;
}
			| MathOp								{
// C:  $$ = $1;
// MathOp 也是拼写还原（12 个内建运算符）。
$$ = $1;
}
		;

MathOp:		 '+'									{
// C:  $$ = "+";
// 第十七片起直译（拼写还原）。
$$ = "+".to_string();
}
			| '-'									{
// C:  $$ = "-";
$$ = "-".to_string();
}
			| '*'									{
// C:  $$ = "*";
$$ = "*".to_string();
}
			| '/'									{
// C:  $$ = "/";
$$ = "/".to_string();
}
			| '%'									{
// C:  $$ = "%";
$$ = "%".to_string();
}
			| '^'									{
// C:  $$ = "^";
$$ = "^".to_string();
}
			| '<'									{
// C:  $$ = "<";
$$ = "<".to_string();
}
			| '>'									{
// C:  $$ = ">";
$$ = ">".to_string();
}
			| '='									{
// C:  $$ = "=";
$$ = "=".to_string();
}
			| LESS_EQUALS							{
// C:  $$ = "<=";
$$ = "<=".to_string();
}
			| GREATER_EQUALS						{
// C:  $$ = ">=";
$$ = ">=".to_string();
}
			| NOT_EQUALS							{
// C:  $$ = "<>";
$$ = "<>".to_string();
}
		;

qual_Op:	Op
					{
// C:  $$ = list_make1(makeString($1));
// 第二十二片起直译：与 qual_all_Op/subquery_Op 同形（运算符名列表）。
$$ = vec![ast::Node::String($1)];
}
			| OPERATOR '(' any_operator ')'
					{
// C:  $$ = $3;
// OPERATOR (schema.op) 形态：整段限定名作为运算符名。
$$ = $3;
}
		;

qual_all_Op:
			all_Op
					{
// C:  $$ = list_make1(makeString($1));
// 运算符名列表（单段拼写；第十九片起供 sortby USING 使用）。
$$ = vec![ast::Node::String($1)];
}
			| OPERATOR '(' any_operator ')'
					{
// C:  $$ = $3;
// OPERATOR (schema.op) 形态：整段限定名作为运算符名。
$$ = $3;
}
		;

subquery_Op:
			all_Op
					{
// C:  $$ = list_make1(makeString($1));
// 第十七片起直译：ANY/ALL 子查询/数组的运算符名（A_Expr 同款列表）。
$$ = vec![ast::Node::String($1)];
}
			| OPERATOR '(' any_operator ')'
					{
// C:  $$ = $3;
// OPERATOR (schema.op) 形态：整段限定名作为运算符名。
$$ = $3;
}
			| LIKE
					{
// C:  $$ = list_make1(makeString("~~"));
// LIKE → 内部运算符 `~~`（与 A_Expr Like 同名表）。
$$ = vec![ast::Node::String("~~".to_string())];
}
			| NOT_LA LIKE
					{
// C:  $$ = list_make1(makeString("!~~"));
$$ = vec![ast::Node::String("!~~".to_string())];
}
			| ILIKE
					{
// C:  $$ = list_make1(makeString("~~*"));
$$ = vec![ast::Node::String("~~*".to_string())];
}
			| NOT_LA ILIKE
					{
// C:  $$ = list_make1(makeString("!~~*"));
$$ = vec![ast::Node::String("!~~*".to_string())];
}
/* cannot put SIMILAR TO here, because SIMILAR TO is a hack.
 * the regular expression is preprocessed by a function (similar_to_escape),
 * and the ~ operator for posix regular expressions is used.
 *        x SIMILAR TO y     ->    x ~ similar_to_escape(y)
 * this transformation is made on the fly by the parser upwards.
 * however the SubLink structure which handles any/some/all stuff
 * is not ready for such a thing.
 */
			;

expr_list:	a_expr
				{

// C: 					$$ = list_make1($1);
let expr: ast::Node = $1;
$$ = vec![expr];
}
			| expr_list ',' a_expr
				{

// C: 					$$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
let expr: ast::Node = $3;
list.push(expr);
$$ = list;
}
		;

/* function arguments can have names */
func_arg_list:  func_arg_expr
				{

// C: 					$$ = list_make1($1);

let e: ast::Node = $1;
$$ = vec![e];
}
			| func_arg_list ',' func_arg_expr
				{

// C: 					$$ = lappend($1, $3);

let mut list: Vec<ast::Node> = $1;
let e: ast::Node = $3;
list.push(e);
$$ = list;
}
		;

func_arg_expr:  a_expr
				{

// C: 					$$ = $1;

$$ = $1;
}
			| param_name COLON_EQUALS a_expr
				{

// C: 					NamedArgExpr *na = makeNode(NamedArgExpr);

// C: 					na->name = $1;
// C: 					na->arg = (Expr *) $3;
// C: 					na->argnumber = -1;		/* until determined */
// C: 					na->location = @1;
// C: 					$$ = (Node *) na;

  // 命名实参（NamedArgExpr）未翻译：显式拒绝。
  yyerror(&yyflocs[(2) - 1], "named function arguments are not supported");
  YYERROR();
}
			| param_name EQUALS_GREATER a_expr
				{

// C: 					NamedArgExpr *na = makeNode(NamedArgExpr);

// C: 					na->name = $1;
// C: 					na->arg = (Expr *) $3;
// C: 					na->argnumber = -1;		/* until determined */
// C: 					na->location = @1;
// C: 					$$ = (Node *) na;

  // 命名实参（NamedArgExpr，`=>` 写法）未翻译：显式拒绝。
  yyerror(&yyflocs[(2) - 1], "named function arguments are not supported");
  YYERROR();
}
		;

func_arg_list_opt:	func_arg_list					{
// C:  $$ = $1;
$$ = $1;
}
			| /*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

type_list:	Typename								{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_typnam(&mut yyframe, 1);
}
			| type_list ',' Typename				{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push_typnam(&mut yyframe, 1, 3);
}
		;

array_expr: '[' expr_list ']'
				{

// C: 					$$ = makeAArrayExpr($2, @1);
// 第二十二片起直译：ARRAY[...] 数组字面量（A_ArrayExpr）。
$$ = crate::dialect::pg::actions::array_expr(&mut yyframe, 2, @1.first as i32);
}
			| '[' array_expr_list ']'
				{

// C: 					$$ = makeAArrayExpr($2, @1);
// 嵌套数组：元素是内层 A_ArrayExpr。
$$ = crate::dialect::pg::actions::array_expr(&mut yyframe, 2, @1.first as i32);
}
			| '[' ']'
				{

// C: 					$$ = makeAArrayExpr(NIL, @1);
// 空数组：elements = NIL。
let mut n = ast::AArrayExpr::default();
n.location = @1.first as i32;
$$ = ast::Node::AArrayExpr(Box::new(n));
}
		;

array_expr_list: array_expr							{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| array_expr_list ',' array_expr		{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;


extract_list:
			extract_arg FROM a_expr
				{

// C: 					$$ = list_make2(makeStringConst($1, @1), $3);

let field: String = $1;
let expr: ast::Node = $3;
// makeStringConst(field, @1)：字段名是 A_Const 字符串常量。
let mut c = ast::AConst::default();
c.sval = Some(field);
c.location = @1.first as i32;
$$ = vec![ast::Node::AConst(c), expr];
}
		;

/* Allow delimited string Sconst in extract_arg as an SQL extension.
 * - thomas 2001-04-12
 */
extract_arg:
			IDENT									{
// C:  $$ = $1;
$$ = $1;
}
			| YEAR_P								{
// C:  $$ = "year";
$$ = $1;
}
			| MONTH_P								{
// C:  $$ = "month";
$$ = $1;
}
			| DAY_P									{
// C:  $$ = "day";
$$ = $1;
}
			| HOUR_P								{
// C:  $$ = "hour";
$$ = $1;
}
			| MINUTE_P								{
// C:  $$ = "minute";
$$ = $1;
}
			| SECOND_P								{
// C:  $$ = "second";
$$ = $1;
}
			| Sconst								{
// C:  $$ = $1;
$$ = $1;
}
		;

unicode_normal_form:
			NFC										{
// C:  $$ = "NFC";
// 第十八片放行：规范化形式拼写（<str> 通道；上游原文即大写字面量，
// 经 makeStringConst 进 is_normalized/normalize 实参）。
$$ = "NFC".to_string();
}
			| NFD									{
// C:  $$ = "NFD";
$$ = "NFD".to_string();
}
			| NFKC									{
// C:  $$ = "NFKC";
$$ = "NFKC".to_string();
}
			| NFKD									{
// C:  $$ = "NFKD";
$$ = "NFKD".to_string();
}
		;

/* OVERLAY() arguments */
overlay_list:
			a_expr PLACING a_expr FROM a_expr FOR a_expr
				{

// C: 					/* overlay(A PLACING B FROM C FOR D) is converted to overlay(A, B, C, D) */
// C: 					$$ = list_make4($1, $3, $5, $7);

let a: ast::Node = $1;
let b: ast::Node = $3;
let c: ast::Node = $5;
let d: ast::Node = $7;
$$ = vec![a, b, c, d];
}
			| a_expr PLACING a_expr FROM a_expr
				{

// C: 					/* overlay(A PLACING B FROM C) is converted to overlay(A, B, C) */
// C: 					$$ = list_make3($1, $3, $5);

let a: ast::Node = $1;
let b: ast::Node = $3;
let c: ast::Node = $5;
$$ = vec![a, b, c];
}
		;

/* position_list uses b_expr not a_expr to avoid conflict with general IN */
position_list:
			b_expr IN_P b_expr						{
// C:  $$ = list_make2($3, $1);
// position(A in B) → position(B, A)：实参顺序反转。
let needle: ast::Node = $1;
let haystack: ast::Node = $3;
$$ = vec![haystack, needle];
}
		;

/*
 * SUBSTRING() arguments
 *
 * Note that SQL:1999 has both
 *     text FROM int FOR int
 * and
 *     text FROM pattern FOR escape
 *
 * In the parser we map them both to a call to the substring() function and
 * rely on type resolution to pick the right one.
 *
 * In SQL:2003, the second variant was changed to
 *     text SIMILAR pattern ESCAPE escape
 * We could in theory map that to a different function internally, but
 * since we still support the SQL:1999 version, we don't.  However,
 * ruleutils.c will reverse-list the call in the newer style.
 */
substr_list:
			a_expr FROM a_expr FOR a_expr
				{

// C: 					$$ = list_make3($1, $3, $5);

let s: ast::Node = $1;
let from: ast::Node = $3;
let for_: ast::Node = $5;
$$ = vec![s, from, for_];
}
			| a_expr FOR a_expr FROM a_expr
				{

// C: 					/* not legal per SQL, but might as well allow it */
// C: 					$$ = list_make3($1, $5, $3);

let s: ast::Node = $1;
let from: ast::Node = $5;
let for_: ast::Node = $3;
$$ = vec![s, from, for_];
}
			| a_expr FROM a_expr
				{

// C: 					/*
// C: 					 * Because we aren't restricting data types here, this
// C: 					 * syntax can end up resolving to textregexsubstr().
// C: 					 * We've historically allowed that to happen, so continue
// C: 					 * to accept it.  However, ruleutils.c will reverse-list
// C: 					 * such a call in regular function call syntax.
// C: 					 */
// C: 					$$ = list_make2($1, $3);

let s: ast::Node = $1;
let from: ast::Node = $3;
$$ = vec![s, from];
}
			| a_expr FOR a_expr
				{

// C: 					/* not legal per SQL */

// C: 					/*
// C: 					 * Since there are no cases where this syntax allows
// C: 					 * a textual FOR value, we forcibly cast the argument
// C: 					 * to int4.  The possible matches in pg_proc are
// C: 					 * substring(text,int4) and substring(text,text),
// C: 					 * and we don't want the parser to choose the latter,
// C: 					 * which it is likely to do if the second argument
// C: 					 * is unknown or doesn't have an implicit cast to int4.
// C: 					 */
// C: 					$$ = list_make3($1, makeIntConst(1, -1),
// C: 									makeTypeCast($3,
// C: 												 SystemTypeName("int4"), -1));

let s: ast::Node = $1;
let for_: ast::Node = $3;
// makeIntConst(1, -1) + makeTypeCast(x, SystemTypeName("int4"), -1)：
// 该哨兵形态由 canonical unparse 识别并还原为 `SUBSTRING(s FOR x)`。
$$ = vec![
    s,
    ast::make_int_const(1, -1),
    ast::make_type_cast(for_, ast::system_type_name("int4", -1), -1),
];
}
			| a_expr SIMILAR a_expr ESCAPE a_expr
				{

// C: 					$$ = list_make3($1, $3, $5);

let s: ast::Node = $1;
let pat: ast::Node = $3;
let esc: ast::Node = $5;
$$ = vec![s, pat, esc];
}
		;

trim_list:	a_expr FROM expr_list					{
// C:  $$ = lappend($3, $1);
let chars: ast::Node = $1;
let mut list: Vec<ast::Node> = $3;
list.push(chars);
$$ = list;
}
			| FROM expr_list						{
// C:  $$ = $2;
$$ = $2;
}
			| expr_list								{
// C:  $$ = $1;
$$ = $1;
}
		;

in_expr:	select_with_parens
				{

// C: 					SubLink	   *n = makeNode(SubLink);

// C: 					n->subselect = $1;
// C: 					/* other fields will be filled later */
// C: 					$$ = (Node *) n;

// IN (subquery)：先产出只填 subselect 的 SubLink 占位（与上游一致），
// 其余字段由 `a_expr IN_P in_expr` / `NOT IN` 动作补齐。
let subselect: ast::Node = $1;
let mut n = ast::SubLink::default();
n.subselect = Box::new(subselect);
n.location = -1;
$$ = ast::Node::SubLink(Box::new(n));
}
			| '(' expr_list ')'						{
// C:  $$ = (Node *) $2;
let list: Vec<ast::Node> = $2;
$$ = ast::Node::List(list);
}
		;

/*
 * Define SQL-style CASE clause.
 * - Full specification
 *	CASE WHEN a = b THEN c ... ELSE d END
 * - Implicit argument
 *	CASE a WHEN b THEN c ... ELSE d END
 */
case_expr:	CASE case_arg when_clause_list case_default END_P
				{

// C: 					CaseExpr   *c = makeNode(CaseExpr);

// C: 					c->casetype = InvalidOid; /* not analyzed yet */
// C: 					c->arg = (Expr *) $2;
// C: 					c->args = $3;
// C: 					c->defresult = (Expr *) $4;
// C: 					c->location = @1;
// C: 					$$ = (Node *) c;

let arg: ast::Node = $2;
let args: Vec<ast::Node> = $3;
let defresult: ast::Node = $4;
let mut c = ast::CaseExpr::default();
c.casetype = 0;
c.casecollid = 0;
c.arg = Box::new(arg);
c.args = args;
c.defresult = Box::new(defresult);
c.location = @1.first as i32;
$$ = ast::Node::CaseExpr(Box::new(c));
}
		;

when_clause_list:
			/* There must be at least one */
			when_clause								{
// C:  $$ = list_make1($1);
let arm: ast::Node = $1;
$$ = vec![arm];
}
			| when_clause_list when_clause			{
// C:  $$ = lappend($1, $2);
let mut arms: Vec<ast::Node> = $1;
let arm: ast::Node = $2;
arms.push(arm);
$$ = arms;
}
		;

when_clause:
			WHEN a_expr THEN a_expr
				{

// C: 					CaseWhen   *w = makeNode(CaseWhen);

// C: 					w->expr = (Expr *) $2;
// C: 					w->result = (Expr *) $4;
// C: 					w->location = @1;
// C: 					$$ = (Node *) w;

let cond: ast::Node = $2;
let result: ast::Node = $4;
let mut w = ast::CaseWhen::default();
w.expr = Box::new(cond);
w.result = Box::new(result);
w.location = @1.first as i32;
$$ = ast::Node::CaseWhen(Box::new(w));
}
		;

case_default:
			ELSE a_expr								{
// C:  $$ = $2;
$$ = $2;
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

case_arg:	a_expr									{
// C:  $$ = $1;
$$ = $1;
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

columnref:	ColId
				{

// C: 					$$ = makeColumnRef($1, NIL, @1, yyscanner);
let name: String = $1;
let mut c = ast::ColumnRef::default();
c.fields = vec![ast::Node::String(name)];
c.location = @1.first as i32;
$$ = ast::Node::ColumnRef(c);
}
			| ColId indirection
				{

// C: 					$$ = makeColumnRef($1, $2, @1, yyscanner);
// 第二十二片起直译：makeColumnRef 镜像——无下标全部并入
// ColumnRef.fields；出现 A_Indices 时前段字段留在 ColumnRef、
// 尾段进 A_Indirection（`subscripting is not supported` 门移除）。
match crate::dialect::pg::actions::make_column_ref(&mut yyframe, 1, 2, @1.first as i32) {
    Ok(node) => $$ = node,
    Err(msg) => {
        yyerror(&yyflocs[(1) - 1], msg);
        YYERROR();
    }
}
}
		;

indirection_el:
			'.' attr_name
				{

// C: 					$$ = (Node *) makeString($2);
$$ = ast::Node::String($2);
}
			| '.' '*'
				{

// C: 					$$ = (Node *) makeNode(A_Star);
$$ = ast::Node::AStar;
}
			| '[' a_expr ']'
				{

// C: 					A_Indices *ai = makeNode(A_Indices);

// C: 					ai->is_slice = false;
// C: 					ai->lidx = NULL;
// C: 					ai->uidx = $2;
// C: 					$$ = (Node *) ai;
// 第二十二片起直译：数组下标（A_Indices）。
$$ = crate::dialect::pg::actions::ind_el_subscript(&mut yyframe, 2);
}
			| '[' opt_slice_bound ':' opt_slice_bound ']'
				{

// C: 					A_Indices *ai = makeNode(A_Indices);

// C: 					ai->is_slice = true;
// C: 					ai->lidx = $2;
// C: 					ai->uidx = $4;
// C: 					$$ = (Node *) ai;
// 第二十二片起直译：切片（任一侧可省 = NULL）。
$$ = crate::dialect::pg::actions::ind_el_slice(&mut yyframe, 2, 4);
}
		;

opt_slice_bound:
			a_expr									{
// C:  $$ = $1;
$$ = $1;
}
			| /*EMPTY*/								{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

indirection:
			indirection_el							{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| indirection indirection_el			{
// C:  $$ = lappend($1, $2);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
		;

opt_indirection:
			/*EMPTY*/								{
// C:  $$ = NIL;
$$ = Vec::new();
}
			| opt_indirection indirection_el		{
// C:  $$ = lappend($1, $2);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 2);
}
		;

opt_asymmetric: ASYMMETRIC
			| /*EMPTY*/
		;

/* SQL/JSON support */
json_value_expr:
			a_expr json_format_clause_opt
			{

// C: 				/* formatted_expr will be set during parse-analysis. */
// C: 				$$ = (Node *) makeJsonValueExpr((Expr *) $1, NULL,
// C: 											castNode(JsonFormat, $2));
// 第二十二片起直译：JSON 值表达式（formatted_expr 解析期恒 NULL）。
$$ = crate::dialect::pg::actions::json_value_expr(&mut yyframe, 1, 2);
}
		;

json_format_clause_opt:
			FORMAT_LA JSON json_encoding_clause_opt
				{

// C: 					$$ = (Node *) makeJsonFormat(JS_FORMAT_JSON, $3, @1);
$$ = crate::dialect::pg::actions::json_format_clause(
    ast::JsonEncoding::from_code($3), @1.first as i32);
}
			| /* EMPTY */
				{

// C: 					$$ = (Node *) makeJsonFormat(JS_FORMAT_DEFAULT, JS_ENC_DEFAULT, -1);
// 缺省 FORMAT 是位置 -1 的哨兵节点（上游同）。
$$ = ast::make_json_format(ast::JsonFormatType::Default, ast::JsonEncoding::Default, -1);
}
		;

json_encoding_clause_opt:
			ENCODING name				{
// C:  $$ = makeJsonEncoding($2);
// 大小写不敏感 utf8/utf16/utf32；未知名上游同文案报错。
match ast::make_json_encoding(&$2) {
    Ok(enc) => $$ = enc.code(),
    Err(msg) => {
        yyerror(&yyflocs[(2) - 1], &msg);
        YYERROR();
    }
}
}
			| /* EMPTY */				{
// C:  $$ = JS_ENC_DEFAULT;
$$ = ast::JsonEncoding::Default.code();
}
		;

json_output_clause_opt:
			RETURNING Typename json_format_clause_opt
				{

// C: 					JsonOutput *n = makeNode(JsonOutput);

// C: 					n->typeName = $2;
// C: 					n->returning = makeNode(JsonReturning);
// C: 					n->returning->format = (JsonFormat *) $3;
// C: 					$$ = (Node *) n;
$$ = crate::dialect::pg::actions::json_output(&mut yyframe, 2, 3);
}
			| /* EMPTY */					{
// C:  $$ = NULL;
$$ = ast::Node::Empty;
}
		;

json_predicate_type_constraint:
			JSON							{
// C:  $$ = JS_TYPE_ANY;
$$ = ast::JsonValueType::Any.code();
}
			| JSON VALUE_P				{
// C:  $$ = JS_TYPE_ANY;
$$ = ast::JsonValueType::Any.code();
}
			| JSON ARRAY				{
// C:  $$ = JS_TYPE_ARRAY;
$$ = ast::JsonValueType::Array.code();
}
			| JSON OBJECT_P				{
// C:  $$ = JS_TYPE_OBJECT;
$$ = ast::JsonValueType::Object.code();
}
			| JSON SCALAR				{
// C:  $$ = JS_TYPE_SCALAR;
$$ = ast::JsonValueType::Scalar.code();
}
		;

/* KEYS is a noise word here */
json_key_uniqueness_constraint_opt:
			WITH UNIQUE KEYS			{
// C:  $$ = true;
$$ = true;
}
			| WITH UNIQUE				{
// C:  $$ = true;
$$ = true;
}
			| WITHOUT UNIQUE KEYS			{
// C:  $$ = false;
$$ = false;
}
			| WITHOUT UNIQUE			{
// C:  $$ = false;
$$ = false;
}
			| /* EMPTY */ 			%prec KEYS		{
// C:  $$ = false;
$$ = false;
}
		;

json_name_and_value_list:
			json_name_and_value
				{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| json_name_and_value_list ',' json_name_and_value
				{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

json_name_and_value:
/* Supporting this syntax seems to require major surgery
			KEY c_expr VALUE_P json_value_expr
				{
// C:  $$ = makeJsonKeyValue($2, $4);
  // upstream commented-out arm: intentionally not translated
}
			|
*/
			c_expr VALUE_P json_value_expr
				{
// C:  $$ = makeJsonKeyValue($1, $3);
// 第二十二片起直译：键值对（value 恒为 json_value_expr 产物）。
match ast::make_json_key_value($1, $3) {
    Some(kv) => $$ = kv,
    None => {
        yyerror(&yyflocs[(3) - 1], "internal: JSON key/value shape");
        YYERROR();
    }
}
}
			|
			a_expr ':' json_value_expr
				{
// C:  $$ = makeJsonKeyValue($1, $3);
match ast::make_json_key_value($1, $3) {
    Some(kv) => $$ = kv,
    None => {
        yyerror(&yyflocs[(3) - 1], "internal: JSON key/value shape");
        YYERROR();
    }
}
}
		;

/* empty means false for objects, true for arrays */
json_object_constructor_null_clause_opt:
			NULL_P ON NULL_P				{
// C:  $$ = false;
$$ = false;
}
			| ABSENT ON NULL_P				{
// C:  $$ = true;
$$ = true;
}
			| /* EMPTY */				{
// C:  $$ = false;
$$ = false;
}
		;

json_array_constructor_null_clause_opt:
			NULL_P ON NULL_P					{
// C:  $$ = false;
$$ = false;
}
			| ABSENT ON NULL_P					{
// C:  $$ = true;
$$ = true;
}
			| /* EMPTY */					{
// C:  $$ = true;
$$ = true;
}
		;

json_value_expr_list:
			json_value_expr						{
// C:  $$ = list_make1($1);
$$ = crate::dialect::pg::actions::list1_node(&mut yyframe, 1);
}
			| json_value_expr_list ',' json_value_expr	{
// C:  $$ = lappend($1, $3);
$$ = crate::dialect::pg::actions::list_push(&mut yyframe, 1, 3);
}
		;

json_aggregate_func:
			JSON_OBJECTAGG '('
				json_name_and_value
				json_object_constructor_null_clause_opt
				json_key_uniqueness_constraint_opt
				json_output_clause_opt
			')'
				{

// C: 					JsonObjectAgg *n = makeNode(JsonObjectAgg);

// C: 					n->arg = (JsonKeyValue *) $3;
// C: 					n->absent_on_null = $4;
// C: 					n->unique = $5;
// C: 					n->constructor = makeNode(JsonAggConstructor);
// C: 					n->constructor->output = (JsonOutput *) $6;
// C: 					n->constructor->agg_order = NULL;
// C: 					n->constructor->location = @1;
// C: 					$$ = (Node *) n;
// 第二十二片起直译：JSON_OBJECTAGG（聚合装饰进 JsonAggConstructor）。
let absent: bool = $4;
let unique: bool = $5;
$$ = crate::dialect::pg::actions::json_object_agg(&mut yyframe, 3, absent, unique, 6, @1.first as i32);
}
			| JSON_ARRAYAGG '('
				json_value_expr
				json_array_aggregate_order_by_clause_opt
				json_array_constructor_null_clause_opt
				json_output_clause_opt
			')'
				{

// C: 					JsonArrayAgg *n = makeNode(JsonArrayAgg);

// C: 					n->arg = (JsonValueExpr *) $3;
// C: 					n->absent_on_null = $5;
// C: 					n->constructor = makeNode(JsonAggConstructor);
// C: 					n->constructor->agg_order = $4;
// C: 					n->constructor->output = (JsonOutput *) $6;
// C: 					n->constructor->location = @1;
// C: 					$$ = (Node *) n;
// 第二十二片起直译：JSON_ARRAYAGG（ORDER BY 进 agg_order）。
let absent: bool = $5;
$$ = crate::dialect::pg::actions::json_array_agg(&mut yyframe, 3, 4, absent, 6, @1.first as i32);
}
		;

json_array_aggregate_order_by_clause_opt:
			ORDER BY sortby_list			{
// C:  $$ = $3;
$$ = $3;
}
			| /* EMPTY */					{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

/*****************************************************************************
 *
 *	target list for SELECT
 *
 *****************************************************************************/

opt_target_list: target_list						{
// C:  $$ = $1;
$$ = $1;
}
			| /* EMPTY */							{
// C:  $$ = NIL;
$$ = Vec::new();
}
		;

target_list:
			target_el								{
// C:  $$ = list_make1($1);
$$ = vec![ast::Node::ResTarget(*$1)];
}
			| target_list ',' target_el				{
// C:  $$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
let target: ast::ResTarget = *$3;
list.push(ast::Node::ResTarget(target));
$$ = list;
}
		;

target_el:	a_expr AS ColLabel
				{

// C: 					$$ = makeNode(ResTarget);
// C: 					$$->name = $3;
// C: 					$$->indirection = NIL;
// C: 					$$->val = (Node *) $1;
// C: 					$$->location = @1;
let expr: ast::Node = $1;
let alias: String = $3;
let mut rt = Box::<ast::ResTarget>::default();
rt.name = Some(alias);
rt.val = Box::new(expr);
rt.location = @1.first as i32;
$$ = rt;
}
			| a_expr BareColLabel
				{

// C: 					$$ = makeNode(ResTarget);
// C: 					$$->name = $2;
// C: 					$$->indirection = NIL;
// C: 					$$->val = (Node *) $1;
// C: 					$$->location = @1;
let expr: ast::Node = $1;
let alias: String = $2;
let mut rt = Box::<ast::ResTarget>::default();
rt.name = Some(alias);
rt.val = Box::new(expr);
rt.location = @1.first as i32;
$$ = rt;
}
			| a_expr
				{
// C: 					$$ = makeNode(ResTarget);
// C: 					$$->name = NULL;
// C: 					$$->indirection = NIL;
// C: 					$$->val = (Node *) $1;
// C: 					$$->location = @1;
let mut rt = Box::<ast::ResTarget>::default();
rt.val = Box::new($1);
rt.location = @1.first as i32;
$$ = rt;
}
			| '*'
				{

// C: 					ColumnRef  *n = makeNode(ColumnRef);

// C: 					n->fields = list_make1(makeNode(A_Star));
// C: 					n->location = @1;

// C: 					$$ = makeNode(ResTarget);
// C: 					$$->name = NULL;
// C: 					$$->indirection = NIL;
// C: 					$$->val = (Node *) n;
// C: 					$$->location = @1;
let mut cr = ast::ColumnRef::default();
cr.fields = vec![ast::Node::AStar];
cr.location = @1.first as i32;
let mut rt = Box::<ast::ResTarget>::default();
rt.name = None;
rt.val = Box::new(ast::Node::ColumnRef(cr));
rt.location = @1.first as i32;
$$ = rt;
}
		;


/*****************************************************************************
 *
 *	Names and constants
 *
 *****************************************************************************/

qualified_name_list:
			qualified_name							{
// C:  $$ = list_make1($1);
// 上游 makeRangeVar 置 inh = true（本镜像的 qualified_name 不带该缺省，
// 由消费侧补齐，见 relation_expr / insert_target 同款做法）。
let mut rv = $1;
rv.inh = true;
$$ = vec![ast::Node::RangeVar(*rv)];
}
			| qualified_name_list ',' qualified_name {
// C:  $$ = lappend($1, $3);
let mut list: Vec<ast::Node> = $1;
let mut rv = $3;
rv.inh = true;
list.push(ast::Node::RangeVar(*rv));
$$ = list;
}
		;

/*
 * The production for a qualified relation name has to exactly match the
 * production for a qualified func_name, because in a FROM clause we cannot
 * tell which we are parsing until we see what comes after it ('(' for a
 * func_name, something else for a relation). Therefore we allow 'indirection'
 * which may contain subscripts, and reject that case in the C code.
 */
qualified_name:
			ColId
				{

// C: 					$$ = makeRangeVar(NULL, $1, @1);
let relname: String = $1;
let mut rv = Box::<ast::RangeVar>::default();
rv.relname = relname;
rv.location = @1.first as i32;
$$ = rv;
}
			| ColId indirection
				{

// C: 					$$ = makeRangeVarFromQualifiedName($1, $2, @1, yyscanner);
// C: 					/* 上游 check_qualified_name：下标 / '*' 一律 syntax error */
let name: String = $1;
let indirection: Vec<ast::Node> = $2;
let mut parts: Vec<String> = vec![name];
let mut bad = false;
for f in indirection {
    match f {
        ast::Node::String(s) => parts.push(s),
        // '[' a_expr ']' / '*' 等非 String 元素：上游 check_qualified_name
        // 直接 parser_yyerror("syntax error")；这里同样显式拒绝。
        _ => bad = true,
    }
}
let mut rv = Box::<ast::RangeVar>::default();
rv.location = @1.first as i32;
if bad {
    yyerror(&yyflocs[(1) - 1], "syntax error");
    YYERROR();
}
match parts.len() {
    1 => rv.relname = parts.pop().unwrap_or_default(),
    2 => {
        rv.relname = parts.pop().unwrap_or_default();
        rv.schemaname = Some(parts.pop().unwrap_or_default());
    }
    3 => {
        rv.relname = parts.pop().unwrap_or_default();
        rv.schemaname = Some(parts.pop().unwrap_or_default());
        rv.catalogname = Some(parts.pop().unwrap_or_default());
    }
    _ => {
        // 上游：“improper qualified name (too many dotted names)”
        yyerror(&yyflocs[(1) - 1], "improper qualified name (too many dotted names)");
        YYERROR();
        rv.relname = parts.pop().unwrap_or_default();
    }
}
$$ = rv;
}
		;

name_list:	name
					{
// C:  $$ = list_make1(makeString($1));
let name: String = $1;
$$ = vec![ast::Node::String(name)];
}
			| name_list ',' name
					{
// C:  $$ = lappend($1, makeString($3));
let mut list: Vec<ast::Node> = $1;
let name: String = $3;
list.push(ast::Node::String(name));
$$ = list;
}
		;


name:		ColId									{
// C:  $$ = $1;
$$ = $1;
};

attr_name:	ColLabel								{
// C:  $$ = $1;
$$ = $1;
};

file_name:	Sconst									{
// C:  $$ = $1;
$$ = $1;
};

/*
 * The production for a qualified func_name has to exactly match the
 * production for a qualified columnref, because we cannot tell which we
 * are parsing until we see what comes after it ('(' or Sconst for a func_name,
 * anything else for a columnref).  Therefore we allow 'indirection' which
 * may contain subscripts, and reject that case in the C code.  (If we
 * ever implement SQL99-like methods, such syntax may actually become legal!)
 */
func_name:	type_function_name
					{
// C:  $$ = list_make1(makeString($1));
let name: String = $1;
$$ = vec![ast::Node::String(name)];
}
			| ColId indirection
					{

// C: 						$$ = check_func_name(lcons(makeString($1), $2),
// C: 											 yyscanner);

// check_func_name：所有分量必须是 String（下标 / '*' 会走到这里）。
// 上游报 "syntax error"；span 锚在 indirection 起点。
let first: String = $1;
let ind: Vec<ast::Node> = $2;
if ind.iter().all(|part| matches!(part, ast::Node::String(_))) {
    let mut names: Vec<ast::Node> = Vec::with_capacity(ind.len() + 1);
    names.push(ast::Node::String(first));
    names.extend(ind);
    $$ = names;
} else {
    yyerror(&yyflocs[(2) - 1], "syntax error");
    YYERROR();
}
}
		;


/*
 * Constants
 */
AexprConst: Iconst
				{
// C: 					$$ = makeIntConst($1, @1);
let mut c = ast::AConst::default();
c.ival = $1;
c.location = @1.first as i32;
$$ = ast::Node::AConst(c);
}
			| FCONST
				{

// C: 					$$ = makeFloatConst($1, @1);
$$ = crate::dialect::pg::actions::numeric_float_at(&mut yyframe, 1, false, @1.first as i32);
}
			| Sconst
				{

// C: 					$$ = makeStringConst($1, @1);
let mut c = ast::AConst::default();
c.sval = Some($1);
c.location = @1.first as i32;
$$ = ast::Node::AConst(c);
}
			| BCONST
				{

// C: 					$$ = makeBitStringConst($1, @1);
let mut c = ast::AConst::default();
c.bsval = Some($1);
c.location = @1.first as i32;
$$ = ast::Node::AConst(c);
}
			| XCONST
				{

// C: 					/* This is a bit constant per SQL99:
// C: 					 * Without Feature F511, "BIT data type",
// C: 					 * a <general literal> shall not be a
// C: 					 * <bit string literal> or a <hex string literal>.
// C: 					 */
// C: 					$$ = makeBitStringConst($1, @1);
let mut c = ast::AConst::default();
c.bsval = Some($1);
c.location = @1.first as i32;
$$ = ast::Node::AConst(c);
}
			| func_name Sconst
				{

// C: 					/* generic type 'literal' syntax */
// C: 					TypeName   *t = makeTypeNameFromNameList($1);

// C: 					t->location = @1;
// C: 					$$ = makeStringConstCast($2, @2, t);

// 类型化字面量：类型名按通用 TypeName 文本保留（含限定名 / 用户类型）。
let names: Vec<ast::Node> = $1;
let sval: String = $2;
let t = ast::type_name_from_names(names, @1.first as i32);
$$ = ast::make_string_const_cast(sval, @2.first as i32, t);
}
			| func_name '(' func_arg_list opt_sort_clause ')' Sconst
				{

// C: 					/* generic syntax with a type modifier */
// C: 					TypeName   *t = makeTypeNameFromNameList($1);
// C: 					ListCell   *lc;

// C: 					/*
// C: 					 * We must use func_arg_list and opt_sort_clause in the
// C: 					 * production to avoid reduce/reduce conflicts, but we
// C: 					 * don't actually wish to allow NamedArgExpr in this
// C: 					 * context, nor ORDER BY.
// C: 					 */
// C: 					foreach(lc, $3)
// C: 					{
// C: 						NamedArgExpr *arg = (NamedArgExpr *) lfirst(lc);

// C: 						if (IsA(arg, NamedArgExpr))
// C: 							ereport(ERROR,
// C: 									(errcode(ERRCODE_SYNTAX_ERROR),
// C: 									 errmsg("type modifier cannot have parameter name"),
// C: 									 parser_errposition(arg->location)));
// C: 					}
// C: 					if ($4 != NIL)
// C: 							ereport(ERROR,
// C: 									(errcode(ERRCODE_SYNTAX_ERROR),
// C: 									 errmsg("type modifier cannot have ORDER BY"),
// C: 									 parser_errposition(@4)));

// C: 					t->typmods = $3;
// C: 					t->location = @1;
// C: 					$$ = makeStringConstCast($6, @6, t);

// 带类型修饰符的通用类型化字面量（`text(10) 'x'`）：typmods 直接取参数列表；
// NamedArgExpr 在 func_arg_list 动作里已拒绝，ORDER BY 在此拒绝。
let names: Vec<ast::Node> = $1;
let typmods: Vec<ast::Node> = $3;
let sort: Vec<ast::Node> = $4;
if !sort.is_empty() {
    yyerror(&yyflocs[(4) - 1], "type modifier cannot have ORDER BY");
    YYERROR();
}
let sval: String = $6;
let mut t = ast::type_name_from_names(names, @1.first as i32);
t.typmods = typmods;
$$ = ast::make_string_const_cast(sval, @6.first as i32, t);
}
			| ConstTypename Sconst
				{

// C: 					$$ = makeStringConstCast($2, @2, $1);

let ty: ast::TypeName = *$1;
let sval: String = $2;
$$ = ast::make_string_const_cast(sval, @2.first as i32, ty);
}
			| ConstInterval Sconst opt_interval
				{

// C: 					TypeName   *t = $1;

// C: 					t->typmods = $3;
// C: 					$$ = makeStringConstCast($2, @2, t);

let mut t: ast::TypeName = *$1;
let mods: Vec<ast::Node> = $3;
if !mods.is_empty() {
    yyerror(&yyflocs[(3) - 1], "INTERVAL field qualifiers are not supported");
    YYERROR();
}
let sval: String = $2;
t.typmods = Vec::new();
$$ = ast::make_string_const_cast(sval, @2.first as i32, t);
}
			| ConstInterval '(' Iconst ')' Sconst
				{

// C: 					TypeName   *t = $1;

// C: 					t->typmods = list_make2(makeIntConst(INTERVAL_FULL_RANGE, -1),
// C: 											makeIntConst($3, @3));
// C: 					$$ = makeStringConstCast($5, @5, t);

// 秒精度形态需要 INTERVAL_FULL_RANGE 掩码建模，暂显式拒绝。
yyerror(&yyflocs[(1) - 1], "INTERVAL precision is not supported");
YYERROR();
}
			| TRUE_P
				{

// C: 					$$ = makeBoolAConst(true, @1);
let mut c = ast::AConst::default();
c.bool = Some(true);
c.location = @1.first as i32;
$$ = ast::Node::AConst(c);
}
			| FALSE_P
				{

// C: 					$$ = makeBoolAConst(false, @1);
let mut c = ast::AConst::default();
c.bool = Some(false);
c.location = @1.first as i32;
$$ = ast::Node::AConst(c);
}
			| NULL_P
				{

// C: 					$$ = makeNullAConst(@1);
let mut c = ast::AConst::default();
c.isnull = true;
c.location = @1.first as i32;
$$ = ast::Node::AConst(c);
}
		;

Iconst:		ICONST									{
// C:  $$ = $1;
$$ = $1;
};
Sconst:		SCONST									{
// C:  $$ = $1;
$$ = $1;
};

SignedIconst: Iconst								{
// C:  $$ = $1;
$$ = $1;
}
			| '+' Iconst							{
// C:  $$ = + $2;
$$ = $2;
}
			| '-' Iconst							{
// C:  $$ = - $2;
$$ = -$2;
}
		;

/* Role specifications */
RoleId:		RoleSpec
				{
$$ = match crate::dialect::pg::actions::role_id(&mut yyframe, 1) {
    Ok(role) => role,
    Err(msg) => {
        // 保留角色名：上游同文案（errmsg，parser_errposition）。
        yyerror(&yyflocs[(1) - 1], &msg);
        YYERROR();
        String::new()
    }
};
}
			;

RoleSpec:	NonReservedWord
				{

// C: 					/*
// C: 					 * "public" and "none" are not keywords, but they must
// C: 					 * be treated specially here.
// C: 					 */
// C: 					RoleSpec   *n;

// C: 					if (strcmp($1, "public") == 0)
// C: 					{
// C: 						n = (RoleSpec *) makeRoleSpec(ROLESPEC_PUBLIC, @1);
// C: 						n->roletype = ROLESPEC_PUBLIC;
// C: 					}
// C: 					else if (strcmp($1, "none") == 0)
// C: 					{
// C: 						ereport(ERROR,
// C: 								(errcode(ERRCODE_RESERVED_NAME),
// C: 								 errmsg("role name \"%s\" is reserved",
// C: 										"none"),
// C: 								 parser_errposition(@1)));
// C: 					}
// C: 					else
// C: 					{
// C: 						n = makeRoleSpec(ROLESPEC_CSTRING, @1);
// C: 						n->rolename = pstrdup($1);
// C: 					}
// C: 					$$ = n;

$$ = match crate::dialect::pg::actions::role_spec_word(&mut yyframe, 1, @1.first as i32) {
    Some(n) => n,
    None => {
        // "none" 上游保留名报错（同文案）。
        yyerror(&yyflocs[(1) - 1], "role name \"none\" is reserved");
        YYERROR();
        ast::Node::Empty
    }
};
}
			| CURRENT_ROLE
				{

// C: 					$$ = makeRoleSpec(ROLESPEC_CURRENT_ROLE, @1);

$$ = crate::dialect::pg::actions::role_spec(ast::RoleSpecType::CurrentRole, @1.first as i32);
}
			| CURRENT_USER
				{

// C: 					$$ = makeRoleSpec(ROLESPEC_CURRENT_USER, @1);

$$ = crate::dialect::pg::actions::role_spec(ast::RoleSpecType::CurrentUser, @1.first as i32);
}
			| SESSION_USER
				{

// C: 					$$ = makeRoleSpec(ROLESPEC_SESSION_USER, @1);

$$ = crate::dialect::pg::actions::role_spec(ast::RoleSpecType::SessionUser, @1.first as i32);
}
		;

role_list:	RoleSpec
				{
$$ = crate::dialect::pg::actions::role_list1(&mut yyframe, 1);
}
			| role_list ',' RoleSpec
				{
$$ = crate::dialect::pg::actions::role_list_push(&mut yyframe, 1, 3);
}
		;


/*****************************************************************************
 *
 * PL/pgSQL extensions
 *
 * You'd think a PL/pgSQL "expression" should be just an a_expr, but
 * historically it can include just about anything that can follow SELECT.
 * Therefore the returned struct is a SelectStmt.
 *****************************************************************************/

PLpgSQL_Expr: opt_distinct_clause opt_target_list
			from_clause where_clause
			group_clause having_clause window_clause
			opt_sort_clause opt_select_limit opt_for_locking_clause
				{

// C: 					SelectStmt *n = makeNode(SelectStmt);

// C: 					n->distinctClause = $1;
// C: 					n->targetList = $2;
// C: 					n->fromClause = $3;
// C: 					n->whereClause = $4;
// C: 					n->groupClause = ($5)->list;
// C: 					n->groupDistinct = ($5)->distinct;
// C: 					n->havingClause = $6;
// C: 					n->windowClause = $7;
// C: 					n->sortClause = $8;
// C: 					if ($9)
// C: 					{
// C: 						n->limitOffset = $9->limitOffset;
// C: 						n->limitCount = $9->limitCount;
// C: 						if (!n->sortClause &&
// C: 							$9->limitOption == LIMIT_OPTION_WITH_TIES)
// C: 							ereport(ERROR,
// C: 									(errcode(ERRCODE_SYNTAX_ERROR),
// C: 									 errmsg("WITH TIES cannot be specified without ORDER BY clause")));
// C: 						n->limitOption = $9->limitOption;
// C: 					}
// C: 					n->lockingClause = $10;
// C: 					$$ = (Node *) n;


yyerror(&yyflocs[(1) - 1], "PL/pgSQL expression parser mode is not supported");
YYERROR();
}
		;

/*
 * PL/pgSQL Assignment statement: name opt_indirection := PLpgSQL_Expr
 */

PLAssignStmt: plassign_target opt_indirection plassign_equals PLpgSQL_Expr
				{

// C: 					PLAssignStmt *n = makeNode(PLAssignStmt);

// C: 					n->name = $1;
// C: 					n->indirection = check_indirection($2, yyscanner);
// C: 					/* nnames will be filled by calling production */
// C: 					n->val = (SelectStmt *) $4;
// C: 					n->location = @1;
// C: 					$$ = (Node *) n;


yyerror(&yyflocs[(1) - 1], "PL/pgSQL assignment parser mode is not supported");
YYERROR();
}
		;

plassign_target: ColId							{
// C:  $$ = $1;

yyerror(&yyflocs[(1) - 1], "PL/pgSQL assignment parser mode is not supported");
YYERROR();
}
			| PARAM								{
// C:  $$ = psprintf("$%d", $1);

yyerror(&yyflocs[(1) - 1], "PL/pgSQL assignment parser mode is not supported");
YYERROR();
}
		;

plassign_equals: COLON_EQUALS
			| '='
		;


/*
 * Name classification hierarchy.
 *
 * IDENT is the lexeme returned by the lexer for identifiers that match
 * no known keyword.  In most cases, we can accept certain keywords as
 * names, not only IDENTs.	We prefer to accept as many such keywords
 * as possible to minimize the impact of "reserved words" on programmers.
 * So, we divide names into several possible classes.  The classification
 * is chosen in part to make keywords acceptable as names wherever possible.
 */

/* Column identifier --- names that can be column, table, etc names.
 */
ColId:		IDENT									{
// C:  $$ = $1;
$$ = $1;
}
			| unreserved_keyword					{
// C:  $$ = pstrdup($1);
$$ = $1;
}
			| col_name_keyword						{
// C:  $$ = pstrdup($1);
$$ = $1;
}
		;

/* Type/function identifier --- names that can be type or function names.
 */
type_function_name:	IDENT							{
// C:  $$ = $1;
$$ = $1;
}
			| unreserved_keyword					{
// C:  $$ = pstrdup($1);
$$ = $1;
}
			| type_func_name_keyword				{
// C:  $$ = pstrdup($1);
$$ = $1;
}
		;

/* Any not-fully-reserved word --- these names can be, eg, role names.
 */
NonReservedWord:	IDENT							{
// C:  $$ = $1;
$$ = $1;
}
			| unreserved_keyword					{
// C:  $$ = pstrdup($1);
$$ = $1;
}
			| col_name_keyword						{
// C:  $$ = pstrdup($1);
$$ = $1;
}
			| type_func_name_keyword				{
// C:  $$ = pstrdup($1);
$$ = $1;
}
		;

/* Column label --- allowed labels in "AS" clauses.
 * This presently includes *all* Postgres keywords.
 */
ColLabel:	IDENT									{
// C:  $$ = $1;
$$ = $1;
}
			| unreserved_keyword					{
// C:  $$ = pstrdup($1);
$$ = $1;
}
			| col_name_keyword						{
// C:  $$ = pstrdup($1);
$$ = $1;
}
			| type_func_name_keyword				{
// C:  $$ = pstrdup($1);
$$ = $1;
}
			| reserved_keyword						{
// C:  $$ = pstrdup($1);
$$ = $1;
}
		;

/* Bare column label --- names that can be column labels without writing "AS".
 * This classification is orthogonal to the other keyword categories.
 */
BareColLabel:	IDENT								{
// C:  $$ = $1;
$$ = $1;
}
			| bare_label_keyword					{
// C:  $$ = pstrdup($1);
$$ = $1;
}
		;


/*
 * Keyword category lists.  Generally, every keyword present in
 * the Postgres grammar should appear in exactly one of these lists.
 *
 * Put a new keyword into the first list that it can go into without causing
 * shift or reduce conflicts.  The earlier lists define "less reserved"
 * categories of keywords.
 *
 * Make sure that each keyword's category in kwlist.h matches where
 * it is listed here.  (Someday we may be able to generate these lists and
 * kwlist.h's table from one source of truth.)
 */

/* "Unreserved" keywords --- available for use as any kind of name.
 */
unreserved_keyword:
			  ABORT_P
			| ABSENT
			| ABSOLUTE_P
			| ACCESS
			| ACTION
			| ADD_P
			| ADMIN
			| AFTER
			| AGGREGATE
			| ALSO
			| ALTER
			| ALWAYS
			| ASENSITIVE
			| ASSERTION
			| ASSIGNMENT
			| AT
			| ATOMIC
			| ATTACH
			| ATTRIBUTE
			| BACKWARD
			| BEFORE
			| BEGIN_P
			| BREADTH
			| BY
			| CACHE
			| CALL
			| CALLED
			| CASCADE
			| CASCADED
			| CATALOG_P
			| CHAIN
			| CHARACTERISTICS
			| CHECKPOINT
			| CLASS
			| CLOSE
			| CLUSTER
			| COLUMNS
			| COMMENT
			| COMMENTS
			| COMMIT
			| COMMITTED
			| COMPRESSION
			| CONFIGURATION
			| CONFLICT
			| CONNECTION
			| CONSTRAINTS
			| CONTENT_P
			| CONTINUE_P
			| CONVERSION_P
			| COPY
			| COST
			| CSV
			| CUBE
			| CURRENT_P
			| CURSOR
			| CYCLE
			| DATA_P
			| DATABASE
			| DAY_P
			| DEALLOCATE
			| DECLARE
			| DEFAULTS
			| DEFERRED
			| DEFINER
			| DELETE_P
			| DELIMITER
			| DELIMITERS
			| DEPENDS
			| DEPTH
			| DETACH
			| DICTIONARY
			| DISABLE_P
			| DISCARD
			| DOCUMENT_P
			| DOMAIN_P
			| DOUBLE_P
			| DROP
			| EACH
			| ENABLE_P
			| ENCODING
			| ENCRYPTED
			| ENUM_P
			| ESCAPE
			| EVENT
			| EXCLUDE
			| EXCLUDING
			| EXCLUSIVE
			| EXECUTE
			| EXPLAIN
			| EXPRESSION
			| EXTENSION
			| EXTERNAL
			| FAMILY
			| FILTER
			| FINALIZE
			| FIRST_P
			| FOLLOWING
			| FORCE
			| FORMAT
			| FORWARD
			| FUNCTION
			| FUNCTIONS
			| GENERATED
			| GLOBAL
			| GRANTED
			| GROUPS
			| HANDLER
			| HEADER_P
			| HOLD
			| HOUR_P
			| IDENTITY_P
			| IF_P
			| IMMEDIATE
			| IMMUTABLE
			| IMPLICIT_P
			| IMPORT_P
			| INCLUDE
			| INCLUDING
			| INCREMENT
			| INDENT
			| INDEX
			| INDEXES
			| INHERIT
			| INHERITS
			| INLINE_P
			| INPUT_P
			| INSENSITIVE
			| INSERT
			| INSTEAD
			| INVOKER
			| ISOLATION
			| JSON
			| KEY
			| KEYS
			| LABEL
			| LANGUAGE
			| LARGE_P
			| LAST_P
			| LEAKPROOF
			| LEVEL
			| LISTEN
			| LOAD
			| LOCAL
			| LOCATION
			| LOCK_P
			| LOCKED
			| LOGGED
			| MAPPING
			| MATCH
			| MATCHED
			| MATERIALIZED
			| MAXVALUE
			| MERGE
			| METHOD
			| MINUTE_P
			| MINVALUE
			| MODE
			| MONTH_P
			| MOVE
			| NAME_P
			| NAMES
			| NEW
			| NEXT
			| NFC
			| NFD
			| NFKC
			| NFKD
			| NO
			| NORMALIZED
			| NOTHING
			| NOTIFY
			| NOWAIT
			| NULLS_P
			| OBJECT_P
			| OF
			| OFF
			| OIDS
			| OLD
			| OPERATOR
			| OPTION
			| OPTIONS
			| ORDINALITY
			| OTHERS
			| OVER
			| OVERRIDING
			| OWNED
			| OWNER
			| PARALLEL
			| PARAMETER
			| PARSER
			| PARTIAL
			| PARTITION
			| PASSING
			| PASSWORD
			| PLANS
			| POLICY
			| PRECEDING
			| PREPARE
			| PREPARED
			| PRESERVE
			| PRIOR
			| PRIVILEGES
			| PROCEDURAL
			| PROCEDURE
			| PROCEDURES
			| PROGRAM
			| PUBLICATION
			| QUOTE
			| RANGE
			| READ
			| REASSIGN
			| RECHECK
			| RECURSIVE
			| REF_P
			| REFERENCING
			| REFRESH
			| REINDEX
			| RELATIVE_P
			| RELEASE
			| RENAME
			| REPEATABLE
			| REPLACE
			| REPLICA
			| RESET
			| RESTART
			| RESTRICT
			| RETURN
			| RETURNS
			| REVOKE
			| ROLE
			| ROLLBACK
			| ROLLUP
			| ROUTINE
			| ROUTINES
			| ROWS
			| RULE
			| SAVEPOINT
			| SCALAR
			| SCHEMA
			| SCHEMAS
			| SCROLL
			| SEARCH
			| SECOND_P
			| SECURITY
			| SEQUENCE
			| SEQUENCES
			| SERIALIZABLE
			| SERVER
			| SESSION
			| SET
			| SETS
			| SHARE
			| SHOW
			| SIMPLE
			| SKIP
			| SNAPSHOT
			| SQL_P
			| STABLE
			| STANDALONE_P
			| START
			| STATEMENT
			| STATISTICS
			| STDIN
			| STDOUT
			| STORAGE
			| STORED
			| STRICT_P
			| STRIP_P
			| SUBSCRIPTION
			| SUPPORT
			| SYSID
			| SYSTEM_P
			| TABLES
			| TABLESPACE
			| TEMP
			| TEMPLATE
			| TEMPORARY
			| TEXT_P
			| TIES
			| TRANSACTION
			| TRANSFORM
			| TRIGGER
			| TRUNCATE
			| TRUSTED
			| TYPE_P
			| TYPES_P
			| UESCAPE
			| UNBOUNDED
			| UNCOMMITTED
			| UNENCRYPTED
			| UNKNOWN
			| UNLISTEN
			| UNLOGGED
			| UNTIL
			| UPDATE
			| VACUUM
			| VALID
			| VALIDATE
			| VALIDATOR
			| VALUE_P
			| VARYING
			| VERSION_P
			| VIEW
			| VIEWS
			| VOLATILE
			| WHITESPACE_P
			| WITHIN
			| WITHOUT
			| WORK
			| WRAPPER
			| WRITE
			| XML_P
			| YEAR_P
			| YES_P
			| ZONE
		;

/* Column identifier --- keywords that can be column, table, etc names.
 *
 * Many of these keywords will in fact be recognized as type or function
 * names too; but they have special productions for the purpose, and so
 * can't be treated as "generic" type or function names.
 *
 * The type names appearing here are not usable as function names
 * because they can be followed by '(' in typename productions, which
 * looks too much like a function call for an LR(1) parser.
 */
col_name_keyword:
			  BETWEEN
			| BIGINT
			| BIT
			| BOOLEAN_P
			| CHAR_P
			| CHARACTER
			| COALESCE
			| DEC
			| DECIMAL_P
			| EXISTS
			| EXTRACT
			| FLOAT_P
			| GREATEST
			| GROUPING
			| INOUT
			| INT_P
			| INTEGER
			| INTERVAL
			| JSON_ARRAY
			| JSON_ARRAYAGG
			| JSON_OBJECT
			| JSON_OBJECTAGG
			| LEAST
			| NATIONAL
			| NCHAR
			| NONE
			| NORMALIZE
			| NULLIF
			| NUMERIC
			| OUT_P
			| OVERLAY
			| POSITION
			| PRECISION
			| REAL
			| ROW
			| SETOF
			| SMALLINT
			| SUBSTRING
			| TIME
			| TIMESTAMP
			| TREAT
			| TRIM
			| VALUES
			| VARCHAR
			| XMLATTRIBUTES
			| XMLCONCAT
			| XMLELEMENT
			| XMLEXISTS
			| XMLFOREST
			| XMLNAMESPACES
			| XMLPARSE
			| XMLPI
			| XMLROOT
			| XMLSERIALIZE
			| XMLTABLE
		;

/* Type/function identifier --- keywords that can be type or function names.
 *
 * Most of these are keywords that are used as operators in expressions;
 * in general such keywords can't be column names because they would be
 * ambiguous with variables, but they are unambiguous as function identifiers.
 *
 * Do not include POSITION, SUBSTRING, etc here since they have explicit
 * productions in a_expr to support the goofy SQL9x argument syntax.
 * - thomas 2000-11-28
 */
type_func_name_keyword:
			  AUTHORIZATION
			| BINARY
			| COLLATION
			| CONCURRENTLY
			| CROSS
			| CURRENT_SCHEMA
			| FREEZE
			| FULL
			| ILIKE
			| INNER_P
			| IS
			| ISNULL
			| JOIN
			| LEFT
			| LIKE
			| NATURAL
			| NOTNULL
			| OUTER_P
			| OVERLAPS
			| RIGHT
			| SIMILAR
			| TABLESAMPLE
			| VERBOSE
		;

/* Reserved keyword --- these keywords are usable only as a ColLabel.
 *
 * Keywords appear here if they could not be distinguished from variable,
 * type, or function names in some contexts.  Don't put things here unless
 * forced to.
 */
reserved_keyword:
			  ALL
			| ANALYSE
			| ANALYZE
			| AND
			| ANY
			| ARRAY
			| AS
			| ASC
			| ASYMMETRIC
			| BOTH
			| CASE
			| CAST
			| CHECK
			| COLLATE
			| COLUMN
			| CONSTRAINT
			| CREATE
			| CURRENT_CATALOG
			| CURRENT_DATE
			| CURRENT_ROLE
			| CURRENT_TIME
			| CURRENT_TIMESTAMP
			| CURRENT_USER
			| DEFAULT
			| DEFERRABLE
			| DESC
			| DISTINCT
			| DO
			| ELSE
			| END_P
			| EXCEPT
			| FALSE_P
			| FETCH
			| FOR
			| FOREIGN
			| FROM
			| GRANT
			| GROUP_P
			| HAVING
			| IN_P
			| INITIALLY
			| INTERSECT
			| INTO
			| LATERAL_P
			| LEADING
			| LIMIT
			| LOCALTIME
			| LOCALTIMESTAMP
			| NOT
			| NULL_P
			| OFFSET
			| ON
			| ONLY
			| OR
			| ORDER
			| PLACING
			| PRIMARY
			| REFERENCES
			| RETURNING
			| SELECT
			| SESSION_USER
			| SOME
			| SYMMETRIC
			| SYSTEM_USER
			| TABLE
			| THEN
			| TO
			| TRAILING
			| TRUE_P
			| UNION
			| UNIQUE
			| USER
			| USING
			| VARIADIC
			| WHEN
			| WHERE
			| WINDOW
			| WITH
		;

/*
 * While all keywords can be used as column labels when preceded by AS,
 * not all of them can be used as a "bare" column label without AS.
 * Those that can be used as a bare label must be listed here,
 * in addition to appearing in one of the category lists above.
 *
 * Always add a new keyword to this list if possible.  Mark it BARE_LABEL
 * in kwlist.h if it is included here, or AS_LABEL if it is not.
 */
bare_label_keyword:
			  ABORT_P
			| ABSENT
			| ABSOLUTE_P
			| ACCESS
			| ACTION
			| ADD_P
			| ADMIN
			| AFTER
			| AGGREGATE
			| ALL
			| ALSO
			| ALTER
			| ALWAYS
			| ANALYSE
			| ANALYZE
			| AND
			| ANY
			| ASC
			| ASENSITIVE
			| ASSERTION
			| ASSIGNMENT
			| ASYMMETRIC
			| AT
			| ATOMIC
			| ATTACH
			| ATTRIBUTE
			| AUTHORIZATION
			| BACKWARD
			| BEFORE
			| BEGIN_P
			| BETWEEN
			| BIGINT
			| BINARY
			| BIT
			| BOOLEAN_P
			| BOTH
			| BREADTH
			| BY
			| CACHE
			| CALL
			| CALLED
			| CASCADE
			| CASCADED
			| CASE
			| CAST
			| CATALOG_P
			| CHAIN
			| CHARACTERISTICS
			| CHECK
			| CHECKPOINT
			| CLASS
			| CLOSE
			| CLUSTER
			| COALESCE
			| COLLATE
			| COLLATION
			| COLUMN
			| COLUMNS
			| COMMENT
			| COMMENTS
			| COMMIT
			| COMMITTED
			| COMPRESSION
			| CONCURRENTLY
			| CONFIGURATION
			| CONFLICT
			| CONNECTION
			| CONSTRAINT
			| CONSTRAINTS
			| CONTENT_P
			| CONTINUE_P
			| CONVERSION_P
			| COPY
			| COST
			| CROSS
			| CSV
			| CUBE
			| CURRENT_P
			| CURRENT_CATALOG
			| CURRENT_DATE
			| CURRENT_ROLE
			| CURRENT_SCHEMA
			| CURRENT_TIME
			| CURRENT_TIMESTAMP
			| CURRENT_USER
			| CURSOR
			| CYCLE
			| DATA_P
			| DATABASE
			| DEALLOCATE
			| DEC
			| DECIMAL_P
			| DECLARE
			| DEFAULT
			| DEFAULTS
			| DEFERRABLE
			| DEFERRED
			| DEFINER
			| DELETE_P
			| DELIMITER
			| DELIMITERS
			| DEPENDS
			| DEPTH
			| DESC
			| DETACH
			| DICTIONARY
			| DISABLE_P
			| DISCARD
			| DISTINCT
			| DO
			| DOCUMENT_P
			| DOMAIN_P
			| DOUBLE_P
			| DROP
			| EACH
			| ELSE
			| ENABLE_P
			| ENCODING
			| ENCRYPTED
			| END_P
			| ENUM_P
			| ESCAPE
			| EVENT
			| EXCLUDE
			| EXCLUDING
			| EXCLUSIVE
			| EXECUTE
			| EXISTS
			| EXPLAIN
			| EXPRESSION
			| EXTENSION
			| EXTERNAL
			| EXTRACT
			| FALSE_P
			| FAMILY
			| FINALIZE
			| FIRST_P
			| FLOAT_P
			| FOLLOWING
			| FORCE
			| FOREIGN
			| FORMAT
			| FORWARD
			| FREEZE
			| FULL
			| FUNCTION
			| FUNCTIONS
			| GENERATED
			| GLOBAL
			| GRANTED
			| GREATEST
			| GROUPING
			| GROUPS
			| HANDLER
			| HEADER_P
			| HOLD
			| IDENTITY_P
			| IF_P
			| ILIKE
			| IMMEDIATE
			| IMMUTABLE
			| IMPLICIT_P
			| IMPORT_P
			| IN_P
			| INCLUDE
			| INCLUDING
			| INCREMENT
			| INDENT
			| INDEX
			| INDEXES
			| INHERIT
			| INHERITS
			| INITIALLY
			| INLINE_P
			| INNER_P
			| INOUT
			| INPUT_P
			| INSENSITIVE
			| INSERT
			| INSTEAD
			| INT_P
			| INTEGER
			| INTERVAL
			| INVOKER
			| IS
			| ISOLATION
			| JOIN
			| JSON
			| JSON_ARRAY
			| JSON_ARRAYAGG
			| JSON_OBJECT
			| JSON_OBJECTAGG
			| KEY
			| KEYS
			| LABEL
			| LANGUAGE
			| LARGE_P
			| LAST_P
			| LATERAL_P
			| LEADING
			| LEAKPROOF
			| LEAST
			| LEFT
			| LEVEL
			| LIKE
			| LISTEN
			| LOAD
			| LOCAL
			| LOCALTIME
			| LOCALTIMESTAMP
			| LOCATION
			| LOCK_P
			| LOCKED
			| LOGGED
			| MAPPING
			| MATCH
			| MATCHED
			| MATERIALIZED
			| MAXVALUE
			| MERGE
			| METHOD
			| MINVALUE
			| MODE
			| MOVE
			| NAME_P
			| NAMES
			| NATIONAL
			| NATURAL
			| NCHAR
			| NEW
			| NEXT
			| NFC
			| NFD
			| NFKC
			| NFKD
			| NO
			| NONE
			| NORMALIZE
			| NORMALIZED
			| NOT
			| NOTHING
			| NOTIFY
			| NOWAIT
			| NULL_P
			| NULLIF
			| NULLS_P
			| NUMERIC
			| OBJECT_P
			| OF
			| OFF
			| OIDS
			| OLD
			| ONLY
			| OPERATOR
			| OPTION
			| OPTIONS
			| OR
			| ORDINALITY
			| OTHERS
			| OUT_P
			| OUTER_P
			| OVERLAY
			| OVERRIDING
			| OWNED
			| OWNER
			| PARALLEL
			| PARAMETER
			| PARSER
			| PARTIAL
			| PARTITION
			| PASSING
			| PASSWORD
			| PLACING
			| PLANS
			| POLICY
			| POSITION
			| PRECEDING
			| PREPARE
			| PREPARED
			| PRESERVE
			| PRIMARY
			| PRIOR
			| PRIVILEGES
			| PROCEDURAL
			| PROCEDURE
			| PROCEDURES
			| PROGRAM
			| PUBLICATION
			| QUOTE
			| RANGE
			| READ
			| REAL
			| REASSIGN
			| RECHECK
			| RECURSIVE
			| REF_P
			| REFERENCES
			| REFERENCING
			| REFRESH
			| REINDEX
			| RELATIVE_P
			| RELEASE
			| RENAME
			| REPEATABLE
			| REPLACE
			| REPLICA
			| RESET
			| RESTART
			| RESTRICT
			| RETURN
			| RETURNS
			| REVOKE
			| RIGHT
			| ROLE
			| ROLLBACK
			| ROLLUP
			| ROUTINE
			| ROUTINES
			| ROW
			| ROWS
			| RULE
			| SAVEPOINT
			| SCALAR
			| SCHEMA
			| SCHEMAS
			| SCROLL
			| SEARCH
			| SECURITY
			| SELECT
			| SEQUENCE
			| SEQUENCES
			| SERIALIZABLE
			| SERVER
			| SESSION
			| SESSION_USER
			| SET
			| SETOF
			| SETS
			| SHARE
			| SHOW
			| SIMILAR
			| SIMPLE
			| SKIP
			| SMALLINT
			| SNAPSHOT
			| SOME
			| SQL_P
			| STABLE
			| STANDALONE_P
			| START
			| STATEMENT
			| STATISTICS
			| STDIN
			| STDOUT
			| STORAGE
			| STORED
			| STRICT_P
			| STRIP_P
			| SUBSCRIPTION
			| SUBSTRING
			| SUPPORT
			| SYMMETRIC
			| SYSID
			| SYSTEM_P
			| SYSTEM_USER
			| TABLE
			| TABLES
			| TABLESAMPLE
			| TABLESPACE
			| TEMP
			| TEMPLATE
			| TEMPORARY
			| TEXT_P
			| THEN
			| TIES
			| TIME
			| TIMESTAMP
			| TRAILING
			| TRANSACTION
			| TRANSFORM
			| TREAT
			| TRIGGER
			| TRIM
			| TRUE_P
			| TRUNCATE
			| TRUSTED
			| TYPE_P
			| TYPES_P
			| UESCAPE
			| UNBOUNDED
			| UNCOMMITTED
			| UNENCRYPTED
			| UNIQUE
			| UNKNOWN
			| UNLISTEN
			| UNLOGGED
			| UNTIL
			| UPDATE
			| USER
			| USING
			| VACUUM
			| VALID
			| VALIDATE
			| VALIDATOR
			| VALUE_P
			| VALUES
			| VARCHAR
			| VARIADIC
			| VERBOSE
			| VERSION_P
			| VIEW
			| VIEWS
			| VOLATILE
			| WHEN
			| WHITESPACE_P
			| WORK
			| WRAPPER
			| WRITE
			| XML_P
			| XMLATTRIBUTES
			| XMLCONCAT
			| XMLELEMENT
			| XMLEXISTS
			| XMLFOREST
			| XMLNAMESPACES
			| XMLPARSE
			| XMLPI
			| XMLROOT
			| XMLSERIALIZE
			| XMLTABLE
			| YES_P
			| ZONE
		;


// 原 epilogue 为消费者语言代码（已摘除至 grammar/pg/adapted/gram_adapt.y.epilogue），按需手译。
