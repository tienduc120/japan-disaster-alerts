//! Earthquake early warnings (緊急地震速報, warnings only) from P2P Quake's live WebSocket stream.
//!
//! P2P Quake is a community service that receives JMA's warnings from a licensed distributor and republishes them. It
//! says plainly that content and delivery are not guaranteed, that nothing is re-sent after an outage, and that it is
//! not recommended as an early-warning service. This is a convenience on top of that, not a replacement for the alerts
//! a Japanese phone receives.

mod decode;
mod stream;

pub use decode::{Decoded, EewError, Frame, decode};
pub use stream::{EewStream, StreamConfig, StreamError, StreamStatus};
