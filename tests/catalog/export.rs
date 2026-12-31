//! Turns the entries and the source into the catalog's file.

use serde::Serialize;
use syn::{
    Expr, GenericArgument, ImplItemFn, Item, Lit, PathArguments, Signature, Stmt, Type,
    TypeParamBound,
};

use crate::entries::{self, Entry};
use crate::source::{
    arguments, changes_self, docs, returned, root_dir, takes_self, tidy, type_name, Found, Source,
};

/// Grows when a reader of an older file could no longer read a new one. A
/// field that is only added leaves it as it is.
pub const FORMAT: u32 = 1;

#[derive(Serialize)]
pub struct Catalog {
    pub format: u32,
    #[serde(rename = "crate")]
    pub of: &'static str,
    pub prelude: &'static str,
    pub widgets: Vec<Widget>,
}

#[derive(Serialize)]
pub struct Widget {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    /// `element` stands on its own, `part` is handed to another widget,
    /// `entity` is kept by the view between frames.
    pub kind: &'static str,
    pub summary: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub part_of: Vec<&'static str>,
    pub rust: Rust,
    pub make: Vec<Make>,
    pub props: Vec<Prop>,
    pub variants: Vec<Variant>,
    pub states: Vec<&'static str>,
    /// What changes an entity after it was made.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub updates: Vec<Update>,
    pub example: String,
}

#[derive(Serialize)]
pub struct Rust {
    pub path: String,
    pub source: String,
    /// The line that brings it in, when the prelude does not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub import: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    pub docs: String,
    pub guide: String,
}

#[derive(Serialize)]
pub struct Make {
    pub name: String,
    pub code: String,
    pub args: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub summary: String,
}

impl Make {
    /// The function as a call begins: `SplitButton::new`.
    pub fn called(&self) -> String {
        self.code.split('(').next().unwrap_or_default().to_string()
    }
}

#[derive(Serialize)]
pub struct Prop {
    pub name: String,
    #[serde(flatten)]
    pub takes: Kind,
    pub required: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub repeats: bool,
    /// The `make`s that take it as an argument.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub argument_of: Vec<String>,
    /// The builder method that sets it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub summary: String,
}

/// What a property or an argument holds.
#[derive(Serialize, Default, Clone)]
pub struct Kind {
    pub kind: &'static str,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub rust: String,
    #[serde(skip_serializing_if = "is_false")]
    pub styled: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub optional: bool,
    /// The names a choice is made from.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<Choice>,
    /// The ids of the widgets that fit a part, or what a list holds: ids
    /// again, or a kind.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub of: Vec<String>,
    /// What an action is called with, after which it gets the window and
    /// the app.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gives: Option<Vec<String>>,
    /// The line that brings its type in, when the prelude does not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub import: Option<String>,
    /// The arguments of a method that takes several.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<Argument>,
}

#[derive(Serialize, Clone)]
pub struct Choice {
    pub name: String,
    pub code: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub summary: String,
}

#[derive(Serialize, Clone)]
pub struct Argument {
    pub name: String,
    #[serde(flatten)]
    pub takes: Kind,
}

/// One way a widget's look differs, and the code of each side of it.
#[derive(Serialize)]
pub struct Variant {
    pub name: String,
    pub values: Vec<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
}

#[derive(Serialize)]
pub struct Value {
    pub name: String,
    /// Empty for what a widget is when nothing is written.
    pub code: String,
}

#[derive(Serialize)]
pub struct Update {
    pub name: String,
    pub code: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub summary: String,
}

fn is_false(on: &bool) -> bool {
    !on
}

pub fn catalog(source: &Source) -> Catalog {
    let examples = std::fs::read_to_string(root_dir().join("tests/catalog/examples.rs"))
        .expect("the examples can be read");
    Catalog {
        format: FORMAT,
        of: "gpui-glass",
        prelude: "use gpui_glass::prelude::*;",
        widgets: entries::all()
            .map(|(group, entry)| widget(source, &examples, group, entry))
            .collect(),
    }
}

/// The catalog as the file holds it.
pub fn json(catalog: &Catalog) -> String {
    let mut text = serde_json::to_string_pretty(catalog).expect("the catalog is plain data");
    text.push('\n');
    text
}

/// One of an entry's `makes`: the function, and the type it belongs to.
struct Maker<'a> {
    name: String,
    of: &'a Found,
    sig: Option<Signature>,
    docs: String,
    body: Option<syn::Block>,
}

fn maker<'a>(source: &'a Source, path: &str) -> Maker<'a> {
    if let Some(of) = source.find(path) {
        let Item::Fn(f) = &of.item else {
            panic!("{path} is not a function");
        };
        return Maker {
            name: of.name.clone(),
            of,
            sig: Some(f.sig.clone()),
            docs: of.docs.clone(),
            body: Some((*f.block).clone()),
        };
    }
    let (ty, name) = path.rsplit_once("::").expect("a path with a function");
    let of = source
        .find(ty)
        .unwrap_or_else(|| panic!("{path} is not in the source: was it renamed?"));
    let method = source.methods(of).iter().find(|m| m.sig.ident == name);
    if method.is_none() && !(name == "default" && source.implements(of, "Default")) {
        panic!("{path} is not in the source: was it renamed?");
    }
    Maker {
        name: name.to_string(),
        of,
        sig: method.map(|m| m.sig.clone()),
        docs: method.map(|m| docs(&m.attrs)).unwrap_or_default(),
        body: method.map(|m| m.block.clone()),
    }
}

/// The type with the setters: the one a function returns, or the maker's.
fn built<'a>(source: &'a Source, maker: &Maker<'a>) -> Option<&'a Found> {
    match maker.of.item {
        Item::Fn(_) => {
            let ty = returned(&maker.sig.as_ref()?.output)?;
            source.named(&type_name(&ty)?, &maker.of.module)
        }
        _ => Some(maker.of),
    }
}

/// The path of the type that `path` makes, if it is one of the crate's.
pub fn made_type(source: &Source, path: &str) -> Option<String> {
    let made = built(source, &maker(source, path))?;
    Some(format!("{}::{}", made.module, made.name))
}

/// How code with the prelude names `of`: by its name if the prelude has
/// it, by its module if it has that; and the import it needs otherwise.
fn spelled(source: &Source, of: &Found) -> (String, Option<String>) {
    let full = format!("{}::{}", of.module, of.name);
    if source.prelude.contains(&full) {
        return (of.name.clone(), None);
    }
    match &of.item {
        Item::Fn(_) if source.prelude.contains(&of.module) => (full, None),
        _ => (of.name.clone(), Some(format!("use gpui_glass::{full};"))),
    }
}

fn widget(source: &Source, examples: &str, group: &'static str, entry: &'static Entry) -> Widget {
    let makers: Vec<Maker> = entry.makes.iter().map(|path| maker(source, path)).collect();
    let first = &makers[0];
    let builder = built(source, first);
    let of = first.of;
    let entity = builder.is_some_and(|b| source.implements(b, "Render"));
    // a function's own words say more than those on the type it returns
    let summary = summary(&of.docs);

    let mut props: Vec<Prop> = Vec::new();
    let mut make = Vec::new();
    for maker in &makers {
        let args: Vec<(String, Type)> = maker.sig.as_ref().map(arguments).unwrap_or_default();
        let (name, _) = spelled(source, maker.of);
        let call = match maker.of.item {
            Item::Fn(_) => name,
            _ => format!("{name}::{}", maker.name),
        };
        let names: Vec<&str> = args.iter().map(|(name, _)| name.as_str()).collect();
        make.push(Make {
            name: maker.name.clone(),
            code: format!("{call}({})", names.join(", ")),
            args: args
                .iter()
                .filter(|(_, ty)| !is_context(ty))
                .map(|(name, _)| name.clone())
                .collect(),
            summary: match maker.of.item {
                Item::Fn(_) if makers.len() == 1 => String::new(),
                _ => self::summary(&maker.docs),
            },
        });
        for (name, ty) in args.iter().filter(|(_, ty)| !is_context(ty)) {
            match props.iter_mut().find(|p| p.name == *name) {
                Some(prop) => prop.argument_of.push(maker.name.clone()),
                None => props.push(Prop {
                    name: name.clone(),
                    takes: kind(source, &plain(sig_of(maker), ty), &maker.of.module),
                    required: true,
                    repeats: false,
                    argument_of: vec![maker.name.clone()],
                    method: None,
                    default: None,
                    summary: String::new(),
                }),
            }
        }
    }

    let mut updates = Vec::new();
    let struct_literal = builder.and_then(|b| literal(source, b, first));
    if let Some(b) = builder {
        let methods = source.methods(b);
        let setters: Vec<&ImplItemFn> = methods
            .iter()
            .filter(|m| takes_self(&m.sig) && gives_widget(&m.sig, &b.name))
            .collect();
        for method in &setters {
            let default = default(source, method, struct_literal.as_ref(), &b.module);
            let repeats = repeats(method, &setters);
            add_method(
                source,
                &mut props,
                &method.sig,
                &method.attrs,
                &b.module,
                default,
                repeats,
            );
        }
        // a builder that is no element is drawn by the method that ends it
        if !source.is_element(b) && entry.part_of.is_empty() {
            for method in setters.iter().filter(|m| !gives_self(&m.sig, &b.name)) {
                let last = props.iter_mut().find(|p| method.sig.ident == p.name);
                last.expect("it was just added").required = true;
            }
        }
        if entity {
            updates = methods
                .iter()
                .filter(|m| changes_self(&m.sig))
                .map(|m| Update {
                    name: m.sig.ident.to_string(),
                    code: call(&m.sig),
                    summary: self::summary(&docs(&m.attrs)),
                })
                .collect();
        }
    }
    if entry.holds || builder.is_some_and(|b| source.implements(b, "ParentElement")) {
        props.push(Prop {
            name: String::from("child"),
            takes: Kind {
                kind: "element",
                rust: String::from("impl IntoElement"),
                ..Kind::default()
            },
            required: false,
            repeats: true,
            argument_of: Vec::new(),
            method: Some(String::from(".child(child)")),
            default: None,
            summary: String::from("What it holds."),
        });
    }
    for path in entry.also {
        let (of, method) = path.rsplit_once("::").expect("a trait's method");
        let Some(Item::Trait(of)) = source.find(of).map(|f| &f.item) else {
            panic!("{path}: no such trait");
        };
        let method = of.items.iter().find_map(|item| match item {
            syn::TraitItem::Fn(f) if f.sig.ident == method => Some(f),
            _ => None,
        });
        let method = method.unwrap_or_else(|| panic!("{path}: no such method"));
        add_method(
            source,
            &mut props,
            &method.sig,
            &method.attrs,
            "focus",
            Some(serde_json::Value::Bool(false)),
            false,
        );
    }

    let variants = variants(entry, &make, &props);
    let (_, import) = spelled(source, of);
    let page = match &of.item {
        Item::Fn(_) => "fn",
        Item::Enum(_) => "enum",
        _ => "struct",
    };
    Widget {
        id: entry.id,
        name: entry.name,
        group,
        kind: match (entry.part_of.is_empty(), entity) {
            (false, _) => "part",
            (true, true) => "entity",
            (true, false) => "element",
        },
        summary,
        part_of: entry.part_of.to_vec(),
        rust: Rust {
            path: format!("gpui_glass::{}::{}", of.module, of.name),
            source: of.file.clone(),
            import,
            feature: of.feature.clone(),
            docs: format!(
                "https://docs.rs/gpui-glass/latest/gpui_glass/{}/{page}.{}.html",
                of.module.replace("::", "/"),
                of.name
            ),
            guide: format!(
                "https://gregzanch.github.io/gpui-glass/{}.html",
                entry.guide
            ),
        },
        make,
        props,
        variants,
        states: entry.states.to_vec(),
        updates,
        example: example(examples, entry.id),
    }
}

/// Add what `sig` sets to `props`, or to the argument of the same name.
fn add_method(
    source: &Source,
    props: &mut Vec<Prop>,
    sig: &Signature,
    attrs: &[syn::Attribute],
    module: &str,
    default: Option<serde_json::Value>,
    repeats: bool,
) {
    let mut name = sig.ident.to_string();
    let args: Vec<(String, Type)> = arguments(sig)
        .into_iter()
        .filter(|(_, ty)| !is_context(ty))
        .map(|(name, ty)| (name, plain(Some(sig), &ty)))
        .collect();
    let takes = match args.as_slice() {
        [] => Kind {
            kind: "flag",
            ..Kind::default()
        },
        [(_, ty)] => kind(source, ty, module),
        several => Kind {
            kind: "call",
            args: several
                .iter()
                .map(|(name, ty)| Argument {
                    name: name.clone(),
                    takes: kind(source, ty, module),
                })
                .collect(),
            ..Kind::default()
        },
    };
    let default = match takes.kind {
        "flag" if !repeats => Some(serde_json::Value::Bool(false)),
        "flag" => None,
        // several arguments have no one value to start from
        "call" => None,
        _ => default,
    };
    if let Some(prop) = props.iter_mut().find(|p| p.name == name) {
        if prop.takes.kind == takes.kind {
            prop.method = Some(call(sig));
            return;
        }
        // another property that happens to share the argument's name
        name.push_str("()");
    }
    props.push(Prop {
        name,
        takes,
        required: false,
        repeats,
        argument_of: Vec::new(),
        method: Some(call(sig)),
        default,
        summary: summary(&docs(attrs)),
    });
}

/// How a method is written: `.item(label, on_click)`.
fn call(sig: &Signature) -> String {
    let names: Vec<String> = arguments(sig).into_iter().map(|(name, _)| name).collect();
    format!(".{}({})", sig.ident, names.join(", "))
}

/// Whether a method hands the widget back, or ends in an element.
fn gives_widget(sig: &Signature, of: &str) -> bool {
    returned(&sig.output).is_some_and(|ty| {
        let name = type_name(&ty).unwrap_or_default();
        name == "Self" || name == of || name == "Div"
    })
}

/// Whether calling it again adds another instead of replacing the first.
fn repeats(method: &ImplItemFn, setters: &[&ImplItemFn]) -> bool {
    let body = tidy(&method.block);
    let field = body.contains("self.") && (body.contains(".push(") || body.contains(".extend("));
    field
        || setters.iter().any(|other| {
            other.sig.ident != method.sig.ident
                && body.contains(&format!("self.{}(", other.sig.ident))
                && repeats(other, setters)
        })
}

/// The same, but not when it ends in an element.
fn gives_self(sig: &Signature, of: &str) -> bool {
    returned(&sig.output)
        .and_then(|ty| type_name(&ty))
        .is_some_and(|name| name == "Self" || name == of)
}

fn sig_of<'a>(maker: &'a Maker) -> Option<&'a Signature> {
    maker.sig.as_ref()
}

/// `ty` with a type parameter replaced by what is asked of it: the `S` of
/// `fn keywords<S: Into<SharedString>>(..)` is an `impl Into<SharedString>`.
fn plain(sig: Option<&Signature>, ty: &Type) -> Type {
    struct Fill<'a>(&'a Signature);
    impl syn::visit_mut::VisitMut for Fill<'_> {
        fn visit_type_mut(&mut self, ty: &mut Type) {
            let name = type_name(ty);
            let asked =
                self.0.generics.type_params().find(|p| {
                    Some(p.ident.to_string()) == name && tidy(&p.bounds).contains("Into<")
                });
            if let (Some(asked), Type::Path(_)) = (asked, &*ty) {
                *ty = Type::ImplTrait(syn::TypeImplTrait {
                    impl_token: Default::default(),
                    bounds: asked.bounds.clone(),
                });
                return;
            }
            syn::visit_mut::visit_type_mut(self, ty);
        }
    }
    let mut ty = ty.clone();
    if let Some(sig) = sig {
        syn::visit_mut::VisitMut::visit_type_mut(&mut Fill(sig), &mut ty);
    }
    ty
}

fn is_context(ty: &Type) -> bool {
    let name = match ty {
        Type::Reference(r) => type_name(&r.elem),
        _ => None,
    };
    matches!(name.as_deref(), Some("App" | "Window" | "Context" | "C"))
}

/// The struct literal a widget starts as, from the function that makes it
/// or from its `new`.
fn literal(source: &Source, of: &Found, maker: &Maker) -> Option<syn::ExprStruct> {
    fn last(block: &syn::Block) -> Option<syn::ExprStruct> {
        match block.stmts.last()? {
            Stmt::Expr(Expr::Struct(literal), None) => Some(literal.clone()),
            _ => None,
        }
    }
    let new = source.methods(of).iter().find(|m| m.sig.ident == "new");
    maker
        .body
        .as_ref()
        .and_then(last)
        .or_else(|| last(&new?.block))
}

/// What the field a setter writes holds before it is called.
fn default(
    source: &Source,
    method: &ImplItemFn,
    literal: Option<&syn::ExprStruct>,
    module: &str,
) -> Option<serde_json::Value> {
    let field = method.block.stmts.iter().find_map(|stmt| match stmt {
        Stmt::Expr(Expr::Assign(assign), _) => match &*assign.left {
            Expr::Field(field) if tidy(&field.base) == "self" => Some(tidy(&field.member)),
            _ => None,
        },
        _ => None,
    })?;
    let start = literal?.fields.iter().find(|f| tidy(&f.member) == field)?;
    value(source, &start.expr, module)
}

fn value(source: &Source, expr: &Expr, module: &str) -> Option<serde_json::Value> {
    match expr {
        Expr::Lit(lit) => match &lit.lit {
            Lit::Bool(on) => Some(on.value.into()),
            Lit::Int(n) => n.base10_parse::<i64>().ok().map(Into::into),
            Lit::Float(n) => n.base10_parse::<f64>().ok().map(Into::into),
            _ => None,
        },
        Expr::Path(path) => {
            let mut names = path.path.segments.iter().rev();
            let (name, of) = (names.next()?, names.next()?);
            let of = source.named(&of.ident.to_string(), module)?;
            let Item::Enum(of) = &of.item else {
                return None;
            };
            let name = name.ident.to_string();
            of.variants
                .iter()
                .any(|v| v.ident == name)
                .then(|| name.into())
        }
        // `ToolbarEdge::default()`
        Expr::Call(call) => {
            let text = tidy(&call.func);
            let of = text.strip_suffix("::default")?;
            let Item::Enum(of) = &source.named(of, module)?.item else {
                return None;
            };
            let marked = |v: &&syn::Variant| v.attrs.iter().any(|a| a.path().is_ident("default"));
            let variant = of.variants.iter().find(marked)?;
            Some(variant.ident.to_string().into())
        }
        _ => None,
    }
}

/// What a value of type `ty` is to someone filling it in.
fn kind(source: &Source, ty: &Type, module: &str) -> Kind {
    let rust = tidy(ty);
    let of = |kind: &'static str| Kind {
        kind,
        rust: rust.clone(),
        ..Kind::default()
    };
    match ty {
        Type::Reference(r) => {
            let inner = kind(source, &r.elem, module);
            return Kind { rust, ..inner };
        }
        Type::Slice(slice) => return list(source, &slice.elem, module, rust),
        Type::Array(_) if rust == "[u8; 3]" => return of("color"),
        Type::Array(array) => return list(source, &array.elem, module, rust),
        Type::ImplTrait(bounds) => {
            for bound in &bounds.bounds {
                let TypeParamBound::Trait(bound) = bound else {
                    continue;
                };
                let last = bound.path.segments.last().expect("a trait has a name");
                match (last.ident.to_string().as_str(), &last.arguments) {
                    ("Into", PathArguments::AngleBracketed(args)) => {
                        if let Some(GenericArgument::Type(inner)) = args.args.first() {
                            let inner = kind(source, inner, module);
                            return Kind { rust, ..inner };
                        }
                    }
                    ("IntoIterator", PathArguments::AngleBracketed(args)) => {
                        if let Some(GenericArgument::AssocType(item)) = args.args.first() {
                            return list(source, &item.ty, module, rust);
                        }
                    }
                    ("Fn" | "FnMut" | "FnOnce", PathArguments::Parenthesized(args)) => {
                        let gives = args.inputs.iter().filter(|ty| !is_context(ty));
                        return Kind {
                            gives: Some(gives.map(tidy).collect()),
                            ..of(match returned(&args.output) {
                                Some(_) => "function",
                                None => "action",
                            })
                        };
                    }
                    ("IntoElement", _) => return of("element"),
                    _ => {}
                }
            }
            return of("data");
        }
        _ => {}
    }
    let Some(name) = type_name(ty) else {
        return of("data");
    };
    let inside = match ty {
        Type::Path(p) => match &p.path.segments.last().expect("a type has a name").arguments {
            PathArguments::AngleBracketed(args) => args.args.first().and_then(|a| match a {
                GenericArgument::Type(ty) => Some(ty),
                _ => None,
            }),
            _ => None,
        },
        _ => None,
    };
    match (name.as_str(), inside) {
        ("Option", Some(inner)) => Kind {
            rust,
            optional: true,
            ..kind(source, inner, module)
        },
        ("Vec", Some(inner)) => list(source, inner, module, rust),
        ("Entity", _) => of("entity"),
        ("ElementId", _) => of("id"),
        ("RichText", _) => Kind {
            styled: true,
            ..of("text")
        },
        ("SharedString" | "String" | "str", _) => of("text"),
        ("bool", _) => of("boolean"),
        ("f32" | "f64", _) => of("number"),
        ("usize" | "u32" | "u64" | "i32" | "i64", _) => of("integer"),
        ("Icon", _) => of("icon"),
        ("Rgba" | "Hsla", _) => of("color"),
        ("AnyElement" | "Div", _) => of("element"),
        ("ChangeHandler", Some(gives)) => Kind {
            gives: Some(vec![tidy(gives)]),
            ..of("action")
        },
        _ => {
            let Some(found) = source.named(&name, module) else {
                return of("data");
            };
            let part = entries::all().find(|(_, entry)| {
                entry.makes.iter().any(|path| {
                    let maker = maker(source, path);
                    built(source, &maker).is_some_and(|b| std::ptr::eq(b, found))
                })
            });
            if let Some((_, entry)) = part {
                return Kind {
                    of: vec![entry.id.to_string()],
                    ..of("part")
                };
            }
            let of = |kind| Kind {
                import: spelled(source, found).1,
                ..of(kind)
            };
            match &found.item {
                // one of several parts: a section or another layout
                Item::Enum(either) if either.variants.iter().all(|v| v.fields.len() == 1) => {
                    let held = either.variants.iter().flat_map(|v| &v.fields);
                    let held: Vec<Kind> = held.map(|f| kind(source, &f.ty, module)).collect();
                    if held.iter().any(|k| k.kind != "part") {
                        return of("data");
                    }
                    Kind {
                        of: held.into_iter().flat_map(|k| k.of).collect(),
                        import: None,
                        ..of("part")
                    }
                }
                Item::Enum(choice) if choice.variants.iter().all(|v| v.fields.is_empty()) => {
                    let options = choice.variants.iter().map(|v| Choice {
                        name: v.ident.to_string(),
                        code: format!("{name}::{}", v.ident),
                        summary: summary(&docs(&v.attrs)),
                    });
                    Kind {
                        options: options.collect(),
                        ..of("choice")
                    }
                }
                _ => of("data"),
            }
        }
    }
}

fn list(source: &Source, item: &Type, module: &str, rust: String) -> Kind {
    let item = kind(source, item, module);
    Kind {
        kind: "list",
        rust,
        of: match item.of.is_empty() {
            true => vec![String::from(item.kind)],
            false => item.of,
        },
        import: item.import,
        ..Kind::default()
    }
}

/// The ways the look differs that code decides.
fn variants(entry: &Entry, make: &[Make], props: &[Prop]) -> Vec<Variant> {
    let mut all = Vec::new();
    if let Some(axis) = entry.axis {
        all.push(Variant {
            name: axis.to_string(),
            values: make
                .iter()
                .map(|make| Value {
                    name: make.name.clone(),
                    code: make.code.clone(),
                })
                .collect(),
            default: None,
        });
    }
    for behavior in entry.behavior {
        assert!(
            props.iter().any(|p| p.name == *behavior),
            "{}: no property {behavior}",
            entry.id
        );
    }
    let looks = props
        .iter()
        .filter(|p| !entry.behavior.contains(&p.name.as_str()) && !p.repeats);
    for prop in looks {
        // an argument is the value alone, a method the call with it
        let code = |value: &str| match &prop.method {
            Some(_) if prop.argument_of.is_empty() => {
                format!(".{}({value})", prop.name.trim_end_matches("()"))
            }
            _ => value.to_string(),
        };
        let values = match prop.takes.kind {
            "flag" => vec![
                (String::from("false"), String::new()),
                (String::from("true"), code("")),
            ],
            "boolean" => ["false", "true"].map(|v| (v.to_string(), code(v))).to_vec(),
            "choice" => {
                let options = prop.takes.options.iter();
                options.map(|o| (o.name.clone(), code(&o.code))).collect()
            }
            _ => continue,
        };
        all.push(Variant {
            name: prop.name.clone(),
            values: values
                .into_iter()
                .map(|(name, code)| Value { name, code })
                .collect(),
            default: prop.default.as_ref().map(|value| match value {
                serde_json::Value::String(name) => name.clone(),
                other => other.to_string(),
            }),
        });
    }
    all
}

/// The first paragraph of a doc comment, on one line and without links.
fn summary(docs: &str) -> String {
    let paragraph: Vec<&str> = docs
        .lines()
        .skip_while(|line| line.trim().is_empty())
        .take_while(|line| !line.trim().is_empty())
        .collect();
    let mut text = paragraph.join(" ");
    // `[`Plot`](super::Plot)` and `[`Plot`]` are links in the docs alone
    while let Some(open) = text.find("[`") {
        let Some(close) = text[open..].find("`]").map(|at| open + at) else {
            break;
        };
        let words = text[open + 1..=close].to_string();
        let mut end = close + 2;
        if text[end..].starts_with('(') {
            end += text[end..].find(')').map_or(0, |at| at + 1);
        }
        text.replace_range(open..end, &words);
    }
    while let Some(at) = text.find("](") {
        let (Some(open), Some(end)) = (text[..at].rfind('['), text[at..].find(')')) else {
            break;
        };
        let words = text[open + 1..at].to_string();
        text.replace_range(open..at + end + 1, &words);
    }
    // the docs send their reader on; the catalog has nowhere to send one
    if let Some(at) = text.find("See the module") {
        let end = text[at..].find(". ").map_or(text.len(), |end| at + end + 2);
        text.replace_range(at..end, "");
    }
    let text = text.replace("`super::", "`").replace("`crate::", "`");
    text.trim_end().to_string()
}

/// The body of the function in `examples.rs` named after the widget.
fn example(examples: &str, id: &str) -> String {
    let start = format!("\nfn {}(", id.replace('-', "_"));
    let at = examples
        .find(&start)
        .unwrap_or_else(|| panic!("tests/catalog/examples.rs has no example of {id}"));
    let body = &examples[at + 1..];
    let body = &body[body.find("{\n").expect("a function has a body") + 2..];
    let body = &body[..body.find("\n}\n").expect("a function ends") + 1];
    let lines = body
        .lines()
        .map(|line| line.strip_prefix("    ").unwrap_or(line));
    lines.collect::<Vec<_>>().join("\n")
}
