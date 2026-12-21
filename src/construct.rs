use crate::{
    Result,
    arithmetic::{Q, Z},
    certificate::Certificate,
    polynomial::Polynomial,
    require,
};

pub struct Construction {
    pub polynomial: Polynomial,
    pub orbit: Vec<Q>,
    pub tail: bool,
}

/// The binomial construction: all arrows except the last are x -> x+1.
pub fn elementary(degree: usize, tail: bool) -> Result<Construction> {
    require(
        (2..=128).contains(&degree),
        "construction degree must be between 2 and 128",
    )?;
    let orbit: Vec<_> = (0..=degree as i64).map(Q::from).collect();
    let factorial = (2..=degree as i64).fold(Z::from(1), |v, k| &v * &Z::from(k));
    let numerator = if tail { -1 } else { -(degree as i64 + 1) };
    let correction =
        Polynomial::roots_poly(&orbit[..degree]).scale(&Q::new(Z::from(numerator), factorial));
    let polynomial = Polynomial::x().add(&Polynomial::one()).add(&correction);
    verify(&polynomial, &orbit, tail)?;
    Ok(Construction {
        polynomial,
        orbit,
        tail,
    })
}

pub fn verify(f: &Polynomial, orbit: &[Q], tail: bool) -> Result<()> {
    require(orbit.len() >= 3, "constructed orbit is too short")?;
    for pair in orbit.windows(2) {
        require(
            f.eval(&pair[0]) == pair[1],
            format!("false constructed arrow {} -> {}", pair[0], pair[1]),
        )?;
    }
    let last = orbit.last().unwrap();
    let target = if tail { last } else { &orbit[0] };
    require(f.eval(last) == *target, "constructed final arrow is false")?;
    Ok(())
}

pub fn certificate(c: &Construction) -> Certificate {
    Certificate::SearchWitness {
        polynomial: c.polynomial.coefficients().to_vec(),
        degree: c.polynomial.degree(),
        points: c.orbit.clone(),
        tail: c.tail,
        strategy: "elementary_binomial".into(),
        parameters: serde_json::json!({"deterministic":true}),
        complete_graph: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn range_of_degrees() {
        for d in 2..=24 {
            let c = elementary(d, false).unwrap();
            assert_eq!(c.polynomial.degree(), d);
            assert_eq!(c.orbit.len(), d + 1);
            let t = elementary(d, true).unwrap();
            assert_eq!(t.orbit.len() - 1, d);
        }
    }
}
