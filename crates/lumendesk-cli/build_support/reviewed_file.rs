//! Keep compile-time license inputs inside the reviewed crate tree.

use std::{
    fs,
    io::{self, ErrorKind},
    path::{Component, Path, PathBuf},
};

fn is_link(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_REPARSE_POINT includes junctions and other reparse points.
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    false
}

/// Inspect each component below the trusted Cargo manifest directory before
/// opening or embedding the input. Do not follow directory links either.
pub fn reviewed_file(root: &Path, relative: &Path) -> io::Result<PathBuf> {
    let mut checked = root.to_path_buf();
    let mut components = relative.components().peekable();
    if components.peek().is_none() {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "empty reviewed file path",
        ));
    }
    while let Some(component) = components.next() {
        if !matches!(component, Component::Normal(_)) {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "invalid reviewed file path",
            ));
        }
        checked.push(component);
        let metadata = fs::symlink_metadata(&checked)?;
        if is_link(&metadata) {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                format!(
                    "reviewed file path contains a symlink or reparse point: {}",
                    checked.display()
                ),
            ));
        }
        if (components.peek().is_some() && !metadata.is_dir())
            || (components.peek().is_none() && !metadata.is_file())
        {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                format!("unexpected reviewed file path type: {}", checked.display()),
            ));
        }
    }
    Ok(checked)
}
