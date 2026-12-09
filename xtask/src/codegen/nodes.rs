use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use super::model::{EnumNode, Field, StructNode};

/// Fields whose accessor is hand-written even though the codegen could
/// generate one, because the plain "first child of type T" lookup would be
/// wrong for them.
const MANUAL_FIELDS: &[(&str, &str)] = &[
    // Only the expression after `=` counts as the default value.
    ("Argument", "default"),
];

/// Accessors for the fields a plain child lookup can serve. A field whose
/// type occurs more than once in the node (`lhs`/`rhs`, the ternary
/// branches) needs positional logic, so it is left to a hand-written impl,
/// as are the fields listed in [`MANUAL_FIELDS`].
pub(super) fn gen_accessors(name: &str, fields: &[Field]) -> TokenStream {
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

pub(super) fn gen_struct_node(node: &StructNode) -> TokenStream {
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

pub(super) fn gen_enum_node(node: &EnumNode) -> TokenStream {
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
