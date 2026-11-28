//! Errors as a person reads them in the log: the error and every cause under it.

use std::error::Error;
use std::fmt::Write as _;

/// `top: cause: deeper cause`. A cause never carries a webhook address: those are scrubbed where they arise.
pub(crate) fn describe(error: &dyn Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(inner) = cause {
        // Writing to a String cannot fail.
        if write!(text, ": {inner}").is_err() {
            break;
        }
        cause = inner.source();
    }
    text
}
