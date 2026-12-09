use anyhow::Result;
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use ungrammar::{Grammar, Rule};

#[derive(clap::Args)]
pub struct Args {}

/// Maps ungram node name → Rule variant name when they differ.
fn node_to_rule(name: &str) -> &str {
    match name {
        "BinaryExpr" => "ExpressionBinary",
        "UnaryExpr" => "ExpressionUnary",
        "TernaryExpr" => "ExpressionTernary",
        "ParenExpr" => "ExpressionParenthesis",
        "Argument" => "ArgumentDeclaration",
        "ErrorNode" => "Error",
        other => other,
    }
}

struct EnumVariant {
    variant: String,
    ty: String,
}

fn enum_variants(grammar: &Grammar, rule: &Rule) -> Vec<EnumVariant> {
    let Rule::Alt(arms) = rule else {
        panic!("enum_variants called on non-Alt rule");
    };
    arms.iter()
        .map(|arm| match arm {
            Rule::Labeled { label, rule } => {
                let Rule::Node(node_ref) = rule.as_ref() else {
                    panic!("labeled arm is not a Node");
                };
                EnumVariant {
                    variant: label.clone(),
                    ty: grammar[*node_ref].name.clone(),
                }
            }
            Rule::Node(node_ref) => {
                let name = grammar[*node_ref].name.clone();
                EnumVariant {
                    variant: name.clone(),
                    ty: name,
                }
            }
            _ => panic!("unexpected rule kind in Alt arm"),
        })
        .collect()
}

/// Fields whose accessor is hand-written even though the codegen could
/// generate one, because the plain "first child of type T" lookup would be
/// wrong for them.
const MANUAL_FIELDS: &[(&str, &str)] = &[
    // Only the expression after `=` counts as the default value.
    ("Argument", "default"),
];

/// A node-typed field of a struct node.
struct Field {
    name: String,
    ty: String,
    many: bool,
}

/// A node whose rule is not an alternation: becomes a struct.
struct StructNode {
    name: String,
    /// The `Rule` variant the node casts from.
    rule: String,
    fields: Vec<Field>,
}

/// A node whose rule is an alternation: becomes an enum.
struct EnumNode {
    name: String,
    variants: Vec<EnumVariant>,
}

/// The grammar lowered into what the generators need, with nodes sorted
/// by name so the output is deterministic.
struct AstSrc {
    structs: Vec<StructNode>,
    enums: Vec<EnumNode>,
}

impl AstSrc {
    fn lower(grammar: &Grammar) -> Self {
        let mut nodes: Vec<_> = grammar.iter().collect();
        nodes.sort_by_key(|n| &grammar[*n].name);

        let mut structs = Vec::new();
        let mut enums = Vec::new();
        for n in nodes {
            let data = &grammar[n];
            if matches!(data.rule, Rule::Alt(_)) {
                enums.push(EnumNode {
                    name: data.name.clone(),
                    variants: enum_variants(grammar, &data.rule),
                });
            } else {
                structs.push(StructNode {
                    name: data.name.clone(),
                    rule: node_to_rule(&data.name).to_owned(),
                    fields: struct_fields(grammar, &data.rule),
                });
            }
        }
        AstSrc { structs, enums }
    }
}

fn snake_case(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// The node-typed fields of a struct node's rule, in grammar order.
/// Token literals are skipped.
fn struct_fields(grammar: &Grammar, rule: &Rule) -> Vec<Field> {
    fn collect(grammar: &Grammar, rule: &Rule, label: Option<&str>, out: &mut Vec<Field>) {
        match rule {
            Rule::Seq(rules) => {
                for r in rules {
                    collect(grammar, r, None, out);
                }
            }
            Rule::Labeled { label, rule } => collect(grammar, rule, Some(label), out),
            Rule::Opt(inner) => collect(grammar, inner, label, out),
            Rule::Node(node) => {
                let ty = grammar[*node].name.clone();
                out.push(Field {
                    name: label.map_or_else(|| snake_case(&ty), str::to_owned),
                    ty,
                    many: false,
                });
            }
            Rule::Rep(inner) => {
                let Rule::Node(node) = inner.as_ref() else {
                    panic!("repetition of a non-node rule is not supported");
                };
                let ty = grammar[*node].name.clone();
                out.push(Field {
                    name: label.map_or_else(|| format!("{}s", snake_case(&ty)), str::to_owned),
                    ty,
                    many: true,
                });
            }
            Rule::Token(_) => {}
            Rule::Alt(_) => panic!("alternation inside a struct node is not supported"),
        }
    }
    let mut out = Vec::new();
    collect(grammar, rule, None, &mut out);
    out
}

/// Accessors for the fields a plain child lookup can serve. A field whose
/// type occurs more than once in the node (`lhs`/`rhs`, the ternary
/// branches) needs positional logic, so it is left to a hand-written impl,
/// as are the fields listed in [`MANUAL_FIELDS`].
fn gen_accessors(name: &str, fields: &[Field]) -> TokenStream {
    let accessors: Vec<_> = fields
        .iter()
        .filter(|f| fields.iter().filter(|g| g.ty == f.ty).count() == 1)
        .filter(|f| !MANUAL_FIELDS.contains(&(name, f.name.as_str())))
        .map(|f| {
            let method = format_ident!("{}", f.name);
            let ty = format_ident!("{}", f.ty);
            if f.many {
                quote! {
                    pub fn #method(&self) -> impl Iterator<Item = #ty<'t>> + 't {
                        self.children()
                    }
                }
            } else {
                quote! {
                    pub fn #method(&self) -> Option<#ty<'t>> {
                        self.child()
                    }
                }
            }
        })
        .collect();
    if accessors.is_empty() {
        return TokenStream::new();
    }
    let name = format_ident!("{name}");
    quote! {
        impl<'t> #name<'t> {
            #( #accessors )*
        }
    }
}

fn gen_struct_node(node: &StructNode) -> TokenStream {
    let name = format_ident!("{}", node.name);
    let rule = format_ident!("{}", node.rule);
    quote! {
        #[derive(Debug, Clone, Copy)]
        pub struct #name<'t> {
            pub(crate) node: NodeRef,
            pub(crate) cst: &'t Cst<'t>,
        }

        impl<'t> AstNode<'t> for #name<'t> {
            fn can_cast(rule: Rule) -> bool {
                rule == Rule::#rule
            }
            fn cast(node: NodeRef, cst: &'t Cst<'t>) -> Option<Self> {
                if cst.match_rule(node, Rule::#rule) {
                    Some(Self { node, cst })
                } else {
                    None
                }
            }
            fn syntax(&self) -> NodeRef { self.node }
            fn cst(&self) -> &'t Cst<'t> { self.cst }
        }
    }
}

fn gen_enum_node(node: &EnumNode) -> TokenStream {
    let name = format_ident!("{}", node.name);
    let variants = &node.variants;

    let variant_idents: Vec<_> = variants
        .iter()
        .map(|v| format_ident!("{}", v.variant))
        .collect();
    let type_idents: Vec<_> = variants.iter().map(|v| format_ident!("{}", v.ty)).collect();

    // cast: first arm starts the chain, rest use or_else
    let first_ty = &type_idents[0];
    let first_variant = &variant_idents[0];
    let rest_cast = type_idents[1..]
        .iter()
        .zip(variant_idents[1..].iter())
        .map(|(ty, variant)| {
            quote! { .or_else(|| #ty::cast(node, cst).map(Self::#variant)) }
        });

    quote! {
        #[derive(Debug, Clone, Copy)]
        pub enum #name<'t> {
            #( #variant_idents(#type_idents<'t>), )*
        }

        impl<'t> AstNode<'t> for #name<'t> {
            fn can_cast(rule: Rule) -> bool {
                #( #type_idents::can_cast(rule) )||*
            }
            fn cast(node: NodeRef, cst: &'t Cst<'t>) -> Option<Self> {
                #first_ty::cast(node, cst)
                    .map(Self::#first_variant)
                    #( #rest_cast )*
            }
            fn syntax(&self) -> NodeRef {
                match self {
                    #( Self::#variant_idents(n) => n.syntax(), )*
                }
            }
            fn cst(&self) -> &'t Cst<'t> {
                match self {
                    #( Self::#variant_idents(n) => n.cst(), )*
                }
            }
        }
    }
}

/// `AnyNode`: one variant per struct node, `From` impls from every node
/// type (enum nodes flatten into their variant's struct), and
/// `child_nodes`, which calls each ungram field's accessor in grammar
/// order. Hand-written accessors are called by the same name, so a field
/// left out of the generated accessors must still be implemented by hand.
fn gen_any_node(src: &AstSrc) -> TokenStream {
    let names: Vec<_> = src
        .structs
        .iter()
        .map(|s| format_ident!("{}", s.name))
        .collect();
    let name_strs: Vec<_> = src.structs.iter().map(|s| s.name.as_str()).collect();

    let child_arms = src.structs.iter().map(|s| {
        let name = format_ident!("{}", s.name);
        let fields = &s.fields;
        // `Option` and iterators both feed `extend`, so single and
        // repeated fields need no separate case.
        let pushes = fields.iter().map(|f| {
            let method = format_ident!("{}", f.name);
            quote! { out.extend(n.#method().map(AnyNode::from)); }
        });
        if fields.is_empty() {
            quote! { AnyNode::#name(_) => {} }
        } else {
            quote! { AnyNode::#name(n) => { #( #pushes )* } }
        }
    });

    let enum_froms = src.enums.iter().map(|e| {
        let name = format_ident!("{}", e.name);
        let variant_idents = e.variants.iter().map(|v| format_ident!("{}", v.variant));
        quote! {
            impl<'t> From<#name<'t>> for AnyNode<'t> {
                fn from(node: #name<'t>) -> Self {
                    match node {
                        #( #name::#variant_idents(n) => AnyNode::from(n), )*
                    }
                }
            }
        }
    });

    let first = &names[0];
    let rest = &names[1..];

    quote! {
        /// Any struct node of the AST.
        #[derive(Debug, Clone, Copy)]
        pub enum AnyNode<'t> {
            #( #names(#names<'t>), )*
        }

        #(
            impl<'t> From<#names<'t>> for AnyNode<'t> {
                fn from(node: #names<'t>) -> Self {
                    AnyNode::#names(node)
                }
            }
        )*

        #( #enum_froms )*

        impl<'t> AstNode<'t> for AnyNode<'t> {
            fn can_cast(rule: Rule) -> bool {
                #( #names::can_cast(rule) )||*
            }
            fn cast(node: NodeRef, cst: &'t Cst<'t>) -> Option<Self> {
                #first::cast(node, cst)
                    .map(AnyNode::#first)
                    #( .or_else(|| #rest::cast(node, cst).map(AnyNode::#rest)) )*
            }
            fn syntax(&self) -> NodeRef {
                match self {
                    #( AnyNode::#names(n) => n.syntax(), )*
                }
            }
            fn cst(&self) -> &'t Cst<'t> {
                match self {
                    #( AnyNode::#names(n) => n.cst(), )*
                }
            }
        }

        impl<'t> AnyNode<'t> {
            /// The node's type name, e.g. `"BinaryExpr"`.
            pub fn kind_name(&self) -> &'static str {
                match self {
                    #( AnyNode::#names(_) => #name_strs, )*
                }
            }

            /// The node's AST children: every ungram field's accessor, in
            /// grammar order (not necessarily document order).
            pub fn child_nodes(&self) -> Vec<AnyNode<'t>> {
                let mut out = Vec::new();
                match self {
                    #( #child_arms )*
                }
                out
            }
        }
    }
}

pub fn run(_args: Args) -> Result<std::process::ExitCode> {
    let workspace_root = workspace_root()?;
    let ungram_path = workspace_root.join("crates/ast/erabasic.ungram");
    let out_path = workspace_root.join("crates/ast/src/generated.rs");

    let text = std::fs::read_to_string(&ungram_path)?;
    let grammar: Grammar = text.parse()?;

    let src = AstSrc::lower(&grammar);

    let struct_items: TokenStream = src
        .structs
        .iter()
        .flat_map(|s| [gen_struct_node(s), gen_accessors(&s.name, &s.fields)])
        .collect();
    let enum_items: TokenStream = src.enums.iter().map(gen_enum_node).collect();
    let any_node = gen_any_node(&src);

    let file: syn::File = syn::parse2(quote! {
        use lelwel_erabasic_ym::parser::{Cst, NodeRef, Rule, Span};
        use crate::node::AstNode;

        #struct_items
        #enum_items
        #any_node
    })?;

    let header = "//! Generated by `cargo xtask codegen`. Do not edit by hand.\n\
                  #![allow(unused_imports)]\n\n";
    let buf = format!("{header}{}", prettyplease::unparse(&file));

    if out_path.exists() && std::fs::read_to_string(&out_path)? == buf {
        println!("codegen: up to date — {}", out_path.display());
        return Ok(std::process::ExitCode::SUCCESS);
    }

    std::fs::write(&out_path, &buf)?;
    println!("codegen: wrote {}", out_path.display());
    Ok(std::process::ExitCode::SUCCESS)
}

fn workspace_root() -> Result<std::path::PathBuf> {
    let mut dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("Cargo.toml");
        if candidate.exists() && std::fs::read_to_string(&candidate)?.contains("[workspace]") {
            return Ok(dir);
        }
        anyhow::ensure!(dir.pop(), "workspace root not found");
    }
}
