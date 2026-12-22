use ungrammar::{Grammar, Rule};

/// Maps ungram node name → Rule variant name when they differ.
fn node_to_rule(name: &str) -> &str {
    match name {
        "BinaryExpr" => "ExpressionBinary",
        "UnaryExpr" => "ExpressionUnary",
        "PostfixExpr" => "ExpressionPostfix",
        "TernaryExpr" => "ExpressionTernary",
        "ParenExpr" => "ExpressionParenthesis",
        "Argument" => "ArgumentDeclaration",
        "ArgumentSlot" => "Argument",
        "MissingIndexTerm" => "IndexTerm",
        "ErrorNode" => "Error",
        other => other,
    }
}

pub(super) struct EnumVariant {
    pub(super) variant: String,
    pub(super) ty: String,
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

/// A node-typed field of a struct node.
pub(super) struct Field {
    pub(super) name: String,
    pub(super) ty: String,
    pub(super) many: bool,
}

/// A node whose rule is not an alternation: becomes a struct.
pub(super) struct StructNode {
    pub(super) name: String,
    /// The `Rule` variant the node casts from.
    pub(super) rule: String,
    pub(super) fields: Vec<Field>,
}

/// A node whose rule is an alternation: becomes an enum.
pub(super) struct EnumNode {
    pub(super) name: String,
    pub(super) variants: Vec<EnumVariant>,
}

/// The grammar lowered into what the generators need, with nodes sorted
/// by name so the output is deterministic.
pub(super) struct AstSrc {
    pub(super) structs: Vec<StructNode>,
    pub(super) enums: Vec<EnumNode>,
}

impl AstSrc {
    pub(super) fn lower(grammar: &Grammar) -> Self {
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
