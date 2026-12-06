use std::path::Path;

use snafu::ResultExt;
use tap::prelude::*;

use crate::error::{IoSnafu, Result};

pub fn read_file(path: &Path) -> Result<String> {
    std::fs::read_to_string(path)
        .context(IoSnafu { path })
        .tap_ok(|_| tracing::debug!(path = %path.display(), "read file"))
}

pub fn read_file_bytes(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path)
        .context(IoSnafu { path })
        .tap_ok(|_| tracing::debug!(path = %path.display(), "read file bytes"))
}
