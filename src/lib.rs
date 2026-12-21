//! Exact polynomial arithmetic dynamics over Q.
pub mod arithmetic;
pub mod certificate;
pub mod construct;
pub mod examples;
pub mod generate;
pub mod graph;
pub mod parse;
pub mod polynomial;
pub mod portrait;
pub mod search;

pub type Result<T> = std::result::Result<T, String>;
pub fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(message.into()) }
}
pub mod analysis;
pub mod batch;
pub mod catalogue;
pub mod census;
pub mod cofactor;
pub mod collection;
pub mod discovery;
pub mod fibre;
mod moment;
pub mod pte_library;
pub mod research;
pub mod roots;
pub mod signature;
