//! PXterm importer library: MobaXterm session import.
//!
//! Modules:
//! - [`ini`] — CP1252/CRLF INI reader for `MobaXterm.ini` / `.mxtsessions` / `.moba`.
//! - [`session`] — session model and the `#109#0%host%22%...` line parser.
//! - [`crypto`] — MobaXterm password schemes (nibble-cipher and AES-256-CFB8).
//! - [`convert`] — JSON / ssh-config export.

pub mod convert;
pub mod crypto;
pub mod ini;
pub mod session;
