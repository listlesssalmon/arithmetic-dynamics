use crate::{
    data,
    exact::{Q, Z},
    graph, math,
    orbit::{self, Kind, Options},
    search, verify,
};

fn q(s: &str) -> Vec<Q> {
    math::rationals(s).unwrap()
}

#[test]
fn arbitrary_precision_and_rational_sign() {
    let huge: Z = "99999999999999999999999999999999999999999".parse().unwrap();
    let square = huge.pow(2);
    assert_eq!(&square / &huge, huge);
    assert!((&square + &Z::from(1)).to_i64().is_none());
    assert_eq!(&q("3/-6")[0] + &q("1/3")[0], q("-1/6")[0]);
    assert!("2/0".parse::<Q>().is_err());
}

#[test]
fn integer_division_residue_and_conversion() {
    let n = Z::from(-23);
    let p = Z::from(10);
    let negative_p = -&p;
    assert_eq!(n.div_rem(&p), (Z::from(-2), Z::from(-3)));
    assert_eq!(n.div_rem(&negative_p), (Z::from(2), Z::from(-3)));
    assert_eq!(&n / &p, Z::from(-2));
    assert_eq!(&n % &p, Z::from(-3));
    assert_eq!(n.modulo(10), 7);
    assert_eq!(Z::from(-1).modulo(u64::MAX), u64::MAX - 1);
    assert_eq!(Z::from(i64::MIN).to_i64(), Some(i64::MIN));
    assert_eq!((-&Z::from(i64::MIN)).to_i64(), None);
    assert_eq!(Z::from(-12).lcm(&Z::from(-18)), Z::from(36));
    assert_eq!(Z::zero().lcm(&Z::zero()), Z::zero());
    assert_eq!("-0".parse::<Z>().unwrap().to_string(), "0");
    assert!("+12".parse::<Z>().is_err());
    let mut v = Z::from(i64::MIN);
    v.mul_add_i(-2, &Z::from(-1));
    assert_eq!(v.to_string(), "18446744073709551615");
}
#[test]
fn invalid_pte_and_overlap() {
    assert!(math::pte(&q("1,1"), &q("0,2")).is_err());
    assert!(math::pte(&q("1,2"), &q("1,3")).is_err());
    assert!(math::pte(&q("1,2"), &q("4,5")).is_err());
    let (p, k) = math::pte(&q("-1,1"), &q("-2,2")).unwrap();
    assert_eq!(p, q("-1,0,1"));
    assert_eq!(k, Q::from(3));
}
#[test]
fn division_residual_and_lift() {
    let a = q("-2,-1,1,2");
    let p = math::roots(&a);
    let b = q("3");
    let k = math::eval(&p, &b[0]);
    let (_, r) = math::div_monic(&p, &math::roots(&b)).unwrap();
    assert_eq!(r, vec![k.clone()]);
    assert!(math::lift_parameter(&p, &k, &a[0], &a[1]).is_err());
    assert!(math::lift_parameter(&p, &k, &b[0], &a[1]).is_err());
    assert!(math::lift_at(&p, &k, &a, &b, &b[0], None).is_err());
    let u = Q::from(4);
    let t = math::lift_parameter(&p, &k, &u, &a[1]).unwrap();
    let (f, points) = math::lift_at(&p, &k, &a, &b, &t, Some((&u, &a[1]))).unwrap();
    assert_eq!(points.len() + 1, 8);
    assert_eq!(math::degree(&f), Some(5));
    assert_eq!(math::eval(&f, &u), a[1]);
}
#[test]
fn invalid_output_normalisation() {
    let settings = search::Config {
        degree: 2,
        bound: 10,
        denominator: 1,
        budget: 5,
        grid: 100,
        minimum: 0,
        start: 0,
        top: 0,
        invariant_fallback: false,
    };
    let mut run = search::Run::new("test", 2, &settings);
    assert!(search::normalise(&q("0,0,1"), &[q("-1,1"), q("-1,1")], &mut run).is_err());
    assert!(search::normalise(&q("0,0,1"), &[q("-1,1"), q("-2,3")], &mut run).is_err());
}
#[test]
fn exact_graph_and_invalid_radius() {
    let f = q("-29/4,0,1/4");
    assert!(!graph::escape(&f, 8, &Q::from(2)));
    assert!(!graph::escape(&f, 7, &q("17/16")[0]));
    let g = graph::enumerate(&f, Some((8, q("17/16")[0].clone())), 100, false).unwrap();
    assert_eq!(g.count(), 9);
    assert_eq!((g.period, g.tail), (3, 2));
    assert_eq!(g.points, q("-7,-5,-3,-1,1,3,5,7"));
    assert!(graph::enumerate(&f, None, 1, false).is_err());
    let g = graph::classify(&[Some(1), Some(0), Some(2), Some(1), None, Some(4)]);
    assert_eq!(
        g,
        vec![
            Some((2, 0)),
            Some((2, 0)),
            Some((1, 0)),
            Some((2, 1)),
            None,
            None
        ]
    );
}
#[test]
fn moments_and_wrong_degree() {
    let x = q("0,1,2");
    let y = q("1,2,0");
    let rows = math::moment_rows(&x, 2);
    assert_eq!(math::dot(&rows[0], &y), q("-3/2")[0]);
    assert!(verify::ordered(1, &x, false).is_err());
    assert!(verify::ordered(2, &q("0,1,1"), false).is_err());
    assert!(math::interpolation(&x, &q("1,2,3")).unwrap().len() == 2);
}
#[test]
fn independent_cycle_tail_assignment_invariants() {
    for (kind, d) in [(Kind::Cycle, 5), (Kind::Tail, 5), (Kind::Odd, 9)] {
        let is_tail = kind == Kind::Tail;
        let mut x = data::unordered(d, is_tail).unwrap();
        if kind == Kind::Odd {
            x.retain(|x| x.n.sign() > 0);
        }
        let opts = Options {
            degree: d,
            budget: 5_000_000,
            width: 24,
            trials: 0,
            seed: 7,
            skip_trials: 0,
        };
        let hit = orbit::search(x, kind, &opts).unwrap().certificate.unwrap();
        let f = verify::ordered(d, &hit, is_tail).unwrap();
        let edges: Vec<_> = hit.iter().map(|p| math::eval(&f, p)).collect();
        if is_tail {
            assert!(!edges.contains(&hit[0]));
            assert_eq!(
                edges.iter().filter(|y| *y == hit.last().unwrap()).count(),
                2
            );
        } else {
            assert_eq!(edges.last(), Some(&hit[0]));
        }
    }
}
#[cfg(feature = "manuscript-certificates")]
#[test]
fn complete_manuscript_integration() {
    verify::manuscript().unwrap();
}

#[test]
fn exact_interval_lattice() {
    let settings = search::Config {
        degree: 3,
        bound: 11,
        denominator: 1,
        budget: 100,
        grid: 1000,
        minimum: 12,
        start: 0,
        top: 2,
        invariant_fallback: false,
    };
    let mut run = search::Run::new("partial", 4, &settings);
    crate::lattice::interval(&mut run, 11, 3, 2).unwrap();
    assert_eq!(run.best, 12);
}
