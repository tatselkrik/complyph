//! Explicit local DOCX handoff from TugmaPH. No applicant record travels with it.
use complyph_core::{Document, DocumentKind};
use std::{
    ffi::OsString,
    path::{Component, PathBuf},
};

pub(crate) struct Offer {
    pub document: Document,
    pub source: complyph_paths::FileGuard,
}

impl Offer {
    pub fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Self, &'static str> {
        const USAGE: &str = "Choose one saved Word offer (.docx) on a local drive.";
        let path = PathBuf::from(args.next().ok_or(USAGE)?);
        if args.next().is_some()
            || !path.is_absolute()
            || DocumentKind::from_path(&path) != Some(DocumentKind::Docx)
            || path.components().any(|part| match part {
                Component::Normal(s) => s.as_encoded_bytes().contains(&b':'),
                Component::ParentDir | Component::CurDir => true,
                _ => false,
            })
            || !complyph_paths::local_path(&path)
        {
            return Err(USAGE);
        }
        // Pin the regular file and its parent chain through the first isolated read.
        let source = complyph_paths::read_file(&path).map_err(|_| USAGE)?;
        let document = Document::for_review(&path).map_err(|_| USAGE)?;
        Ok(Self { document, source })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_local_docx_can_be_handed_off() {
        let temp = tempfile::tempdir().unwrap();
        let parse = |p: &std::path::Path| Offer::parse(std::iter::once(p.as_os_str().to_owned()));
        let file = temp.path().join("offer.docx");
        assert!(parse(&file).is_err());
        std::fs::write(&file, "test").unwrap();
        assert!(parse(&file).is_ok());
        let name = file.into_os_string();
        assert!(Offer::parse([name.clone(), name].into_iter()).is_err());
        for name in ["offer.pdf", "offer.docm", "offer.docx.exe"] {
            let p = temp.path().join(name);
            std::fs::write(&p, "test").unwrap();
            assert!(parse(&p).is_err());
        }
        let folder = temp.path().join("folder.docx");
        std::fs::create_dir(&folder).unwrap();
        assert!(parse(&folder).is_err());
        #[cfg(unix)]
        {
            let link = temp.path().join("link.docx");
            std::os::unix::fs::symlink(temp.path().join("offer.docx"), &link).unwrap();
            assert!(parse(&link).is_err());
        }
        #[cfg(windows)]
        {
            assert!(parse(std::path::Path::new(r"\\server\share\offer.docx")).is_err());
            assert!(parse(&temp.path().join("offer.docx:stream.docx")).is_err());
        }
    }
}
