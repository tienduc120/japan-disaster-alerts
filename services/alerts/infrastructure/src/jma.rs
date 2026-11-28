//! JMA's public Atom feeds and XML telegrams: which telegrams are worth downloading, and how each becomes an alert.

mod feed;
mod poller;
mod telegram;
mod xml;

pub use feed::{Entry, FeedError, parse_feed};
pub use poller::{DownloadError, FeedStatus, JmaPoller, PollError, PollerConfig};
pub use telegram::{Decoded, TelegramError, decode, wanted};
pub use xml::XmlError;
