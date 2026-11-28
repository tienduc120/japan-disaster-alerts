//! This service's domain: the rules that keep its values valid. `no_std` keeps I/O, threads, and the clock out; time
//! arrives as a value (ADR-0006).
#![no_std]

extern crate alloc;

mod alert;
mod filter;
mod intensity;
mod location;
mod prefecture;

pub use alert::{Alert, AlertError, AlertId, AlertKind, Area};
pub use filter::{Decision, Filter, REMEMBER_FOR};
pub use intensity::{Intensity, IntensityError};
pub use location::{Location, LocationError};
pub use prefecture::{Prefecture, PrefectureError, Region};
