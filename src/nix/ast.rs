use std::path::Path;

use rnix::ast;
use snafu::OptionExt;

use crate::error::{NixParseSnafu, Result};

pub fn parse_ast(src: &str, logical_path: &Path) -> Result<rnix::Parse<rnix::Root>> {
    let parse = rnix::Root::parse(src);
    let errors = parse.errors();
    if !errors.is_empty() {
        return NixParseSnafu {
            path: logical_path.to_path_buf(),
            reason: format!("syntax errors: {:?}", errors),
        }
        .fail();
    }
    Ok(parse)
}

const MAX_UNWRAP_DEPTH: usize = 32;

pub fn unwrap_attr_set(mut expr: ast::Expr) -> Option<ast::AttrSet> {
    for _ in 0..MAX_UNWRAP_DEPTH {
        match expr {
            ast::Expr::AttrSet(s) => return Some(s),
            ast::Expr::Paren(p) => expr = p.expr()?,
            ast::Expr::Lambda(l) => expr = l.body()?,
            ast::Expr::LetIn(let_in) => expr = let_in.body()?,
            _ => return None,
        }
    }
    None
}

pub fn attr_to_name(attr: &ast::Attr) -> Option<String> {
    match attr {
        ast::Attr::Ident(ident) => Some(ident.to_string()),
        ast::Attr::Str(s) => {
            // `s.to_string()` returns the raw source text (including Nix
            // escape sequences like `\"`, `\\`, `\n`), so naively
            // stripping only the leading/trailing literal `"` characters
            // (the previous approach) does not actually unescape the
            // name. `normalized_parts()` performs real Nix string
            // unescaping. A dynamically-interpolated attr name (e.g.
            // `"${foo}"`) has no single static name, so return None for
            // any string containing an interpolation part rather than
            // silently concatenating only the literal pieces.
            let mut name = String::new();
            for part in s.normalized_parts() {
                match part {
                    ast::InterpolPart::Literal(lit) => name.push_str(&lit),
                    ast::InterpolPart::Interpolation(_) => return None,
                }
            }
            Some(name)
        }
        _ => None,
    }
}

pub fn parse_root_attr_set(src: &str, path: &Path) -> Result<ast::AttrSet> {
    let parse = parse_ast(src, path)?;
    let root_expr = parse.tree().expr().context(NixParseSnafu {
        path: path.to_path_buf(),
        reason: "empty Nix expression",
    })?;
    unwrap_attr_set(root_expr).context(NixParseSnafu {
        path: path.to_path_buf(),
        reason: "expected attribute set at root",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rnix::ast::HasEntry;

    /// Parses `content` as a root attrset and returns the first-segment
    /// `Attr` node of its first entry, for exercising `attr_to_name`
    /// directly against real parsed AST nodes.
    fn first_attr(content: &str) -> ast::Attr {
        let root = parse_root_attr_set(content, Path::new("test.nix")).unwrap();
        root.attrpath_values()
            .next()
            .unwrap()
            .attrpath()
            .unwrap()
            .attrs()
            .next()
            .unwrap()
    }

    #[test]
    fn test_attr_to_name_plain_ident() {
        let attr = first_attr("{ node-01 = \"x\"; }");
        assert_eq!(attr_to_name(&attr), Some("node-01".to_string()));
    }

    #[test]
    fn test_attr_to_name_plain_quoted_string() {
        let attr = first_attr(r#"{ "node-01" = "x"; }"#);
        assert_eq!(attr_to_name(&attr), Some("node-01".to_string()));
    }

    #[test]
    fn test_attr_to_name_unescapes_nix_string_escapes() {
        // Regression test: the previous implementation used
        // `s.to_string().trim_matches('"')`, which strips only literal
        // leading/trailing quote characters from the raw source text —
        // it does not perform real Nix string unescaping. A quoted
        // attribute name containing an escape sequence must decode to
        // what Nix itself would evaluate it to.
        let attr = first_attr(r#"{ "node\\01" = "x"; }"#);
        assert_eq!(attr_to_name(&attr), Some("node\\01".to_string()));

        let attr = first_attr(r#"{ "node\"01" = "x"; }"#);
        assert_eq!(attr_to_name(&attr), Some("node\"01".to_string()));
    }

    #[test]
    fn test_attr_to_name_returns_none_for_dynamic_interpolation() {
        // A dynamically-interpolated attr name has no single static
        // name; attr_to_name must not silently concatenate just the
        // literal fragments around the interpolation.
        let attr = first_attr(r#"{ "${builtins.toString 1}" = "x"; }"#);
        assert_eq!(attr_to_name(&attr), None);
    }
}
