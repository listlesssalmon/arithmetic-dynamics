use crate::{
    exact::Q,
    math::{Result, rationals},
};
#[cfg(feature = "manuscript-certificates")]
use crate::{exact::Z, math::Poly};
#[cfg(feature = "manuscript-certificates")]
pub const MAPS: &str = include_str!("../certificates/legacy/maps.tsv");
pub const PAIRS: &str = include_str!("../data/pte.tsv");
pub const EXTRA: &str = include_str!("../data/extra-pte.tsv");
#[cfg(feature = "manuscript-certificates")]
pub const FIBRES: &str = include_str!("../certificates/legacy/fibres.tsv");
#[cfg(feature = "manuscript-certificates")]
pub const CYCLES: &str = include_str!("../certificates/legacy/cycles.tsv");
#[cfg(feature = "manuscript-certificates")]
pub const TAILS: &str = include_str!("../certificates/legacy/tails.tsv");
pub const CYCLE_SETS: &str = include_str!("../data/cycles-sets.tsv");
pub const TAIL_SETS: &str = include_str!("../data/tails-sets.tsv");
#[cfg(feature = "manuscript-certificates")]
pub const DB: &str = include_str!("../certificates/legacy/dynabase.tsv");
pub fn rows(s: &str) -> impl Iterator<Item = Vec<&str>> {
    s.lines()
        .filter(|s| !s.starts_with('#') && !s.is_empty())
        .map(|s| s.split('\t').collect())
}
pub fn number<T: std::str::FromStr>(s: &str) -> Result<T> {
    s.parse().map_err(|_| format!("invalid number: {s}"))
}
#[cfg(feature = "manuscript-certificates")]
pub fn baseline(d: usize) -> Option<[usize; 3]> {
    rows(DB)
        .skip(1)
        .find(|r| r[0].parse() == Ok(d))
        .map(|r| [r[1], r[2], r[3]].map(|x| x.parse().unwrap()))
}
#[cfg(feature = "manuscript-certificates")]
pub fn manuscript(d: usize) -> Option<[usize; 3]> {
    rows(MAPS)
        .find(|r| r[0].parse() == Ok(d))
        .map(|r| [r[5], r[6], r[7]].map(|x| x.parse().unwrap()))
}
#[cfg(feature = "manuscript-certificates")]
pub fn poly(row: &[&str]) -> Result<Poly> {
    let den: Z = row[1].parse()?;
    row[2]
        .split(',')
        .map(|c| Ok(Q::new(c.parse()?, den.clone())))
        .collect()
}
#[cfg(feature = "manuscript-certificates")]
pub fn pair(d: usize) -> Result<(Vec<Q>, Vec<Q>)> {
    let r = rows(PAIRS)
        .find(|r| r[0].parse() == Ok(d))
        .ok_or(format!("no manuscript PTE pair in size {d}"))?;
    Ok((rationals(r[1])?, rationals(r[2])?))
}
pub fn unordered(d: usize, tail: bool) -> Result<Vec<Q>> {
    let r = rows(if tail { TAIL_SETS } else { CYCLE_SETS })
        .find(|r| r[0].parse() == Ok(d))
        .ok_or("no manuscript set")?;
    rationals(r[1])
}
pub fn seq(values: &[Q]) -> String {
    values
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}
pub fn json_list(values: &[Q]) -> String {
    format!(
        "[{}]",
        values
            .iter()
            .map(|x| format!("\"{x}\""))
            .collect::<Vec<_>>()
            .join(",")
    )
}
