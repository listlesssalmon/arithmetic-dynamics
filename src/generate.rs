use crate::{
    Result,
    arithmetic::Q,
    certificate::Certificate,
    polynomial::{Polynomial, pte},
    require,
};

fn ints(s: &str) -> Vec<Q> {
    s.split(',')
        .map(|x| Q::from(x.parse::<i64>().unwrap()))
        .collect()
}
pub(crate) fn pair(size: usize) -> Result<(Vec<Q>, Vec<Q>)> {
    let row=match size{
2=>"1,-1|2,-2",3=>"-2,-1,3|2,1,-3",4=>"0,4,7,11|1,2,9,10",5=>"-8,-7,1,5,9|8,7,-1,-5,-9",6=>"5,6,11,-5,-6,-11|1,9,10,-1,-9,-10",7=>"0,14,16,45,54,73,83|3,5,28,34,65,66,84",8=>"2,16,21,25,-2,-16,-21,-25|5,14,23,24,-5,-14,-23,-24",9=>"-98,-82,-58,-34,13,16,69,75,99|98,82,58,34,-13,-16,-69,-75,-99",10=>"99,100,188,301,313,-99,-100,-188,-301,-313|71,131,180,307,308,-71,-131,-180,-307,-308",11=>return Err("degree 12 requires an ideal PTE pair of size 11; no rational/integer pair is currently known, so rigorous generation is unavailable".into()),12=>"22,61,86,127,140,151,-22,-61,-86,-127,-140,-151|35,47,94,121,146,148,-35,-47,-94,-121,-146,-148",_=>return Err("degree must be between 3 and 13".into())};
    let (a, b) = row.split_once('|').unwrap();
    let (a, b) = (ints(a), ints(b));
    pte(&a, &b)?;
    Ok((a, b))
}
pub fn generate(degree: usize, count: usize) -> Result<Vec<Certificate>> {
    require(
        (3..=13).contains(&degree),
        "degree must be between 3 and 13",
    )?;
    require(count > 0, "count must be positive")?;
    let (a, b) = pair(degree - 1)?;
    let (p, k) = pte(&a, &b)?;
    let root = a[0].clone();
    let der_p = p.derivative();
    let mut out = Vec::new();
    let mut previous: Option<Q> = None;
    let mut next = 1i64;
    while out.len() < count {
        let u = Q::from(next);
        next = next
            .checked_add(1)
            .ok_or("parameter search exhausted i64")?;
        if a.contains(&u) || b.contains(&u) {
            continue;
        }
        let pu = p.eval(&u);
        if pu.is_zero() {
            continue;
        }
        let t = &u + &(&(&k * &(&root - &u)) / &pu);
        if a.contains(&t) || b.contains(&t) || t == u {
            continue;
        }
        let f = Polynomial::x().add(
            &Polynomial::new(vec![t.clone(), Q::from(-1)])
                .mul(&p)
                .scale(&(&Q::from(1) / &k)),
        );
        if f.degree() != degree {
            continue;
        }
        let mut points = a.clone();
        points.extend(b.clone());
        points.push(t.clone());
        points.push(u.clone());
        if points
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != points.len()
        {
            continue;
        }
        let successors: Vec<_> = points.iter().map(|x| f.eval(x)).collect();
        if !successors.iter().all(|x| points.contains(x)) {
            continue;
        }
        let mut fixed = a.clone();
        fixed.push(t.clone());
        let fd = f.derivative();
        let multipliers: Vec<_> = fixed.iter().map(|x| fd.eval(x)).collect();
        // Check the displayed closed formulas independently of differentiation.
        for (x, m) in a.iter().zip(&multipliers) {
            let product = &(&t - x) * &der_p.eval(x);
            let formula = &Q::from(1) + &(&product / &k);
            require(*m == formula, "fixed multiplier formula failed")?
        }
        let mt = &Q::from(1) - &(&p.eval(&t) / &k);
        require(
            multipliers.last() == Some(&mt),
            "target multiplier formula failed",
        )?;
        let max = multipliers.iter().map(Q::abs).max().unwrap();
        if previous.as_ref().is_some_and(|v| max <= *v) {
            continue;
        }
        previous = Some(max.clone());
        out.push(Certificate::Generated {
            degree,
            polynomial: f.coefficients().to_vec(),
            a: a.clone(),
            b: b.clone(),
            t,
            u,
            points,
            successors,
            multipliers,
            max_abs_multiplier: max,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supported_degrees() {
        for d in (3..=13).filter(|&d| d != 12) {
            let c = generate(d, 3).unwrap();
            assert_eq!(c.len(), 3);
            for x in c {
                x.verify().unwrap();
            }
        }
        assert!(generate(12, 1).is_err())
    }
}
