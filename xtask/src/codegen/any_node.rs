use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};

use super::model::{AstSrc, EnumNode, StructNode};

/// `AnyNode`: one variant per struct node, `From` impls from every node
/// type (enum nodes flatten into their variant's struct), and
/// `child_nodes`, which calls each ungram field's accessor in grammar
/// order. Hand-written accessors are called by the same name, so a field
/// left out of the generated accessors must still be implemented by hand.
pub(super) fn gen_any_node(src: &AstSrc) -> TokenStream {
    let names: Vec<_> = src
        .structs
        .iter()
        .map(|s| format_ident!("{}", s.name))
        .collect();

    let def = gen_def(&names);
    let struct_froms = gen_struct_froms(&names);
    let enum_froms = src.enums.iter().map(gen_enum_from);
    let ast_node_impl = gen_ast_node_impl(&names);
    let inherent_impl = gen_inherent_impl(&src.structs);

    quote! {
        #def
        #struct_froms
        #( #enum_froms )*
        #ast_node_impl
        #inherent_impl
    }
}

/// The `AnyNode` enum itself.
fn gen_def(names: &[Ident]) -> TokenStream {
    quote! {
        /// Any struct node of the AST.
        #[derive(Debug, Clone, Copy)]
        pub enum AnyNode<'t> {
            #( #names(#names<'t>), )*
        }
    }
}

/// `From<S>` for every struct node `S`: wraps it in its own variant.
fn gen_struct_froms(names: &[Ident]) -> TokenStream {
    quote! {
        #(
            impl<'t> From<#names<'t>> for AnyNode<'t> {
                fn from(node: #names<'t>) -> Self {
                    AnyNode::#names(node)
                }
            }
        )*
    }
}

/// `From<E>` for an enum node `E`: unwraps it and converts the struct
/// node inside.
fn gen_enum_from(node: &EnumNode) -> TokenStream {
    let name = format_ident!("{}", node.name);
    let variant_idents = node.variants.iter().map(|v| format_ident!("{}", v.variant));
    quote! {
        impl<'t> From<#name<'t>> for AnyNode<'t> {
            fn from(node: #name<'t>) -> Self {
                match node {
                    #( #name::#variant_idents(n) => AnyNode::from(n), )*
                }
            }
        }
    }
}

/// `AstNode` for `AnyNode`, delegating to whichever struct node matches.
fn gen_ast_node_impl(names: &[Ident]) -> TokenStream {
    let first = &names[0];
    let rest = &names[1..];
    quote! {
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
    }
}

/// `kind_name` and `child_nodes`.
fn gen_inherent_impl(structs: &[StructNode]) -> TokenStream {
    let names = structs.iter().map(|s| format_ident!("{}", s.name));
    let name_strs = structs.iter().map(|s| s.name.as_str());
    let child_arms = structs.iter().map(gen_child_arm);
    quote! {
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

/// One `child_nodes` match arm: push the results of each field's accessor.
fn gen_child_arm(node: &StructNode) -> TokenStream {
    let name = format_ident!("{}", node.name);
    if node.fields.is_empty() {
        return quote! { AnyNode::#name(_) => {} };
    }
    // `Option` and iterators both feed `extend`, so single and
    // repeated fields need no separate case.
    let pushes = node.fields.iter().map(|f| {
        let method = format_ident!("{}", f.name);
        quote! { out.extend(n.#method().map(AnyNode::from)); }
    });
    quote! { AnyNode::#name(n) => { #( #pushes )* } }
}
