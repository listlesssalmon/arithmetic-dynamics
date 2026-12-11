#[cfg(feature = "manuscript-certificates")]
use crate::{data, graph, math::rationals};
use crate::{
    exact::Q,
    math::{self, Result, require},
};
#[cfg(feature = "manuscript-certificates")]
use std::collections::BTreeMap;

pub fn ordered(degree: usize, points: &[Q], tail: bool) -> Result<math::Poly> {
    require(
        points.len() > degree && math::distinct(points),
        "invalid ordered certificate",
    )?;
    let mut y = points[1..].to_vec();
    y.push(
        if tail {
            points.last().unwrap()
        } else {
            &points[0]
        }
        .clone(),
    );
    let f = math::interpolation(points, &y)?;
    require(
        math::degree(&f) == Some(degree),
        "incorrect interpolated degree",
    )?;
    let moments = math::moment_rows(points, points.len() - degree);
    for (i, row) in moments.iter().enumerate() {
        let expected = if i + 1 == moments.len() {
            f[degree].clone()
        } else {
            0.into()
        };
        require(
            math::dot(row, &y) == expected,
            "certificate moment mismatch",
        )?;
    }
    require(
        points.iter().zip(y).all(|(x, y)| math::eval(&f, x) == y),
        "interpolation failed",
    )?;
    Ok(f)
}

#[cfg(feature = "manuscript-certificates")]
pub fn manuscript() -> Result<()> {
    for s in [data::PAIRS, data::EXTRA] {
        for r in data::rows(s) {
            let (a, b) = (rationals(r[1])?, rationals(r[2])?);
            require(a.len() == data::number::<usize>(r[0])?, "PTE metadata")?;
            let (_, k) = math::pte(&a, &b)?;
            println!("PTE size {} verified, K={k}", r[0]);
        }
    }
    let mut maps = BTreeMap::new();
    let mut improvements = [0; 3];
    let mut grids = 0;
    for r in data::rows(data::MAPS) {
        let d = data::number(r[0])?;
        let f = data::poly(&r)?;
        require(math::degree(&f) == Some(d), "incorrect explicit degree")?;
        let (_, den) = math::clear(&f);
        require(
            den.to_string() == r[1],
            "nonprimitive denominator or parse error",
        )?;
        let mut points = rationals(r[4])?;
        points.sort();
        let growth = if d == 2 { "17/16" } else { "2" }.parse()?;
        let graph = graph::enumerate(&f, Some((data::number(r[3])?, growth)), 4_000_000, false)?;
        let count: usize = data::number(r[5])?;
        require(
            graph.points == points && graph.count() == count,
            format!("degree {d} preperiodic set differs"),
        )?;
        grids += graph.grid;
        let best = data::manuscript(d).unwrap();
        let pinned = data::baseline(d).unwrap();
        for i in 0..3 {
            improvements[i] += usize::from(best[i] > pinned[i]);
        }
        require(
            graph.period <= best[1] && graph.tail <= best[2],
            "summary misses a longer orbit",
        )?;
        println!(
            "degree {d} exact points {count}, grid {}, radius {}, DynaBase {}",
            graph.grid, graph.radius, pinned[0]
        );
        maps.insert(d, f);
    }
    for s in data::FIBRES
        .lines()
        .filter(|s| !s.starts_with('#') && !s.is_empty())
    {
        let p: Vec<_> = s.split('|').collect();
        let d = data::number::<usize>(p[0])?;
        let y: Q = p[1].parse()?;
        require(
            rationals(p[2])?
                .iter()
                .all(|x| math::eval(&maps[&d], x) == y),
            "worked fibre failed",
        )?;
    }
    for (d, a, b) in [
        (8, -25, -5),
        (9, -99, 99),
        (10, -313, -308),
        (12, -151, -148),
    ] {
        let (a_set, b_set) = data::pair(d)?;
        let (p, k) = math::pte(&a_set, &b_set)?;
        let f = math::affine(&p, &(&Q::from(b - a) / &k), &a.into());
        require(f == maps[&d], "PTE normalisation inconsistent with Table 3")?;
    }
    for (d, a, u, t) in [(11, -100, 441, "23376/53"), (13, -94, 34, "-8126/3")] {
        let (mut aa, mut b) = data::pair(d - 1)?;
        if d == 13 {
            std::mem::swap(&mut aa, &mut b);
        }
        let (p, k) = math::pte(&aa, &b)?;
        let (a, u) = (Q::from(a), Q::from(u));
        let t: Q = t.parse()?;
        require(math::lift_parameter(&p, &k, &u, &a)? == t, "lift parameter")?;
        let (f, points) = math::lift_at(&p, &k, &aa, &b, &t, Some((&u, &a)))?;
        let mut difference = f.clone();
        difference[0] = &difference[0] - &t;
        let factored = math::mul_linear(
            &math::affine(&math::roots(&b), &(&Q::from(-1) / &k), &0.into()),
            &-&t,
        );
        require(
            f == maps[&d] && difference == factored && points.len() + 1 == 2 * d + 1,
            "lift certificate",
        )?;
    }
    let mut count = 0;
    for (tail, src) in [(false, data::CYCLES), (true, data::TAILS)] {
        for r in data::rows(src) {
            let d = data::number(r[0])?;
            let points = rationals(r[1])?;
            let f = ordered(d, &points, tail)?;
            let length = points.len() - usize::from(tail);
            require(
                length == data::manuscript(d).unwrap()[if tail { 2 } else { 1 }],
                "orbit summary length",
            )?;
            if d == 9 && !tail {
                let worked = rationals("0,-204582528,0,-41421460,0,4059237,0,-96870,0,661")?;
                require(
                    f == worked
                        .iter()
                        .map(|x| x / &103783680.into())
                        .collect::<Vec<_>>(),
                    "worked odd map",
                )?;
            }
            println!(
                "degree {d} {} {length}, exact leading coefficient {}",
                if tail { "tail" } else { "cycle" },
                f[d]
            );
            count += 1;
        }
    }
    require(improvements == [7, 7, 10], "pinned comparison differs")?;
    println!(
        "verified {} maps, {grids} grid points, {count} orbit certificates; benchmark gains {improvements:?}",
        maps.len()
    );
    Ok(())
}

#[cfg(not(feature = "manuscript-certificates"))]
pub fn manuscript() -> Result<()> {
    Err("this answer-free build supports verify --coeff and verify --orbit; use the ordinary build for bundled manuscript verification".into())
}
