//! Reads the crate's own source: which public items it has, under which
//! path an app reaches them, and what their signatures and docs say.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use quote::ToTokens;
use syn::{Attribute, FnArg, ImplItem, Item, Meta, ReturnType, Type, UseTree, Visibility};

/// A public item, at the path an app names it by.
pub struct Found {
    /// The module's path without the crate: `widgets`, `plot`.
    pub module: String,
    pub name: String,
    /// The file it is written in, from the repository's root.
    pub file: String,
    /// The feature that has to be on for it.
    pub feature: Option<String>,
    pub docs: String,
    pub item: Item,
}

/// The crate, parsed.
pub struct Source {
    pub items: Vec<Found>,
    /// The methods of each type, by its top module and name.
    methods: BTreeMap<(String, String), Vec<syn::ImplItemFn>>,
    /// The traits each type implements, the same way.
    traits: BTreeMap<(String, String), Vec<String>>,
    /// What `gpui_glass::prelude` brings in, as `module::name`; a module
    /// brought in whole is there by its own name.
    pub prelude: Vec<String>,
}

/// One module's file while it is being read.
struct Module {
    path: String,
    feature: Option<String>,
}

impl Source {
    pub fn read() -> Source {
        let mut source = Source {
            items: Vec::new(),
            methods: BTreeMap::new(),
            traits: BTreeMap::new(),
            prelude: Vec::new(),
        };
        let root = Module {
            path: String::new(),
            feature: None,
        };
        source.walk(&root_dir().join("src/lib.rs"), &root);
        let prelude = parse(&root_dir().join("src/prelude.rs"));
        for item in prelude.items {
            if let Item::Use(item) = item {
                used(&item.tree, &mut Vec::new(), &mut source.prelude);
            }
        }
        source
    }

    /// The items of the file at `path`, then of the modules under it.
    /// Returns the public items' places in `items`.
    fn walk(&mut self, path: &Path, module: &Module) -> Vec<usize> {
        let file = parse(path);
        let shown = path
            .strip_prefix(root_dir())
            .expect("the source is in the repository")
            .to_string_lossy()
            .replace('\\', "/");
        let mut own = Vec::new();
        // what the private modules under this one hold, by module
        let mut private: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut uses = Vec::new();
        for item in file.items {
            let (vis, name, attrs) = match &item {
                Item::Fn(i) => (&i.vis, i.sig.ident.to_string(), &i.attrs),
                Item::Struct(i) => (&i.vis, i.ident.to_string(), &i.attrs),
                Item::Enum(i) => (&i.vis, i.ident.to_string(), &i.attrs),
                Item::Trait(i) => (&i.vis, i.ident.to_string(), &i.attrs),
                Item::Mod(i) if i.content.is_none() && !is_test(&i.attrs) => {
                    let name = i.ident.to_string();
                    let public = matches!(i.vis, Visibility::Public(_));
                    let under = Module {
                        // a private module's items are reached through this one
                        path: match (public, module.path.as_str()) {
                            (true, "") => name.clone(),
                            (true, path) => format!("{path}::{name}"),
                            (false, "") => name.clone(),
                            (false, path) => path.to_string(),
                        },
                        feature: feature(&i.attrs).or(module.feature.clone()),
                    };
                    let found = self.walk(&module_file(path, &name), &under);
                    if !public {
                        private.insert(name, found);
                    }
                    continue;
                }
                Item::Use(i) if matches!(i.vis, Visibility::Public(_)) => {
                    used(&i.tree, &mut Vec::new(), &mut uses);
                    continue;
                }
                Item::Impl(i) => {
                    self.implementation(i, &module.path);
                    continue;
                }
                _ => continue,
            };
            if !matches!(vis, Visibility::Public(_)) {
                continue;
            }
            if let Item::Struct(i) = &item {
                let key = (top(&module.path), name.clone());
                self.traits
                    .entry(key)
                    .or_default()
                    .extend(derives(&i.attrs));
            }
            own.push(self.items.len());
            self.items.push(Found {
                module: module.path.clone(),
                name,
                file: shown.clone(),
                feature: feature(attrs).or(module.feature.clone()),
                docs: docs(attrs),
                item,
            });
        }
        // of a private module, what is not passed on cannot be reached
        let mut hidden = Vec::new();
        for (name, found) in private {
            for at in found {
                let item = &self.items[at].name;
                let passed = uses
                    .iter()
                    .any(|u| *u == format!("{name}::*") || *u == format!("{name}::{item}"));
                if passed {
                    own.push(at);
                } else {
                    hidden.push(at);
                }
            }
        }
        for at in hidden {
            self.items[at].module = String::from("(private)");
        }
        own
    }

    fn implementation(&mut self, block: &syn::ItemImpl, module: &str) {
        let Some(name) = type_name(&block.self_ty) else {
            return;
        };
        let key = (top(module), name);
        if let Some((_, of, _)) = &block.trait_ {
            let of = of.segments.last().expect("a trait has a name");
            self.traits
                .entry(key)
                .or_default()
                .push(of.ident.to_string());
            return;
        }
        let methods = self.methods.entry(key).or_default();
        for item in &block.items {
            if let ImplItem::Fn(method) = item {
                if matches!(method.vis, Visibility::Public(_)) {
                    methods.push(method.clone());
                }
            }
        }
    }

    /// The item at `path`, written `module::Name` as an app would.
    pub fn find(&self, path: &str) -> Option<&Found> {
        let (module, name) = path.rsplit_once("::")?;
        self.items
            .iter()
            .find(|i| i.module == module && i.name == name)
    }

    /// The public type called `name`, seen from `module` first.
    pub fn named(&self, name: &str, module: &str) -> Option<&Found> {
        let of_type = |i: &&Found| {
            i.name == name
                && i.module != "(private)"
                && matches!(i.item, Item::Struct(_) | Item::Enum(_))
        };
        self.items
            .iter()
            .filter(of_type)
            .find(|i| i.module == module)
            .or_else(|| self.items.iter().find(of_type))
    }

    pub fn methods(&self, of: &Found) -> &[syn::ImplItemFn] {
        self.methods
            .get(&(top(&of.module), of.name.clone()))
            .map_or(&[], Vec::as_slice)
    }

    pub fn implements(&self, of: &Found, name: &str) -> bool {
        self.traits
            .get(&(top(&of.module), of.name.clone()))
            .is_some_and(|all| all.iter().any(|t| t == name))
    }

    /// Whether an element: something a view can hold as a child.
    pub fn is_element(&self, of: &Found) -> bool {
        ["IntoElement", "RenderOnce", "Render", "Element"]
            .iter()
            .any(|t| self.implements(of, t))
    }

    /// Every public function and type that puts something on the screen.
    pub fn elements(&self) -> Vec<&Found> {
        self.items
            .iter()
            .filter(|i| i.module != "(private)")
            .filter(|i| match &i.item {
                Item::Struct(_) => self.is_element(i),
                Item::Fn(f) => match returned(&f.sig.output) {
                    Some(ty) => {
                        let text = tidy(&ty);
                        text.contains("impl IntoElement")
                            || matches!(text.as_str(), "Div" | "Stateful<Div>" | "AnyElement")
                            || type_name(&ty)
                                .and_then(|name| self.named(&name, &i.module))
                                .is_some_and(|of| self.is_element(of))
                    }
                    None => false,
                },
                _ => false,
            })
            .collect()
    }
}

/// The repository's root.
pub fn root_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn parse(path: &Path) -> syn::File {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("{} can be read: {e}", path.display()));
    syn::parse_file(&text).unwrap_or_else(|e| panic!("{} is Rust: {e}", path.display()))
}

/// Where the module `name` of the file at `of` is written.
fn module_file(of: &Path, name: &str) -> PathBuf {
    let dir = of.parent().expect("a file is in a folder");
    let stem = of.file_stem().unwrap_or_default();
    let dir = if stem == "lib" || stem == "mod" {
        dir.to_path_buf()
    } else {
        dir.join(stem)
    };
    let flat = dir.join(format!("{name}.rs"));
    if flat.exists() {
        flat
    } else {
        dir.join(name).join("mod.rs")
    }
}

fn top(module: &str) -> String {
    module.split("::").next().unwrap_or_default().to_string()
}

/// The paths a `use` names, without a leading `crate` or `super`.
fn used(tree: &UseTree, path: &mut Vec<String>, out: &mut Vec<String>) {
    let mut push = |path: &[String], name: String| {
        let parts = path.iter().filter(|p| *p != "crate" && *p != "super");
        let mut parts: Vec<String> = parts.cloned().collect();
        parts.push(name);
        out.push(parts.join("::"));
    };
    match tree {
        UseTree::Path(p) => {
            path.push(p.ident.to_string());
            used(&p.tree, path, out);
            path.pop();
        }
        UseTree::Name(n) => push(path, n.ident.to_string()),
        UseTree::Rename(r) => push(path, r.ident.to_string()),
        UseTree::Glob(_) => push(path, String::from("*")),
        UseTree::Group(g) => {
            for tree in &g.items {
                used(tree, path, out);
            }
        }
    }
}

fn is_test(attrs: &[Attribute]) -> bool {
    attrs
        .iter()
        .any(|a| a.path().is_ident("cfg") && tidy(&a.meta).contains("test"))
}

/// The feature in a `#[cfg(feature = "..")]`.
fn feature(attrs: &[Attribute]) -> Option<String> {
    attrs
        .iter()
        .filter(|a| a.path().is_ident("cfg"))
        .find_map(|a| {
            let text = tidy(&a.meta);
            let (_, after) = text.split_once("feature")?;
            Some(after.split('"').nth(1)?.to_string())
        })
}

fn derives(attrs: &[Attribute]) -> Vec<String> {
    attrs
        .iter()
        .filter(|a| a.path().is_ident("derive"))
        .flat_map(|a| {
            let text = match &a.meta {
                Meta::List(list) => list.tokens.to_string(),
                _ => String::new(),
            };
            text.split(',')
                .map(|name| name.trim().to_string())
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The text of the doc comments in `attrs`.
pub fn docs(attrs: &[Attribute]) -> String {
    let lines = attrs.iter().filter(|a| a.path().is_ident("doc"));
    let lines = lines.filter_map(|a| match &a.meta {
        Meta::NameValue(pair) => match &pair.value {
            syn::Expr::Lit(lit) => match &lit.lit {
                syn::Lit::Str(text) => Some(text.value()),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    });
    let lines: Vec<String> = lines
        .map(|line| line.strip_prefix(' ').unwrap_or(&line).to_string())
        .collect();
    lines.join("\n")
}

pub fn returned(output: &ReturnType) -> Option<Type> {
    match output {
        ReturnType::Type(_, ty) => Some((**ty).clone()),
        ReturnType::Default => None,
    }
}

/// The last name of a plain type: `RichText` of `crate::RichText`.
pub fn type_name(ty: &Type) -> Option<String> {
    match ty {
        Type::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()),
        Type::Reference(r) => type_name(&r.elem),
        _ => None,
    }
}

/// The arguments of a signature after `self`: name and type.
pub fn arguments(sig: &syn::Signature) -> Vec<(String, Type)> {
    sig.inputs
        .iter()
        .filter_map(|arg| match arg {
            FnArg::Typed(arg) => {
                let name = match &*arg.pat {
                    syn::Pat::Ident(name) => name.ident.to_string(),
                    other => tidy(other),
                };
                Some((name, (*arg.ty).clone()))
            }
            FnArg::Receiver(_) => None,
        })
        .collect()
}

/// Whether the method takes the value itself, as a builder's setters do.
pub fn takes_self(sig: &syn::Signature) -> bool {
    matches!(sig.inputs.first(), Some(FnArg::Receiver(r)) if r.reference.is_none())
}

/// Whether it changes the value in place.
pub fn changes_self(sig: &syn::Signature) -> bool {
    matches!(sig.inputs.first(),
        Some(FnArg::Receiver(r)) if r.reference.is_some() && r.mutability.is_some())
}

/// Tokens as they are written: `impl Into<SharedString>`.
pub fn tidy(tokens: &impl ToTokens) -> String {
    let text = tokens.to_token_stream().to_string();
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c != ' ' {
            out.push(c);
            continue;
        }
        let before = out.chars().last().unwrap_or(' ');
        let after = chars.get(i + 1).copied().unwrap_or(' ');
        let arrow = out.ends_with("->") || (after == '-' && chars.get(i + 2) == Some(&'>'));
        let tight = "<(&[:.!'".contains(before) && !out.ends_with("+ ")
            || "<>(),;:.!?]".contains(after) && !(after == '<' && before == '=')
            || before == '&';
        let spaced = arrow
            || (before == ':' && !out.ends_with("::"))
            || (after == '(' && (out.ends_with(',') || out.ends_with('+')));
        if spaced || !tight {
            out.push(' ');
        }
    }
    out
}
