//! No type of hayro may show in the public side of the crate that reads PDFs with it.
//!
//! Reads the source as Rust: every `pub` item up to its body, with the names under which hayro was
//! imported. A name that hayro and the crate itself both use is taken as the crate's own where it
//! comes from another file. Code made by macros cannot be read this way, so a macro with `pub` in it
//! is refused, and so is `include!`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use syn::buffer::{Cursor, TokenBuffer};
use syn::visit::{Visit, visit_path};
use syn::{Fields, Generics, ImplItem, Item, ItemImpl, Macro, Path, TraitItem, Type, UseTree, Visibility};

type Names = BTreeSet<String>;

/// Checks the files of the crate, each with its text.
pub fn check(sources: &[(PathBuf, String)]) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    for (path, text) in sources {
        let place = path.display().to_string();
        files.push((place, syn::parse_file(text).map_err(|error| format!("{}: {error}", path.display()))?));
    }
    let files: Vec<(&str, Vec<&Item>)> =
        files.iter().map(|(place, file)| (place.as_str(), flat(&file.items))).collect();
    let own = Own::of(files.iter().flat_map(|(_, items)| items));
    // What one file imports another can take from it, so go on until no name is added.
    let mut shared = Names::new();
    loop {
        let before = shared.len();
        for (_, items) in &files {
            let names = Scope::of(items, &shared).names;
            shared.extend(names.into_iter().filter(|name| !own.all.contains(name)));
        }
        if shared.len() == before {
            break;
        }
    }
    let mut violations = Vec::new();
    for (place, items) in &files {
        let scope = Scope::of(items, &shared);
        for item in items {
            let shown = scope.shown(item, &own.hidden);
            violations.extend(shown.iter().map(|what| format!("{place}: hayro shows in public: {what}")));
            violations.extend(unseen(item).iter().map(|what| format!("{place}: {what}")));
        }
    }
    Ok(violations)
}

/// All items, those of inline modules too, without modules for tests.
fn flat(items: &[Item]) -> Vec<&Item> {
    let mut all = Vec::new();
    for item in items {
        all.push(item);
        if let Item::Mod(module) = item
            && let Some((_, inner)) = &module.content
            && !module.attrs.iter().any(|attribute| {
                attribute.path().is_ident("cfg")
                    && attribute.meta.require_list().is_ok_and(|list| list.tokens.to_string() == "test")
            })
        {
            all.extend(flat(inner));
        }
    }
    all
}

/// Macros, defined or called, that may make public items. Those in a module are items of their own.
fn unseen(item: &Item) -> Vec<String> {
    let mut macros = Macros::default();
    if !matches!(item, Item::Mod(_)) {
        macros.visit_item(item);
    }
    macros.found
}

#[derive(Default)]
struct Macros {
    found: Vec<String>,
}

impl<'ast> Visit<'ast> for Macros {
    fn visit_macro(&mut self, called: &'ast Macro) {
        let name = called.path.segments.last().map(|part| part.ident.to_string()).unwrap_or_default();
        if name == "include" {
            self.found.push("include! hides code from this check".into());
        } else if has_pub(TokenBuffer::new2(called.tokens.clone()).begin()) {
            self.found.push(format!("`pub` in {name}!, write public items without macros"));
        }
    }
}

fn has_pub(mut cursor: Cursor<'_>) -> bool {
    while !cursor.eof() {
        if let Some((inside, _, _, rest)) = cursor.any_group() {
            if has_pub(inside) {
                return true;
            }
            cursor = rest;
        } else if let Some((name, rest)) = cursor.ident() {
            if name == "pub" {
                return true;
            }
            cursor = rest;
        } else if let Some((_, rest)) = cursor.token_tree() {
            cursor = rest;
        } else {
            return false;
        }
    }
    false
}

/// What the crate itself defines.
#[derive(Default)]
struct Own {
    /// Types, traits and modules
    all: Names,
    /// Types that are not `pub`
    hidden: Names,
}

impl Own {
    fn of<'a>(items: impl Iterator<Item = &'a &'a Item>) -> Self {
        let (mut own, mut public) = (Self::default(), Names::new());
        for item in items {
            let (name, vis) = match item {
                Item::Struct(item) => (&item.ident, &item.vis),
                Item::Enum(item) => (&item.ident, &item.vis),
                Item::Union(item) => (&item.ident, &item.vis),
                Item::Trait(item) => (&item.ident, &item.vis),
                Item::Mod(item) => (&item.ident, &item.vis),
                _ => continue,
            };
            own.all.insert(name.to_string());
            if is_public(vis) { &mut public } else { &mut own.hidden }.insert(name.to_string());
        }
        own.hidden.retain(|name| !public.contains(name));
        own
    }
}

const fn is_public(vis: &Visibility) -> bool {
    matches!(vis, Visibility::Public(_))
}

/// The names in a file that stand for something of hayro.
struct Scope<'a> {
    names: Names,
    /// Names of hayro that some file of the crate has
    shared: &'a Names,
}

impl<'a> Scope<'a> {
    fn of(items: &[&Item], shared: &'a Names) -> Self {
        let mut scope = Self { names: Names::new(), shared };
        loop {
            let before = scope.names.len();
            for item in items {
                scope.learn(item);
            }
            if scope.names.len() == before {
                return scope;
            }
        }
    }

    fn learn(&mut self, item: &Item) {
        match item {
            Item::Use(item) => {
                for (path, name) in imports(&item.tree) {
                    if !self.is_hayro(&path) {
                        continue;
                    }
                    if name == "*" {
                        self.names.extend(self.shared.iter().cloned());
                    } else {
                        self.names.insert(name);
                    }
                }
            }
            Item::ExternCrate(item) => {
                if let Some((_, name)) = &item.rename
                    && self.is_hayro(&[item.ident.to_string()])
                {
                    self.names.insert(name.to_string());
                }
            }
            Item::Type(item) if !self.within(|seen| seen.visit_type(&item.ty)).is_empty() => {
                self.names.insert(item.ident.to_string());
            }
            _ => {}
        }
    }

    fn is_hayro(&self, path: &[String]) -> bool {
        let Some(first) = path.first() else { return false };
        let first = first.trim_start_matches("r#");
        if ["crate", "self", "super"].contains(&first) {
            return path.iter().any(|part| part == "*" || self.shared.contains(part));
        }
        first == "hayro" || first.starts_with("hayro_") || self.names.contains(first)
    }

    /// The paths of hayro met on a visit.
    fn within(&self, visit: impl FnOnce(&mut Seen<'_>)) -> Vec<String> {
        let mut seen = Seen { scope: self, paths: Vec::new() };
        visit(&mut seen);
        seen.paths
    }

    /// What of hayro an item shows to other crates.
    fn shown(&self, item: &Item, hidden: &Names) -> Vec<String> {
        let (name, found) = match item {
            Item::Use(item) => return self.shown_import(&item.tree, is_public(&item.vis)),
            Item::Impl(item) => return self.shown_impl(item, hidden),
            Item::ExternCrate(item) if is_public(&item.vis) => {
                let name = item.ident.to_string();
                return if self.is_hayro(std::slice::from_ref(&name)) { vec![name] } else { Vec::new() };
            }
            Item::Fn(item) if is_public(&item.vis) => {
                (&item.sig.ident, self.within(|seen| seen.visit_signature(&item.sig)))
            }
            Item::Struct(item) if is_public(&item.vis) => {
                (&item.ident, self.within(|seen| seen.data(&item.generics, &item.fields)))
            }
            Item::Union(item) if is_public(&item.vis) => {
                let fields = Fields::Named(item.fields.clone());
                (&item.ident, self.within(|seen| seen.data(&item.generics, &fields)))
            }
            Item::Enum(item) if is_public(&item.vis) => {
                let visit = |seen: &mut Seen<'_>| {
                    seen.visit_generics(&item.generics);
                    for variant in &item.variants {
                        seen.visit_fields(&variant.fields);
                    }
                };
                (&item.ident, self.within(visit))
            }
            Item::Trait(item) if is_public(&item.vis) => {
                let visit = |seen: &mut Seen<'_>| {
                    seen.visit_generics(&item.generics);
                    item.supertraits.iter().for_each(|bound| seen.visit_type_param_bound(bound));
                    item.items.iter().for_each(|item| seen.trait_item(item));
                };
                (&item.ident, self.within(visit))
            }
            Item::Type(item) if is_public(&item.vis) => {
                let visit = |seen: &mut Seen<'_>| {
                    seen.visit_generics(&item.generics);
                    seen.visit_type(&item.ty);
                };
                (&item.ident, self.within(visit))
            }
            Item::Const(item) if is_public(&item.vis) => {
                (&item.ident, self.within(|seen| seen.visit_type(&item.ty)))
            }
            Item::Static(item) if is_public(&item.vis) => {
                (&item.ident, self.within(|seen| seen.visit_type(&item.ty)))
            }
            _ => return Vec::new(),
        };
        describe(&name.to_string(), &found)
    }

    /// `pub use` of hayro, and any `use hayro::*`: it brings names nobody can tell from others.
    fn shown_import(&self, tree: &UseTree, public: bool) -> Vec<String> {
        let ours = |path: &[String]| ["crate", "self", "super"].contains(&path[0].as_str());
        imports(tree)
            .into_iter()
            .filter(|(path, name)| self.is_hayro(path) && if name == "*" { !ours(path) } else { public })
            .map(|(path, _)| format!("use {}", path.join("::")))
            .collect()
    }

    fn shown_impl(&self, item: &ItemImpl, hidden: &Names) -> Vec<String> {
        let name = match &*item.self_ty {
            Type::Path(path) => path.path.segments.last().map(|part| part.ident.to_string()),
            _ => None,
        };
        let name = name.unwrap_or_default();
        if hidden.contains(&name) {
            return Vec::new();
        }
        let of_trait = item.trait_.is_some();
        let visit = |seen: &mut Seen<'_>| {
            if of_trait {
                seen.visit_generics(&item.generics);
                seen.visit_type(&item.self_ty);
            }
            if let Some(implemented) = &item.trait_ {
                seen.visit_path(&implemented.0);
            }
            for inner in &item.items {
                match inner {
                    ImplItem::Fn(inner) if of_trait || is_public(&inner.vis) => {
                        seen.visit_signature(&inner.sig);
                    }
                    ImplItem::Const(inner) if of_trait || is_public(&inner.vis) => seen.visit_type(&inner.ty),
                    ImplItem::Type(inner) => seen.visit_type(&inner.ty),
                    _ => {}
                }
            }
        };
        describe(&format!("impl {name}"), &self.within(visit))
    }
}

fn describe(name: &str, found: &[String]) -> Vec<String> {
    found.iter().map(|path| format!("{path} in {name}")).collect()
}

/// Every path of a `use` with the name it gets; `*` when it takes all names.
fn imports(tree: &UseTree) -> Vec<(Vec<String>, String)> {
    let end = |name: String, renamed: String| vec![(vec![name], renamed)];
    match tree {
        UseTree::Path(path) => {
            let first = path.ident.to_string();
            let mut found = imports(&path.tree);
            for (rest, name) in &mut found {
                if rest.as_slice() == ["self"] {
                    if name == "self" {
                        name.clone_from(&first);
                    }
                    rest.clear();
                }
                rest.insert(0, first.clone());
            }
            found
        }
        UseTree::Group(group) => group.items.iter().flat_map(imports).collect(),
        UseTree::Name(name) => end(name.ident.to_string(), name.ident.to_string()),
        UseTree::Rename(name) => end(name.ident.to_string(), name.rename.to_string()),
        UseTree::Glob(_) => end("*".into(), "*".into()),
    }
}

/// Collects the paths of hayro in what it visits.
struct Seen<'a> {
    scope: &'a Scope<'a>,
    paths: Vec<String>,
}

impl Seen<'_> {
    fn data(&mut self, generics: &Generics, fields: &Fields) {
        self.visit_generics(generics);
        for field in fields.iter().filter(|field| is_public(&field.vis)) {
            self.visit_type(&field.ty);
        }
    }

    fn trait_item(&mut self, item: &TraitItem) {
        match item {
            TraitItem::Fn(item) => self.visit_signature(&item.sig),
            TraitItem::Const(item) => self.visit_type(&item.ty),
            TraitItem::Type(item) => self.visit_trait_item_type(item),
            _ => {}
        }
    }
}

impl<'ast> Visit<'ast> for Seen<'_> {
    fn visit_path(&mut self, path: &'ast Path) {
        let parts: Vec<String> = path.segments.iter().map(|part| part.ident.to_string()).collect();
        if self.scope.is_hayro(&parts) {
            self.paths.push(parts.join("::"));
        }
        visit_path(self, path);
    }
}

#[cfg(test)]
mod tests {
    use super::check;

    /// HAYRO stands for the name, so that the check of this crate does not find the examples.
    fn found(files: &[&str]) -> usize {
        let files: Vec<_> =
            files.iter().map(|text| ("lib.rs".into(), text.replace("HAYRO", "hayro_syntax"))).collect();
        check(&files).unwrap().len()
    }

    #[test]
    fn a_path_in_a_public_signature_is_found() {
        assert_eq!(found(&["use HAYRO::Pdf; fn f(p: Pdf) {} pub(crate) fn g(p: Pdf) {}"]), 0);
        assert_eq!(found(&["pub use HAYRO::Pdf;"]), 1);
        assert_eq!(found(&["pub fn f() -> HAYRO::Pdf {}"]), 1);
        assert_eq!(found(&["pub fn f() -> usize { HAYRO::Pdf::new() }"]), 0);
    }

    #[test]
    fn a_type_imported_by_name_is_found() {
        assert_eq!(found(&["use HAYRO::Pdf;\npub fn f(p: &Pdf) {}"]), 1);
        assert_eq!(found(&["use HAYRO::{page::{Page as P}, Pdf};\npub fn f(p: &[P]) {}"]), 1);
        assert_eq!(found(&["use HAYRO::page::{self};\npub fn f(p: page::Page) {}"]), 1);
        assert_eq!(found(&["use HAYRO as s;\npub fn f(p: s::Pdf) {}"]), 1);
        assert_eq!(found(&["type P<'a> = Vec<HAYRO::Page<'a>>;\npub fn f(p: P) {}"]), 1);
        assert_eq!(found(&["use HAYRO::Pdf;\npub use self::Pdf as Document;"]), 1);
        assert_eq!(found(&["use HAYRO::*;"]), 1);
    }

    #[test]
    fn a_type_on_a_wrapped_line_is_found() {
        assert_eq!(found(&["pub fn f(\n    a: usize,\n    p: &HAYRO::Pdf,\n) -> usize {\n    a\n}"]), 1);
        assert_eq!(found(&["pub fn f<T>(t: T)\nwhere\n    T: Into<HAYRO::Pdf>,\n{}"]), 1);
    }

    #[test]
    fn a_type_inside_a_public_type_is_found() {
        let with = |code: &str| found(&[&format!("use HAYRO::Pdf;\n{code}")]);
        assert_eq!(with("pub struct A { pdf: Pdf }"), 0);
        assert_eq!(with("pub struct A {\n    pub pdf: Pdf,\n}"), 1);
        assert_eq!(with("pub enum A {\n    Open(Pdf),\n}"), 1);
        assert_eq!(with("pub trait A {\n    fn f(&self) -> Pdf;\n}"), 1);
        assert_eq!(with("pub struct A; impl A {\n    pub fn f(&self) -> Pdf {}\n}"), 1);
        assert_eq!(with("pub struct A; impl A {\n    fn f(&self) -> Pdf {}\n}"), 0);
        assert_eq!(with("pub struct A; impl From<Pdf> for A {}"), 1);
        assert_eq!(with("struct A; impl From<Pdf> for A {}"), 0);
        assert_eq!(with("pub mod a {\n    pub fn f(p: super::Pdf) {}\n}"), 1);
        assert_eq!(with("#[cfg(test)] mod tests { pub fn f(p: super::Pdf) {} }"), 0);
    }

    #[test]
    fn a_type_taken_from_another_file_is_found() {
        let open = "pub(crate) use HAYRO::Pdf;";
        assert_eq!(found(&[open, "use crate::open::Pdf;\npub fn f(p: Pdf) {}"]), 1);
        assert_eq!(found(&[open, "use crate::open::*;\npub fn f(p: Pdf) {}"]), 1);
        assert_eq!(found(&[open, "pub fn f(p: crate::open::Pdf) {}"]), 1);
        // Another type of the same name, as the page model has one.
        assert_eq!(found(&[open, "use difftych_model::Pdf;\npub fn f(p: Pdf) {}"]), 0);
        assert_eq!(found(&["use HAYRO::page;", "pub mod page;\npub use crate::page::Text;"]), 0);
    }

    #[test]
    fn a_public_item_made_by_a_macro_is_found() {
        let make = "macro_rules! make { ($t:ty) => { pub fn f(p: $t) {} }; }";
        assert_eq!(found(&[make]), 1);
        assert_eq!(found(&[&format!("mod a {{ {make} }}")]), 1);
        assert_eq!(found(&[&format!("fn g() {{ {make} }}")]), 1);
        assert_eq!(found(&["make! { pub fn f(p: HAYRO::Pdf) {} }"]), 1);
        assert_eq!(found(&["include!(\"public.inc\");"]), 1);
        assert_eq!(found(&["macro_rules! make { ($t:ty) => { fn f(p: $t) { \"pub\" } }; }"]), 0);
        assert_eq!(found(&["fn f() { println!(\"a pub {}\", 'p'); include_bytes!(\"a.pdf\"); }"]), 0);
        assert_eq!(found(&[&format!("#[cfg(test)] mod tests {{ {make} }}")]), 0);
    }
}
