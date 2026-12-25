//! Reading the catalog and the trees below it.

use std::collections::HashSet;

use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::hayro_syntax::object::{Array, Dict, MaybeRef, Name, Object};

/// The dictionary everything starts from.
pub(crate) fn catalog(pdf: &Pdf) -> Option<Dict<'_>> {
    pdf.xref().get::<Dict<'_>>(pdf.xref().root_id())
}

pub(crate) fn name(dict: &Dict<'_>, key: &[u8]) -> Option<Vec<u8>> {
    dict.get::<Name<'_>>(key).map(|name| name.as_ref().to_vec())
}

/// The pairs of a name tree (`leaf` is "Names") or a number tree ("Nums"), in the order of the
/// tree. A node is read once, so a tree that bites its tail comes to an end.
pub(crate) fn pairs<'a>(pdf: &'a Pdf, root: Dict<'a>, leaf: &[u8]) -> Vec<(Object<'a>, Object<'a>)> {
    let mut seen = HashSet::new();
    let mut pairs = Vec::new();
    let mut nodes = vec![root];
    while let Some(node) = nodes.pop() {
        let mut items = node.get::<Array<'_>>(leaf).unwrap_or_default().iter::<Object<'_>>();
        while let (Some(key), Some(value)) = (items.next(), items.next()) {
            pairs.push((key, value));
        }
        let kids: Vec<Dict<'_>> = node
            .get::<Array<'_>>(b"Kids")
            .unwrap_or_default()
            .raw_iter()
            .filter_map(|kid| match kid {
                MaybeRef::Ref(reference) if seen.insert(reference) => {
                    pdf.xref().get::<Dict<'_>>(reference.into())
                }
                _ => None,
            })
            .collect();
        nodes.extend(kids.into_iter().rev());
    }
    pairs
}
