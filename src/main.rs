mod coordinator;
mod data;
mod exact;
mod fingerprint;
mod graph;
mod lattice;
mod math;
mod orbit;
mod search;
#[cfg(test)]
mod tests;
mod verify;

use crate::{
    exact::Q,
    math::{Result, rationals, require},
    orbit::Kind,
    search::{Config, Run},
};
use std::collections::BTreeMap;

const HELP: &str = "arithmetic-dynamics MODE [--name value ...]
  search --degree D (--points N | --period N | --tail N)
  search --help                           Goal-driven search options
  verify                                 Check all manuscript claims
  verify --coeff A0,A1,... [--grid N]    Enumerate a supplied map
  verify --degree D --orbit X,... --kind cycle|tail
  verify --coeff F --conjugate G --scale A --offset B
  pte --degree D [--a A --b B] [--generate 1] [--extra 1]
  multiple --degree D [--norms N,...] [--fibres M] [--sets 'A;B;C']
  partial --degree D [--roots A] [--second B] [--offsets B,...] [--broad 1]
  partial --degree D --interval N [--support K] [--multiplier M]
  lift --degree OUTPUT [--a A --b B] [--u X,...] [--root A] [--params T,...]
  cycle|odd-cycle|tail --degree D [--points S,... | --length N --span N]
  Omit --points and --length to use the manuscript unordered set.
  Search controls: --bound N --denominator N --budget N --grid N
                   --minimum N --start N --top N --width N --trials N --seed N
                   --skip-trials N --sets-limit N
  Rational coordinates are p/q and coefficients are in ascending order.";

struct Args(BTreeMap<String, String>);
impl Args {
    fn parse(args: impl Iterator<Item = String>) -> Result<Self> {
        let mut args = args;
        let mut map = BTreeMap::new();
        while let Some(k) = args.next() {
            require(k.starts_with("--"), format!("expected option, got {k}"))?;
            let v = args
                .next()
                .ok_or_else(|| format!("missing value for {k}"))?;
            require(
                map.insert(k.clone(), v).is_none(),
                format!("duplicate option {k}"),
            )?;
        }
        Ok(Self(map))
    }
    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(&format!("--{key}")).map(String::as_str)
    }
    fn value<T: std::str::FromStr>(&self, key: &str, default: T) -> Result<T> {
        self.get(key).map(data::number).unwrap_or(Ok(default))
    }
    fn list(&self, key: &str) -> Result<Vec<Q>> {
        self.get(key).map(rationals).unwrap_or(Ok(vec![]))
    }
    fn accepts(&self, keys: &[&str]) -> Result<()> {
        for key in self.0.keys() {
            require(
                key.strip_prefix("--")
                    .is_some_and(|key| keys.contains(&key)),
                format!("unsupported option {key}"),
            )?;
        }
        Ok(())
    }
    fn flag(&self, key: &str, default: bool) -> Result<bool> {
        match self.get(key) {
            None => Ok(default),
            Some("0") => Ok(false),
            Some("1") => Ok(true),
            _ => Err(format!("--{key} must be 0 or 1")),
        }
    }
    fn excludes(&self, keys: &[&str], context: &str) -> Result<()> {
        for key in keys {
            require(
                self.get(key).is_none(),
                format!("--{key} is inapplicable {context}"),
            )?;
        }
        Ok(())
    }
    fn sets(&self) -> Result<Option<(&str, &str)>> {
        match (self.get("a"), self.get("b")) {
            (Some(a), Some(b)) => Ok(Some((a, b))),
            (None, None) => Ok(None),
            _ => Err("provide --a and --b together".into()),
        }
    }
}
fn app() -> Result<()> {
    let mut raw = std::env::args().skip(1);
    let mode = raw.next().unwrap_or_else(|| "--help".into());
    if ["--help", "help", "-h"].contains(&mode.as_str()) {
        println!("{HELP}");
        return Ok(());
    }
    if mode == "--version" {
        require(raw.next().is_none(), "--version takes no arguments")?;
        println!(
            "arithmetic-dynamics {} (manuscript-certificates={})",
            env!("CARGO_PKG_VERSION"),
            cfg!(feature = "manuscript-certificates")
        );
        return Ok(());
    }
    if mode == "search" {
        return coordinator::run(raw.collect());
    }
    let args = Args::parse(raw)?;
    let degree = args.value("degree", 0usize)?;
    let grid = args.value("grid", 400_000usize)?;
    if mode == "verify" {
        if args.get("coeff").is_some() {
            let p = args.list("coeff")?;
            if args.get("degree").is_some() {
                require(
                    math::degree(&p) == Some(degree),
                    "--degree differs from the coefficient polynomial's degree",
                )?;
            }
            if args.get("conjugate").is_some() {
                args.accepts(&["coeff", "conjugate", "degree", "scale", "offset"])?;
                let q = args.list("conjugate")?;
                let s = args.value("scale", Q::from(1))?;
                let t = args.value("offset", Q::from(0))?;
                require(
                    math::conjugate_at(&p, &q, &s, &t),
                    "affine identity does not hold",
                )?;
                println!("verified affine identity");
            } else {
                args.accepts(&["coeff", "degree", "radius", "growth", "grid", "refine"])?;
                require(
                    args.get("growth").is_none() || args.get("radius").is_some(),
                    "--growth requires --radius",
                )?;
                let radius = args
                    .get("radius")
                    .map(|r| Ok::<_, String>((data::number(r)?, args.value("growth", Q::from(2))?)))
                    .transpose()?;
                let g = graph::enumerate(&p, radius, grid, args.flag("refine", true)?)?;
                println!(
                    "verified count={} period={} tail={} grid={} radius={} points={}",
                    g.count(),
                    g.period,
                    g.tail,
                    g.grid,
                    g.radius,
                    data::seq(&g.points)
                );
            }
            return Ok(());
        }
        if args.get("orbit").is_some() {
            args.accepts(&["orbit", "degree", "kind"])?;
            require(args.get("degree").is_some(), "--orbit requires --degree")?;
            let tail = match args.get("kind").unwrap_or("cycle") {
                "tail" => true,
                "cycle" => false,
                _ => return Err("unknown orbit kind".into()),
            };
            let f = verify::ordered(degree, &args.list("orbit")?, tail)?;
            println!("verified coefficients={}", data::seq(&f));
            return Ok(());
        }
        args.accepts(&[])?;
        return verify::manuscript();
    }
    if ["elementary-cycle", "elementary-tail"].contains(&mode.as_str()) {
        args.accepts(&["degree", "budget"])?;
        require(
            args.value("budget", 1usize)? >= 1,
            "elementary construction requires one work unit",
        )?;
        return orbit::elementary(degree, mode == "elementary-tail");
    }
    if ["cycle", "odd-cycle", "tail"].contains(&mode.as_str()) {
        args.accepts(&[
            "degree",
            "points",
            "length",
            "span",
            "min-span",
            "denominator",
            "sets-limit",
            "budget",
            "width",
            "trials",
            "seed",
            "skip-trials",
        ])?;
        let kind = match mode.as_str() {
            "cycle" => Kind::Cycle,
            "odd-cycle" => Kind::Odd,
            _ => Kind::Tail,
        };
        let length = args.value("length", 0usize)?;
        require(
            args.get("length").is_none() || length >= 2,
            "--length must be at least 2",
        )?;
        require(
            args.get("points").is_none() || args.get("length").is_none(),
            "choose explicit points or a generated target length",
        )?;
        if length == 0 {
            args.excludes(
                &["span", "min-span", "denominator", "sets-limit"],
                "unless generating nodes with --length",
            )?;
        }
        let mut points = if args.get("points").is_some() {
            Some(args.list("points")?)
        } else if length == 0 {
            Some(data::unordered(degree, kind == Kind::Tail)?)
        } else {
            None
        };
        if let Some(p) = points.as_mut() {
            if kind == Kind::Odd && args.get("points").is_none() {
                p.retain(|x| x.n.sign() > 0);
            }
        }
        let width = args.value("width", if kind == Kind::Odd { 24 } else { 11 })?;
        require(
            degree >= 2 && width >= 2 && width <= 24 && (kind != Kind::Odd || degree % 2 == 1),
            "invalid degree or reassignment width",
        )?;
        let opts = orbit::Options {
            degree,
            width,
            budget: args.value("budget", 12_000_000)?,
            trials: args.value("trials", 500)?,
            seed: args.value("seed", 33153)?,
            skip_trials: args.value("skip-trials", 0)?,
        };
        require(opts.budget > 0, "orbit budget must be positive")?;
        return orbit::run(
            kind,
            points,
            args.value("span", 20)?,
            args.value("min-span", 0)?,
            args.value("denominator", 1)?,
            length,
            args.value("sets-limit", 100)?,
            &opts,
        );
    }
    let bound = args.value("bound", 35i64)?;
    let denominator = args.value("denominator", 1i64)?;
    require(
        (1..=10_000).contains(&bound) && (1..=100).contains(&denominator),
        "coordinate bounds exceed supported limits",
    )?;
    let default_min = if mode == "partial" {
        degree.saturating_add(2)
    } else {
        0
    };
    let settings = Config {
        degree,
        bound,
        denominator,
        grid,
        minimum: args.value("minimum", default_min)?,
        budget: args.value("budget", 100_000)?,
        start: args.value("start", 0)?,
        top: args.value("top", 0)?,
        invariant_fallback: args.flag("invariant-fallback", false)?,
    };
    require(
        settings.budget > 0
            && settings.start.checked_add(settings.budget).is_some()
            && settings.top <= 100,
        "invalid budget, checkpoint or ranking size (maximum 100)",
    )?;
    let generic = [
        "degree",
        "bound",
        "denominator",
        "grid",
        "minimum",
        "budget",
        "start",
        "top",
        "invariant-fallback",
    ];
    let extra: &[&str] = match mode.as_str() {
        "pte" => &["a", "b", "extra", "generate"],
        "multiple" => &["norms", "fibres", "sets"],
        "partial" => &[
            "roots",
            "second",
            "offsets",
            "broad",
            "core-limit",
            "interval",
            "support",
            "multiplier",
        ],
        "lift" => &["a", "b", "extra", "u", "root", "params", "orientation"],
        _ => return Err(format!("unknown mode {mode}; use --help")),
    };
    args.accepts(&[&generic[..], extra].concat())?;
    match mode.as_str() {
        "pte" => {
            let generated = args.flag("generate", false)?;
            args.excludes(
                &["denominator"],
                "for PTE searches over integer subsets or retained pairs",
            )?;
            if generated {
                args.excludes(&["a", "b", "extra"], "with --generate")?;
            } else {
                args.excludes(&["bound"], "when normalising supplied or retained pairs")?;
                if args.get("a").is_some() || args.get("b").is_some() {
                    args.excludes(&["extra"], "with a supplied pair")?;
                }
            }
            let mut run = Run::new(&mode, if generated { 4 } else { 2 }, &settings);
            if generated {
                require(degree >= 2, "generated PTE search needs a degree")?;
                search::generate_pte(&mut run)?;
            } else {
                search::pte(
                    &mut run,
                    &search::pairs(degree, args.sets()?, args.flag("extra", true)?)?,
                )?;
            }
            run.summary();
        }
        "multiple" => {
            let supplied = args
                .get("sets")
                .map(|s| s.split(';').map(rationals).collect::<Result<Vec<_>>>())
                .transpose()?
                .unwrap_or_default();
            let norms = args
                .get("norms")
                .map(|s| s.split(',').map(data::number).collect::<Result<Vec<i64>>>())
                .transpose()?
                .unwrap_or_default();
            let mut run = Run::new(
                &mode,
                if supplied.is_empty() && norms.is_empty() {
                    4
                } else {
                    2
                },
                &settings,
            );
            args.excludes(&["denominator"], "for multiple-fibre searches")?;
            let fibres = args.value(
                "fibres",
                if !supplied.is_empty() {
                    supplied.len()
                } else if degree == 2 {
                    4
                } else {
                    3
                },
            )?;
            if !supplied.is_empty() {
                args.excludes(&["norms", "bound"], "with --sets")?;
                require(
                    supplied.len() >= 2 && supplied.len() == fibres,
                    "--sets requires at least two fibres and must agree with --fibres",
                )?;
            }
            if !norms.is_empty() {
                require(
                    [2, 4, 6].contains(&degree),
                    "--norms is supported only in degrees 2, 4 and 6",
                )?;
                require(
                    degree != 2 || args.get("bound").is_none() || norms.iter().all(|&r| r <= bound),
                    "quadratic radii supplied by --norms must lie within the explicit --bound",
                )?;
            }
            require(
                degree >= 2 && fibres >= 2 && norms.iter().all(|&n| n > 0 && n <= 20_000),
                "invalid target degree, norm or fibre count",
            )?;
            search::multiple(&mut run, &norms, fibres, &supplied)?;
            run.summary();
        }
        "partial" => {
            require(degree >= 2, "partial needs a degree")?;
            if args.get("interval").is_some() {
                args.excludes(
                    &[
                        "roots",
                        "second",
                        "offsets",
                        "broad",
                        "core-limit",
                        "bound",
                        "denominator",
                        "invariant-fallback",
                    ],
                    "with --interval",
                )?;
                let mut run = Run::new(&mode, 4, &settings);
                lattice::interval(
                    &mut run,
                    args.value("interval", 0)?,
                    args.value("support", 4)?,
                    args.value("multiplier", 2)?,
                )?;
                run.summary();
                return Ok(());
            }
            require(
                args.get("support").is_none() && args.get("multiplier").is_none(),
                "sparse lattice settings require --interval",
            )?;
            let core_limit = args.value("core-limit", 0usize)?;
            if core_limit != 0 {
                args.excludes(&["roots", "second"], "when generating cores")?;
            }
            if args.get("second").is_some() {
                args.excludes(
                    &["bound", "denominator", "offsets", "broad"],
                    "with --second",
                )?;
            }
            let mut run = Run::new(&mode, if core_limit == 0 { 2 } else { 4 }, &settings);
            let mut inputs = search::bounded_points(bound, denominator);
            let selected = args.list("second")?;
            let offsets = args.list("offsets")?;
            let broad = args.flag("broad", false)?;
            if core_limit == 0 {
                let roots = if args.get("roots").is_some() {
                    args.list("roots")?
                } else {
                    search::manuscript_partial(degree)?
                };
                inputs.extend(roots.iter().cloned());
                inputs.sort();
                inputs.dedup();
                let offsets = if offsets.is_empty() && roots.contains(&0.into()) && degree % 2 == 1
                {
                    vec![0.into()]
                } else {
                    offsets
                };
                search::partial(&mut run, &roots, &selected, &inputs, broad, &offsets)?;
            } else {
                let pool: Vec<_> = (1..=bound).map(Q::from).collect();
                let mut cores = 0;
                let mut error = None;
                search::combinations(&pool, degree / 2, |set| {
                    if cores >= core_limit || run.stopped() {
                        return false;
                    }
                    cores += 1;
                    let mut roots: Vec<_> = set.iter().flat_map(|x| [-x, x.clone()]).collect();
                    if degree % 2 == 1 {
                        roots.push(0.into());
                    }
                    let offsets = if offsets.is_empty() && degree % 2 == 1 {
                        vec![0.into()]
                    } else {
                        offsets.clone()
                    };
                    error = search::partial(&mut run, &roots, &[], &inputs, broad, &offsets).err();
                    error.is_none()
                });
                if let Some(e) = error {
                    return Err(e);
                }
                println!("partial generated {cores} cores");
            }
            run.summary();
        }
        "lift" => {
            require(
                degree == 0 || degree >= 3,
                "lift needs output degree at least three",
            )?;
            let supplied = args.sets()?;
            if supplied.is_some() {
                args.excludes(&["extra"], "with a supplied lift pair")?;
            }
            if args.get("u").is_some() {
                args.excludes(&["bound", "denominator"], "with --u")?;
            }
            let pairs = search::pairs(
                degree.saturating_sub(1),
                supplied,
                args.flag("extra", true)?,
            )?;
            require(!pairs.is_empty(), "no lift inputs for this degree")?;
            let points = if args.get("u").is_some() {
                args.list("u")?
            } else {
                search::bounded_points(bound, denominator)
            };
            let direct = if args.get("params").is_some() {
                args.list("params")?
            } else if args.get("u").is_none() {
                // Small explicit parameters keep the exact denominator grids practical.
                search::bounded_points(bound.min(12), denominator)
            } else {
                vec![]
            };
            let root = args.get("root").map(data::number).transpose()?;
            let orientation = args.get("orientation").unwrap_or(if supplied.is_some() {
                "forward"
            } else {
                "both"
            });
            require(
                ["forward", "reverse", "both"].contains(&orientation),
                "invalid lift orientation",
            )?;
            require(
                root.as_ref().is_none_or(|r| {
                    pairs.iter().any(|(a, b)| {
                        (orientation != "reverse" && a.contains(r))
                            || (orientation != "forward" && b.contains(r))
                    })
                }),
                "--root must be in an active zero fibre",
            )?;
            let mut run = Run::new(&mode, 2, &settings);
            for (a, b) in pairs {
                if degree != 0 {
                    require(a.len() + 1 == degree, "supplied lift has the wrong degree")?;
                }
                if orientation != "reverse" {
                    search::lifts(&mut run, &a, &b, &points, &direct, root.as_ref())?;
                }
                if orientation != "forward" {
                    // Reverse only a genuinely completely split pair.
                    math::pte(&a, &b)?;
                    search::lifts(&mut run, &b, &a, &points, &direct, root.as_ref())?;
                }
            }
            run.summary();
        }
        _ => unreachable!(),
    }
    Ok(())
}
fn main() {
    if let Err(e) = coordinator::lifetime::monitor_parent()
        .map_err(|e| e.to_string())
        .and_then(|()| app())
    {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
