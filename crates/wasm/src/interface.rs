//! The data types of this module's interface: those shared with the network module, from
//! `chain-reaction-wasm-interface` [ref:wasm-interface-types], and those of playing against the
//! computer in [`computer`] and of the analysis of a position in [`analysis`], which follow the
//! same rules.

pub mod analysis;
pub mod computer;

pub use chain_reaction_wasm_interface::*;
