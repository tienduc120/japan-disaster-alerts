//! One of JMA's Atom feeds: the telegrams it has published, each with JMA's own one-paragraph summary.

use jiff::Timestamp;

use super::xml::{Visitor, XmlError, walk};

/// How many underscore-separated parts a telegram's file name has: time, a serial, type, area code.
const FILE_NAME_PARTS: usize = 4;

/// One line of a feed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Entry {
    id: String,
    title: String,
    content: String,
    updated: Option<Timestamp>,
}

#[derive(Debug, thiserror::Error)]
pub enum FeedError {
    #[error("the feed could not be read")]
    Xml(#[from] XmlError),
    #[error("the document is not an Atom feed")]
    NotAFeed,
}

impl Entry {
    /// `id` is the address of the telegram's XML.
    pub fn new(id: &str, title: &str, content: &str, updated: Option<Timestamp>) -> Self {
        Self {
            id: id.to_owned(),
            title: title.to_owned(),
            content: content.to_owned(),
            updated,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    /// JMA's own summary of the telegram.
    pub fn content(&self) -> &str {
        &self.content
    }

    pub const fn updated(&self) -> Option<Timestamp> {
        self.updated
    }

    /// The telegram's file name without `.xml`. It is unique to the telegram, so it identifies the alert.
    pub fn name(&self) -> Option<&str> {
        let last = self.id.rsplit('/').next()?;
        last.strip_suffix(".xml").filter(|name| !name.is_empty())
    }

    /// JMA's telegram type code, such as `VXSE53`, read from the file name because that is stable, unlike the title.
    pub fn type_code(&self) -> Option<&str> {
        self.name_part(2)
    }

    /// The last part of the file name: the forecast area or office the telegram belongs to.
    pub fn area_code(&self) -> Option<&str> {
        self.name_part(3)
    }

    fn name_part(&self, index: usize) -> Option<&str> {
        let parts: Vec<&str> = self.name()?.split('_').collect();
        if parts.len() == FILE_NAME_PARTS {
            parts.get(index).copied()
        } else {
            None
        }
    }
}

/// Reads an Atom feed.
pub fn parse_feed(data: &[u8]) -> Result<Vec<Entry>, FeedError> {
    let mut reader = FeedReader::default();
    walk(data, &mut reader)?;
    if reader.is_feed {
        Ok(reader.entries)
    } else {
        Err(FeedError::NotAFeed)
    }
}

#[derive(Default)]
struct FeedReader {
    is_feed: bool,
    entries: Vec<Entry>,
}

impl Visitor for FeedReader {
    fn start(&mut self, path: &str, _attributes: &[(String, String)]) {
        match path {
            "feed" => self.is_feed = true,
            "feed/entry" => self.entries.push(Entry::default()),
            _ => {}
        }
    }

    fn text(&mut self, path: &str, text: &str) {
        let Some(entry) = self.entries.last_mut() else { return };
        let text = text.trim();
        match path {
            "feed/entry/id" => text.clone_into(&mut entry.id),
            "feed/entry/title" => text.clone_into(&mut entry.title),
            "feed/entry/content" => text.clone_into(&mut entry.content),
            // An unreadable time leaves it unset; the entry is still worth reading.
            "feed/entry/updated" => entry.updated = text.parse().ok(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
