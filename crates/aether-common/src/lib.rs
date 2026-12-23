//! `aether-common`: shared leaf crate with endpoint constants and the
//! net↔UI message types, so `aether-net` and `aether-auth` never depend
//! on each other.

pub mod endpoints;
pub mod events;
