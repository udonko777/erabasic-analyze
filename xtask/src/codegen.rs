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

fn gen_struct_node(name: &str, rule: &str) -> TokenStream {
    let name = format_ident!("{name}");
    let rule = format_ident!("{rule}");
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

fn gen_enum_node(name: &str, variants: &[EnumVariant]) -> TokenStream {
    let name = format_ident!("{name}");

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

        impl<'t> #name<'t> {
            pub fn cast(node: NodeRef, cst: &'t Cst<'t>) -> Option<Self> {
                #first_ty::cast(node, cst)
                    .map(Self::#first_variant)
                    #( #rest_cast )*
            }
            pub fn syntax(&self) -> NodeRef {
                match self {
                    #( Self::#variant_idents(n) => n.syntax(), )*
                }
            }
            pub fn cst(&self) -> &'t Cst<'t> {
                match self {
                    #( Self::#variant_idents(n) => n.cst(), )*
                }
            }
            pub fn span(&self) -> Span {
                self.cst().span(self.syntax())
            }
            pub fn text(&self) -> &'t str {
                &self.cst().source()[self.span()]
            }
        }
    }
}

pub fn run(_args: Args) -> Result<std::process::ExitCode> {
    let workspace_root = workspace_root()?;
    let ungram_path = workspace_root.join("crates/ast/erabasic.ungram");
    let out_path = workspace_root.join("crates/ast/src/generated.rs");

    let src = std::fs::read_to_string(&ungram_path)?;
    let grammar: Grammar = src.parse()?;

    // Stable ordering: sort by name so the file is deterministic.
    let mut nodes: Vec<_> = grammar.iter().collect();
    nodes.sort_by_key(|n| &grammar[*n].name);

    let struct_items: TokenStream = nodes
        .iter()
        .filter(|n| !matches!(grammar[**n].rule, Rule::Alt(_)))
        .map(|n| {
            let data = &grammar[*n];
            gen_struct_node(&data.name, node_to_rule(&data.name))
        })
        .collect();

    let enum_items: TokenStream = nodes
        .iter()
        .filter(|n| matches!(grammar[**n].rule, Rule::Alt(_)))
        .map(|n| {
            let data = &grammar[*n];
            gen_enum_node(&data.name, &enum_variants(&grammar, &data.rule))
        })
        .collect();

    let file: syn::File = syn::parse2(quote! {
        use lelwel_erabasic_ym::parser::{Cst, NodeRef, Rule, Span};
        use crate::node::AstNode;

        #struct_items
        #enum_items
    })?;

    let header = "//! Generated by `cargo xtask codegen`. Do not edit by hand.\n\
                  #![allow(clippy::all, unused_imports)]\n\n";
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
