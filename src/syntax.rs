use anyhow::{Context, Result};
use std::path::Path;
use tree_sitter::{Language, Parser};

pub struct Definition {
    pub name: String,
    pub kind: String,
    pub first_line: usize,
    pub last_line: usize,
}

pub fn language(path: &Path) -> Option<Language> {
    Some(match path.extension()?.to_str()? {
        "rs" => tree_sitter_rust::LANGUAGE.into(),
        "ts" | "mts" | "cts" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        "tsx" => tree_sitter_typescript::LANGUAGE_TSX.into(),
        _ => return None,
    })
}

pub struct CallSite {
    pub name: String,
    pub line: usize,
}

#[derive(Default)]
pub struct Syntax {
    pub definitions: Vec<Definition>,
    pub calls: Vec<CallSite>,
}

pub fn parse(language: Language, text: &str) -> Result<Syntax> {
    let mut parser = Parser::new();
    parser.set_language(&language)?;
    let tree = parser
        .parse(text, None)
        .context("the syntax parser did not produce a tree")?;
    let mut pending = vec![tree.root_node()];
    let mut syntax = Syntax::default();
    while let Some(node) = pending.pop() {
        if matches!(
            node.kind(),
            "function_item"
                | "struct_item"
                | "enum_item"
                | "union_item"
                | "trait_item"
                | "type_item"
                | "const_item"
                | "static_item"
                | "mod_item"
                | "function_declaration"
                | "generator_function_declaration"
                | "class_declaration"
                | "abstract_class_declaration"
                | "interface_declaration"
                | "enum_declaration"
                | "type_alias_declaration"
                | "method_definition"
                | "method_signature"
                | "variable_declarator"
        ) {
            if let Some(name) = node.child_by_field_name("name") {
                if matches!(
                    name.kind(),
                    "identifier"
                        | "type_identifier"
                        | "property_identifier"
                        | "private_property_identifier"
                ) {
                    syntax.definitions.push(Definition {
                        name: name.utf8_text(text.as_bytes())?.into(),
                        kind: node.kind().into(),
                        first_line: node.start_position().row + 1,
                        last_line: node.end_position().row
                            + usize::from(node.end_position().column != 0),
                    });
                }
            }
        }
        if node.kind() == "call_expression" {
            if let Some(function) = node.child_by_field_name("function") {
                let name = match function.kind() {
                    "identifier" => Some(function),
                    "scoped_identifier" => function.child_by_field_name("name"),
                    "member_expression" => function.child_by_field_name("property"),
                    "field_expression" => function.child_by_field_name("field"),
                    _ => None,
                };
                if let Some(name) = name {
                    syntax.calls.push(CallSite {
                        name: name.utf8_text(text.as_bytes())?.into(),
                        line: node.start_position().row + 1,
                    });
                }
            }
        }
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor));
    }
    syntax
        .definitions
        .sort_by_key(|definition| definition.first_line);
    syntax.calls.sort_by_key(|call| call.line);
    Ok(syntax)
}
