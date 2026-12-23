//! M3: header chain state.
//!
//! [`check`] decides from the 1,487 header bytes alone. [`index`] tracks parents, forks and
//! accumulated work. [`store`] makes both survive a restart. Nothing here reads transactions,
//! talks to peers or claims consensus. See `docs/chain-state.md` for the open rules.
pub mod check;
#[path = "../../modules/header.rs"]
pub mod header;
pub mod index;
pub mod store;
