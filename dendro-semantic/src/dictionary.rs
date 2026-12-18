//! Reference dictionary / code-table runtime: lookup, enabled/order filtering,
//! hierarchy traversal and localized label resolution.

use std::sync::Arc;

use dendro_aef::semantic::{DictionaryDef, DictionaryItemDef, SemanticCatalogSnapshot};

use crate::error::{SemanticError, SemanticResult};

fn dict_err(message: impl Into<String>) -> SemanticError {
    SemanticError::new("semantic_dictionary", message)
}

/// Reference runtime over compiled [`DictionaryDef`] declarations.
#[derive(Debug, Clone)]
pub struct DictionaryRuntime {
    snapshot: Arc<SemanticCatalogSnapshot>,
}

impl DictionaryRuntime {
    pub fn new(snapshot: SemanticCatalogSnapshot) -> Self {
        Self {
            snapshot: Arc::new(snapshot),
        }
    }

    pub fn from_arc(snapshot: Arc<SemanticCatalogSnapshot>) -> Self {
        Self { snapshot }
    }

    pub fn snapshot(&self) -> &SemanticCatalogSnapshot {
        &self.snapshot
    }

    pub fn dictionary(&self, dictionary_id: &str) -> SemanticResult<&DictionaryDef> {
        self.snapshot.dictionary(dictionary_id).ok_or_else(|| {
            dict_err(format!(
                "dictionary `{dictionary_id}` does not exist in snapshot"
            ))
        })
    }

    pub fn dictionaries(&self) -> Vec<&DictionaryDef> {
        self.snapshot.dictionaries.values().collect()
    }

    /// Resolve one item by code (case-insensitive); disabled items still
    /// resolve for label/history inspection.
    pub fn resolve_item(
        &self,
        dictionary_id: &str,
        code: &str,
    ) -> SemanticResult<&DictionaryItemDef> {
        let dictionary = self.dictionary(dictionary_id)?;
        dictionary.item(code).ok_or_else(|| {
            dict_err(format!(
                "dictionary `{}` has no item `{code}`",
                dictionary.id
            ))
        })
    }

    /// Validate that `code` exists (and is enabled when `require_enabled`).
    pub fn validate_code(
        &self,
        dictionary_id: &str,
        code: &str,
        require_enabled: bool,
    ) -> SemanticResult<&DictionaryItemDef> {
        let item = self.resolve_item(dictionary_id, code)?;
        if require_enabled && !item.enabled {
            return Err(dict_err(format!(
                "dictionary `{dictionary_id}` item `{}` is disabled",
                item.code
            )));
        }
        Ok(item)
    }

    pub fn dictionary_label(
        &self,
        dictionary_id: &str,
        locale: &str,
    ) -> SemanticResult<Option<String>> {
        Ok(self.dictionary(dictionary_id)?.localized_label(locale))
    }

    pub fn item_label(
        &self,
        dictionary_id: &str,
        code: &str,
        locale: &str,
    ) -> SemanticResult<Option<String>> {
        Ok(self
            .resolve_item(dictionary_id, code)?
            .localized_label(locale))
    }

    pub fn enabled_items(&self, dictionary_id: &str) -> SemanticResult<Vec<&DictionaryItemDef>> {
        Ok(self.dictionary(dictionary_id)?.enabled_items())
    }

    /// Enabled direct children of `parent` (`None` returns root items), sorted
    /// by `(sort_order, code)`.
    pub fn children(
        &self,
        dictionary_id: &str,
        parent: Option<&str>,
    ) -> SemanticResult<Vec<&DictionaryItemDef>> {
        let dictionary = self.dictionary(dictionary_id)?;
        let parent_canonical = match parent {
            None => None,
            Some(parent) => Some(
                dictionary
                    .item(parent)
                    .ok_or_else(|| {
                        dict_err(format!(
                            "dictionary `{}` has no parent item `{parent}`",
                            dictionary.id
                        ))
                    })?
                    .code
                    .clone(),
            ),
        };
        let mut items: Vec<&DictionaryItemDef> = dictionary
            .enabled_items()
            .into_iter()
            .filter(|item| match (&parent_canonical, &item.parent) {
                (None, None) => true,
                (Some(parent), Some(item_parent)) => item_parent == parent,
                _ => false,
            })
            .collect();
        items.sort_by(|left, right| {
            (left.sort_order, left.code.as_str()).cmp(&(right.sort_order, right.code.as_str()))
        });
        Ok(items)
    }

    /// Ancestor chain from the root down to the item's parent.
    pub fn ancestors(
        &self,
        dictionary_id: &str,
        code: &str,
    ) -> SemanticResult<Vec<&DictionaryItemDef>> {
        let dictionary = self.dictionary(dictionary_id)?;
        let mut current = dictionary.item(code).ok_or_else(|| {
            dict_err(format!(
                "dictionary `{}` has no item `{code}`",
                dictionary.id
            ))
        })?;
        let mut chain = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        while let Some(parent_code) = &current.parent {
            if !seen.insert(parent_code.clone()) {
                return Err(dict_err(format!(
                    "dictionary `{dictionary_id}` parent cycle at `{parent_code}`"
                )));
            }
            let parent = dictionary.item(parent_code).ok_or_else(|| {
                dict_err(format!(
                    "dictionary `{dictionary_id}` item `{}` references missing parent `{parent_code}`",
                    current.code
                ))
            })?;
            chain.push(parent);
            current = parent;
        }
        chain.reverse();
        Ok(chain)
    }
}
