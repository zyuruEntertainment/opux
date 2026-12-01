use tar::EntryType;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Directory,
}

pub fn classify_entry_type(t: EntryType) -> Result<EntryKind, crate::error::PxError> {
    if t.is_file() {
        Ok(EntryKind::File)
    } else if t.is_dir() {
        Ok(EntryKind::Directory)
    } else {
        Err(crate::error::PxError::UnsupportedEntryType(format!(
            "{:?}",
            t
        )))
    }
}
