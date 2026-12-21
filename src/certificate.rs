use crate::{
    Result,
    arithmetic::Q,
    graph,
    polynomial::{Polynomial, pte},
    require,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, path::Path};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Certificate {
    PolynomialIdentity {
        left: Vec<Q>,
        right: Vec<Q>,
    },
    OrderedOrbit {
        polynomial: Vec<Q>,
        points: Vec<Q>,
        cycle: bool,
    },
    InvariantSet {
        polynomial: Vec<Q>,
        points: Vec<Q>,
        successors: Vec<Q>,
    },
    PtePair {
        a: Vec<Q>,
        b: Vec<Q>,
    },
    CompleteGraph {
        polynomial: Vec<Q>,
        points: Vec<Q>,
        successors: Vec<Q>,
        grid_limit: usize,
        radius: Option<i64>,
        growth: Option<Q>,
    },
    Generated {
        degree: usize,
        polynomial: Vec<Q>,
        a: Vec<Q>,
        b: Vec<Q>,
        t: Q,
        u: Q,
        points: Vec<Q>,
        successors: Vec<Q>,
        multipliers: Vec<Q>,
        max_abs_multiplier: Q,
    },
    SearchWitness {
        polynomial: Vec<Q>,
        degree: usize,
        points: Vec<Q>,
        tail: bool,
        strategy: String,
        parameters: serde_json::Value,
        complete_graph: bool,
    },
}
impl Certificate {
    pub fn verify(&self) -> Result<String> {
        match self {
            Self::PolynomialIdentity { left, right } => {
                require(
                    Polynomial::new(left.clone()) == Polynomial::new(right.clone()),
                    "polynomial identity is false",
                )?;
                Ok("polynomial identity verified".into())
            }
            Self::OrderedOrbit {
                polynomial,
                points,
                cycle,
            } => {
                require(!points.is_empty(), "orbit is empty")?;
                require(
                    points.iter().collect::<BTreeSet<_>>().len() == points.len(),
                    "orbit points must be distinct",
                )?;
                let f = Polynomial::new(polynomial.clone());
                for w in points.windows(2) {
                    require(
                        f.eval(&w[0]) == w[1],
                        format!("false arrow {} -> {}", w[0], w[1]),
                    )?
                }
                if *cycle {
                    require(
                        f.eval(points.last().unwrap()) == points[0],
                        "cycle does not close",
                    )?
                }
                Ok(format!(
                    "ordered {} of length {} verified",
                    if *cycle { "cycle" } else { "orbit" },
                    points.len()
                ))
            }
            Self::InvariantSet {
                polynomial,
                points,
                successors,
            } => {
                if points.is_empty() && successors.is_empty() {
                    require(
                        Polynomial::new(polynomial.clone()).degree() >= 2,
                        "empty finite seed requires degree >= 2",
                    )?;
                } else {
                    verify_arrows(polynomial, points, successors, true)?;
                }
                Ok(format!(
                    "invariant set of {} points verified (lower bound)",
                    points.len()
                ))
            }
            Self::PtePair { a, b } => {
                let (_, k) = pte(a, b)?;
                Ok(format!(
                    "ideal PTE pair of size {} verified; K={k}",
                    a.len()
                ))
            }
            Self::CompleteGraph {
                polynomial,
                points,
                successors,
                grid_limit,
                radius,
                growth,
            } => {
                if !points.is_empty() || !successors.is_empty() {
                    verify_arrows(polynomial, points, successors, true)?;
                }
                require(
                    radius.is_some() == growth.is_some(),
                    "radius and growth must occur together",
                )?;
                let f = Polynomial::new(polynomial.clone());
                let bound = radius.zip(growth.clone());
                let g = graph::enumerate_with_radius(&f, *grid_limit, bound)?;
                require(
                    g.points == *points && g.successors == *successors,
                    "claimed complete graph differs from certified enumeration",
                )?;
                Ok(format!(
                    "complete rational graph of {} finite points verified",
                    points.len()
                ))
            }
            Self::Generated {
                degree,
                polynomial,
                a,
                b,
                t,
                u,
                points,
                successors,
                multipliers,
                max_abs_multiplier,
            } => {
                require(*degree >= 3, "generated degree is invalid")?;
                let f = Polynomial::new(polynomial.clone());
                require(
                    f.degree() == *degree,
                    "generated polynomial has wrong degree",
                )?;
                pte(a, b)?;
                verify_arrows(polynomial, points, successors, true)?;
                require(
                    points.contains(t) && points.contains(u),
                    "generated certificate omits t or u",
                )?;
                let mut fixed = a.clone();
                fixed.push(t.clone());
                require(
                    fixed.iter().all(|x| f.eval(x) == *x),
                    "fixed-point list is false",
                )?;
                let der = f.derivative();
                let actual: Vec<_> = fixed.iter().map(|x| der.eval(x)).collect();
                require(
                    actual == *multipliers,
                    "fixed-point multiplier list is false",
                )?;
                require(
                    actual.iter().map(Q::abs).max() == Some(max_abs_multiplier.clone()),
                    "maximum multiplier is false",
                )?;
                Ok(format!(
                    "degree-{degree} construction with {} finite certified points verified",
                    points.len()
                ))
            }
            Self::SearchWitness {
                polynomial,
                degree,
                points,
                tail,
                strategy,
                complete_graph,
                ..
            } => {
                require(!strategy.is_empty(), "search witness has no strategy")?;
                require(
                    !*complete_graph,
                    "ordered search witness cannot claim complete graph enumeration",
                )?;
                require(
                    points.len() > *degree,
                    "search witness has too few interpolation nodes",
                )?;
                require(
                    points.iter().collect::<BTreeSet<_>>().len() == points.len(),
                    "search witness repeats an orbit point",
                )?;
                let f = Polynomial::new(polynomial.clone());
                require(
                    f.degree() == *degree,
                    "search witness has the wrong polynomial degree",
                )?;
                for w in points.windows(2) {
                    require(
                        f.eval(&w[0]) == w[1],
                        format!("false search arrow {} -> {}", w[0], w[1]),
                    )?;
                }
                let last = points.last().unwrap();
                let target = if *tail { last } else { &points[0] };
                require(
                    f.eval(last) == *target,
                    "search witness has a false final arrow",
                )?;
                Ok(format!(
                    "certified {} witness of length {} found by {strategy} (complete graph not claimed)",
                    if *tail { "tail" } else { "cycle" },
                    points.len() - usize::from(*tail)
                ))
            }
        }
    }
}
fn verify_arrows(poly: &[Q], points: &[Q], successors: &[Q], invariant: bool) -> Result<()> {
    require(
        !points.is_empty() && points.len() == successors.len(),
        "point and successor arrays must be nonempty and have equal lengths",
    )?;
    let set: BTreeSet<_> = points.iter().collect();
    require(
        set.len() == points.len(),
        "certificate contains duplicate points",
    )?;
    if invariant {
        require(
            successors.iter().all(|x| set.contains(x)),
            "successor leaves claimed invariant set",
        )?
    }
    let f = Polynomial::new(poly.to_vec());
    for (x, y) in points.iter().zip(successors) {
        require(f.eval(x) == *y, format!("false arrow {x} -> {y}"))?
    }
    Ok(())
}
pub fn read(path: impl AsRef<Path>) -> Result<Certificate> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| format!("invalid certificate JSON: {e}"))
}
pub fn verify_file(path: impl AsRef<Path>) -> Result<Vec<String>> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    if let Ok(one) = serde_json::from_str::<Certificate>(&text) {
        return Ok(vec![one.verify()?]);
    }
    let batch: Vec<Certificate> = serde_json::from_str(&text)
        .map_err(|e| format!("invalid certificate or certificate-batch JSON: {e}"))?;
    require(!batch.is_empty(), "certificate batch is empty")?;
    batch.iter().map(Certificate::verify).collect()
}
pub fn write(path: impl AsRef<Path>, cert: &Certificate) -> Result<()> {
    let s = serde_json::to_string_pretty(cert).map_err(|e| e.to_string())?;
    fs::write(path, s + "\n").map_err(|e| e.to_string())
}

pub fn signature(c: &Certificate, marked: bool) -> Result<String> {
    c.verify()?;
    let coeff = crate::catalogue::polynomial(c)?;
    let f = Polynomial::new(coeff.to_vec());
    require(f.degree() >= 2, "projective portrait requires degree >=2")?;
    let pts = match c {
        Certificate::OrderedOrbit { points, .. }
        | Certificate::SearchWitness { points, .. }
        | Certificate::CompleteGraph { points, .. }
        | Certificate::Generated { points, .. }
        | Certificate::InvariantSet { points, .. } => points,
        _ => return Err("no portrait".into()),
    };
    let successors = pts.iter().map(|x| f.eval(x)).collect::<Vec<_>>();
    crate::signature::projective(
        pts,
        &successors,
        marked,
        matches!(c, Certificate::CompleteGraph { .. }),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_lengths() {
        let c = Certificate::InvariantSet {
            polynomial: vec![0.into(), 1.into()],
            points: vec![0.into()],
            successors: vec![],
        };
        assert!(c.verify().is_err())
    }
}
