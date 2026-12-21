//! In-memory text store keyed by document URI. MVP uses **full** document sync,
//! so `didChange` replaces the whole text (LSP.md §1/§3).

use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct Document {
    pub text: String,
    /// LSP document version, when the client provides one. Used to gate
    /// diagnostics so a stale publish cannot overwrite a newer one.
    pub version: Option<i64>,
}

#[derive(Default)]
pub struct DocumentStore {
    docs: HashMap<String, Document>,
}

impl DocumentStore {
    pub fn open(&mut self, uri: &str, text: String, version: Option<i64>) {
        self.docs
            .insert(uri.to_string(), Document { text, version });
    }

    /// Full-text replacement. Returns `false` if the document is not open.
    pub fn change(&mut self, uri: &str, text: String, version: Option<i64>) -> bool {
        match self.docs.get_mut(uri) {
            Some(doc) => {
                doc.text = text;
                if version.is_some() {
                    doc.version = version;
                }
                true
            }
            None => false,
        }
    }

    /// Re-validates on save; uses inline text when the client sends it.
    /// Returns `false` if the document is not open.
    pub fn save(&mut self, uri: &str, text: Option<String>) -> bool {
        match self.docs.get_mut(uri) {
            Some(doc) => {
                if let Some(text) = text {
                    doc.text = text;
                }
                true
            }
            None => false,
        }
    }

    /// Drops the document. Returns `false` if it was not open.
    pub fn close(&mut self, uri: &str) -> bool {
        self.docs.remove(uri).is_some()
    }

    pub fn get(&self, uri: &str) -> Option<&Document> {
        self.docs.get(uri)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_change_save_close_lifecycle() {
        let mut store = DocumentStore::default();
        assert!(store.get("file:///a.lz").is_none());

        store.open("file:///a.lz", "lowkey x = 1".into(), Some(1));
        let doc = store.get("file:///a.lz").unwrap();
        assert_eq!(doc.text, "lowkey x = 1");
        assert_eq!(doc.version, Some(1));

        assert!(store.change("file:///a.lz", "lowkey x = 2".into(), Some(2)));
        assert_eq!(store.get("file:///a.lz").unwrap().text, "lowkey x = 2");
        assert_eq!(store.get("file:///a.lz").unwrap().version, Some(2));

        // Changing an unknown document is a no-op.
        assert!(!store.change("file:///missing.lz", String::new(), None));

        assert!(store.save("file:///a.lz", Some("lowkey x = 3".into())));
        assert_eq!(store.get("file:///a.lz").unwrap().text, "lowkey x = 3");

        assert!(store.close("file:///a.lz"));
        assert!(store.get("file:///a.lz").is_none());
        assert!(!store.close("file:///a.lz"));
    }

    #[test]
    fn change_without_version_keeps_existing_version() {
        let mut store = DocumentStore::default();
        store.open("file:///a.lz", "x".into(), Some(7));
        store.change("file:///a.lz", "y".into(), None);
        assert_eq!(store.get("file:///a.lz").unwrap().version, Some(7));
    }
}
