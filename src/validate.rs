use crate::error::{InvalidNameSnafu, Kind, Result};

/// Attribute names reserved by `keys.nix`'s schema for a given `Kind`.
/// `src/nix/keys.rs` treats `hostKeys` as a magic sentinel for the nested
/// `hostKeys = { "host" = "key"; };` container form; a host actually named
/// `hostKeys` is handled correctly by that module's value-type checks, but
/// rejecting it here too is a cheap second layer of defense against the
/// data-loss class of bug a reserved-name collision can cause.
fn is_reserved_name(kind: Kind, name: &str) -> bool {
    match kind {
        Kind::Host => name == "hostKeys",
        _ => false,
    }
}

pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn validate_name(kind: Kind, name: &str) -> Result<()> {
    (is_valid_name(name) && !is_reserved_name(kind, name))
        .then_some(())
        .ok_or_else(|| InvalidNameSnafu {
            kind,
            name: name.to_string(),
        })
        .map_err(|e| e.build())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_names() {
        assert!(is_valid_name("base"));
        assert!(is_valid_name("prod-1"));
        assert!(is_valid_name("web_server"));
        assert!(validate_name(Kind::Template, "base").is_ok());
    }

    #[test]
    fn test_invalid_names() {
        assert!(!is_valid_name(""));
        assert!(!is_valid_name("../evil"));
        assert!(!is_valid_name("--help"));
        assert!(!is_valid_name("-flag"));
        assert!(!is_valid_name("path/to/thing"));
        assert!(!is_valid_name("name with spaces"));
        assert!(validate_name(Kind::Template, "../evil").is_err());
    }

    #[test]
    fn test_validate_name_rejects_reserved_host_name() {
        assert!(validate_name(Kind::Host, "hostKeys").is_err());
        // "hostKeys" is only reserved for Kind::Host; other kinds (and
        // regular host names) are unaffected.
        assert!(validate_name(Kind::Service, "hostKeys").is_ok());
        assert!(validate_name(Kind::Host, "node-01").is_ok());
    }
}
