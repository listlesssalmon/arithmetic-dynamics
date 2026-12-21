use super::*;
use adyn::{
    discovery::{self as d, Controls, Objective, Pencil, Source},
    pte_library::{self as pte, Pair},
    research,
};
use std::path::Path;
type Options = BTreeMap<String, String>;
fn allowed(o: &Options, keys: &str) -> Result<()> {
    for k in o.keys() {
        require(
            k == "json" || keys.split_whitespace().any(|x| x == k),
            format!("unsupported --{k}"),
        )?;
    }
    Ok(())
}
fn pairs(o: &Options, n: usize) -> Result<Vec<Pair>> {
    let source = o.get("source").map(String::as_str).unwrap_or("known");
    let generated = matches!(source, "families" | "all");
    require(
        !o.contains_key("curve-steps") || (generated && pte::curve_family(n)),
        "--curve-steps requires a family source of size 10 or 12",
    )?;
    require(
        !o.contains_key("parameter-height") || (generated && matches!(n, 2..=8)),
        "--parameter-height requires a family source of size 2 through 8",
    )?;
    let rows = if let Some(path) = o.get("input") {
        require(!o.contains_key("source"), "use --input or --source")?;
        let mut value: serde_json::Value =
            serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        if let Some(rows) = value.get_mut("pte") {
            value = rows.take();
        }
        serde_json::from_value::<Vec<Pair>>(value).map_err(|e| e.to_string())?
    } else {
        let h = if pte::curve_family(n) {
            number(o, "curve-steps", 2)?
        } else {
            number(o, "parameter-height", if n == 7 { 3 } else { 2 })?
        };
        match source {
            "known" => pte::known(n)?,
            "families" => pte::family(n, h)?,
            "all" => {
                let mut rows = pte::known(n)?;
                if pte::has_family(n) {
                    rows.extend(pte::family(n, h)?);
                }
                rows
            }
            _ => return Err("source must be known, families or all".into()),
        }
    };
    require(!rows.is_empty(), "no PTE pairs")?;
    for r in &rows {
        r.verified()?;
        require(n == 0 || r.a.len() == n, "wrong pair size")?;
    }
    Ok(rows)
}
pub fn library(pos: &[String], o: &Options) -> Result<()> {
    require(pos == ["list"], "expected pte list")?;
    allowed(o, "size input source parameter-height curve-steps")?;
    let n = number(o, "size", 0usize)?;
    require(
        n >= 2 || o.contains_key("input"),
        "supply --size or --input",
    )?;
    let rows = pairs(o, n)?;
    let mut data = vec![];
    for r in rows {
        data.push(json!({"a":r.a,"b":r.b,"parameter":r.parameter,"source":r.source,"k":r.verified()?,"canonical":r.key()?}));
    }
    json_out(&data)
}
pub fn ledger(pos: &[String], o: &Options) -> Result<()> {
    require(
        pos.len() >= 2,
        "expected research history|records|export|retry|import FILE",
    )?;
    allowed(o, "grid-limit")?;
    let path = Path::new(&pos[1]);
    if pos[0] == "import" {
        require(pos.len() > 2, "supply certificates")?;
        let mut certs = vec![];
        for file in &pos[2..] {
            let v: serde_json::Value =
                serde_json::from_slice(&fs::read(file).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            if v.get("findings").is_some() {
                let report: d::Run = serde_json::from_value(v).map_err(|e| e.to_string())?;
                for row in &report.findings {
                    row.certificate.verify()?;
                }
                require(pos.len() == 3, "import one discovery report at a time")?;
                research::append(path, &report)?;
                return json_out(&report);
            } else if let Some(r) = v.get("results") {
                for key in ["accepted", "complete_graphs"] {
                    if let Some(a) = r[key].as_array() {
                        for item in a {
                            certs.push(
                                serde_json::from_value(item.clone()).map_err(|e| e.to_string())?,
                            );
                        }
                    }
                }
                if let Some(a) = r["unresolved"].as_array() {
                    for item in a {
                        certs.push(
                            serde_json::from_value(item[0].clone()).map_err(|e| e.to_string())?,
                        );
                    }
                }
            } else {
                certs.extend(adyn::catalogue::certificates(Path::new(file))?);
            }
        }
        let mut run = d::Run {
            settings: json!({"action":"import","files":&pos[2..]}),
            stopped: "imported".into(),
            ..Default::default()
        };
        for certificate in research::merge(certs)? {
            let seed_projective = match &certificate {
                Certificate::CompleteGraph { points, .. }
                | Certificate::InvariantSet { points, .. } => points.len() + 1,
                _ => unreachable!(),
            };
            run.findings.push(d::Finding {
                origin: json!("import"),
                seed_projective,
                certificate,
                unresolved: None,
                meets_objective: true,
            });
        }
        research::append(path, &run)?;
        return json_out(&run);
    }
    require(pos.len() == 2, "unexpected argument")?;
    let runs = research::read(path)?;
    if pos[0] == "history" {
        return json_out(&runs);
    }
    let certs = research::merge(
        runs.into_iter()
            .flat_map(|r| r.findings.into_iter().map(|f| f.certificate)),
    )?;
    match pos[0].as_str() {
        "records" => json_out(&research::records(&certs)),
        "export" => json_out(&certs),
        "retry" => {
            let run = research::retry(certs, number(o, "grid-limit", 1000000)?);
            research::append(path, &run)?;
            json_out(&run)
        }
        _ => Err("expected history|records|export|retry|import".into()),
    }
}
pub fn search(pos: &[String], o: &Options) -> Result<()> {
    allowed(
        o,
        "degree min-points improve min-fixed min-periodic min-component preperiod period min-period min-preperiod next height grid seconds budget count offset grid-limit ledger source input parameter-height curve-steps base direction preserve roots symmetry from catalogue catalogue-limit",
    )?;
    let degree = number(o, "degree", 0usize)?;
    require((2..=128).contains(&degree), "degree must be 2..128")?;
    require(
        !(o.contains_key("min-points") && o.contains_key("improve")),
        "use --min-points or --improve",
    )?;
    let minimum = if o.contains_key("improve") {
        number(o, "improve", 0usize)?
            .checked_add(1)
            .ok_or("threshold overflow")?
    } else {
        number(o, "min-points", 1)?
    };
    let optional = |name: &str| o.get(name).map(|_| number(o, name, 0usize)).transpose();
    let portrait = if let Some(v) = o.get("next") {
        v.split(',')
            .map(|s| s.parse::<usize>().map_err(|_| "invalid --next"))
            .collect::<std::result::Result<Vec<_>, _>>()?
    } else {
        vec![]
    };
    require(
        portrait.len() <= 12 && portrait.iter().all(|&i| i < portrait.len()),
        "supply at most 12 valid zero-based successor indices",
    )?;
    let objective = Objective {
        portrait,
        min_preperiod: number(o, "min-preperiod", 0)?,
        minimum,
        fixed: number(o, "min-fixed", 0)?,
        periodic: number(o, "min-periodic", 0)?,
        component: number(o, "min-component", 0)?,
        preperiod: optional("preperiod")?,
        period: optional("period")?,
        min_period: number(o, "min-period", 0)?,
    };
    require(
        objective.period.is_none_or(|n| n >= objective.min_period)
            && objective
                .preperiod
                .is_none_or(|m| m >= objective.min_preperiod),
        "inconsistent orbit constraints",
    )?;
    require(objective.period != Some(0), "period must be positive")?;
    if pos == ["orbit"] {
        require(
            objective.period.is_some() && objective.preperiod.is_some(),
            "supply --preperiod and --period",
        )?;
    }
    let c = Controls {
        degree,
        objective,
        seconds: number(o, "seconds", 30)?,
        budget: number(o, "budget", 1000)?,
        offset: number(o, "offset", 0)?,
        count: number(o, "count", 10)?,
        limit: number(o, "grid-limit", 10000)?,
    };
    require(c.count > 0, "positive count required")?;
    let grid = if let Some(g) = o.get("grid") {
        require(!o.contains_key("height"), "use --grid or --height")?;
        parse::list(g)?
    } else {
        d::grid(number(o, "height", 4)?)?
    };
    require(grid.len() <= 4096, "discovery grid exceeds 4096 points")?;
    let mut sources = vec![];
    let explicit = o.contains_key("source") || o.contains_key("input");
    let learn = o.contains_key("from") || o.contains_key("catalogue");
    let custom = o.contains_key("base")
        || o.contains_key("direction")
        || o.contains_key("preserve")
        || o.contains_key("roots");
    require(
        !(explicit && custom),
        "choose either PTE data or a custom construction",
    )?;
    require(
        !o.contains_key("catalogue-limit") || learn,
        "--catalogue-limit needs --catalogue or --from",
    )?;
    require(
        !(o.contains_key("parameter-height") || o.contains_key("curve-steps"))
            || (!custom && !learn && pte::has_family(degree - 1)),
        "family bounds require a supported PTE source",
    )?;
    if learn {
        require(
            !(custom || explicit || o.contains_key("from") && o.contains_key("catalogue")),
            "choose a single source of examples",
        )?;
        let cap = number(o, "catalogue-limit", 1000000)?;
        if let Some(expr) = o.get("from") {
            let cert = d::complete(&poly(expr)?, cap)?;
            sources = d::perturbations(&cert, degree)?;
        } else {
            let cat = adyn::catalogue::Catalogue::load(Path::new(&o["catalogue"]), cap)?;
            for entry in cat.entries.iter().filter(|e| e.degree <= degree) {
                for cert in entry.representatives() {
                    sources.extend(d::perturbations(cert, degree)?);
                }
            }
        }
    } else if custom {
        if let Some(r) = o.get("roots") {
            require(
                !o.contains_key("base")
                    && !o.contains_key("direction")
                    && !o.contains_key("preserve"),
                "--roots selects partial raising",
            )?;
            let a = parse::list(r)?;
            require(a.len() + 1 == degree, "need degree minus one roots")?;
            sources.extend(d::partial_sources(&a, &grid)?);
        } else {
            let u = poly(o.get("base").ok_or("supply --base")?)?;
            let marked = o
                .get("preserve")
                .map(|s| parse::list(s))
                .transpose()?
                .unwrap_or_default();
            let mut v = o
                .get("direction")
                .map(|s| poly(s))
                .transpose()?
                .unwrap_or_else(Polynomial::one);
            v = v.mul(&Polynomial::roots_poly(&marked));
            require(
                v != Polynomial::zero() && u.degree().max(v.degree()) == degree,
                "wrong pencil degree or zero direction",
            )?;
            sources.push(Source {
                pencil: Pencil { u, v },
                marked,
                origin: json!(o),
            });
        }
    } else {
        if explicit || matches!(degree, 3..=11 | 13) {
            let mut opts = o.clone();
            if !explicit {
                opts.insert("source".into(), "all".into());
            }
            for pair in pairs(&opts, degree - 1)? {
                sources.extend(d::orientations(&pair)?);
            }
        }
        if !explicit {
            sources.push(Source {
                pencil: Pencil {
                    u: Polynomial::x().pow(degree),
                    v: Polynomial::one(),
                },
                marked: vec![],
                origin: json!("unicritical"),
            });
            let a: Vec<Q> = (0..degree - 1)
                .map(|i| Q::from(i as i64 - (degree as i64 - 1) / 2))
                .collect();
            if degree >= 3 {
                sources.extend(d::partial_sources(&a, &grid)?);
            }
        }
    }
    if let Some(symmetry) = o.get("symmetry") {
        let parity = match symmetry.as_str() {
            "even" => 0,
            "odd" => 1,
            _ => return Err("symmetry must be odd or even".into()),
        };
        require(degree % 2 == parity, "incompatible symmetry and degree")?;
        if !explicit && !custom && !learn && parity == 1 {
            sources.insert(
                0,
                Source {
                    pencil: Pencil {
                        u: Polynomial::x().pow(degree),
                        v: Polynomial::x(),
                    },
                    marked: vec![],
                    origin: json!("odd trinomial"),
                },
            );
        }
        sources = sources
            .into_iter()
            .filter_map(|s| s.symmetric(parity))
            .collect();
    }
    let run = d::search_with_progress(
        &sources,
        &grid,
        &c,
        json!({"command":pos,"started_unix":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e|e.to_string())?.as_secs(),"options":o,"objective":c.objective,"sources":sources.len(),"grid":grid,"schedule":1}),
        |r| {
            eprintln!(
                "{} assignments, {} matched, {} unresolved",
                r.examined, r.matched, r.unresolved
            )
        },
    )?;
    if let Some(path) = o.get("ledger") {
        research::append(Path::new(path), &run)?;
    }
    if o.contains_key("json") {
        return json_out(&run);
    }
    println!(
        "{} assignments, {} unresolved, {} complete rejections. Stop reason: {}. Next offset: {}",
        run.examined, run.unresolved, run.rejected, run.stopped, run.next_offset
    );
    println!(
        "{} matches. Best complete {}, best sampled lower bound {}.",
        run.matched,
        run.best_complete.map_or("none".into(), |n| n.to_string()),
        run.best_lower_bound
            .map_or("none".into(), |n| n.to_string())
    );
    if run.findings.len() > 30 {
        println!("Showing selected results (up to 30). Use --json for all retained evidence.");
    }
    for row in run
        .findings
        .iter()
        .filter(|r| {
            r.meets_objective
                || r.unresolved.is_none()
                || Some(r.seed_projective) == run.best_lower_bound
        })
        .take(30)
    {
        let (p, n, scope) = match &row.certificate {
            Certificate::CompleteGraph {
                polynomial, points, ..
            } => (polynomial, points.len() + 1, "complete"),
            Certificate::InvariantSet {
                polynomial, points, ..
            } => (polynomial, points.len() + 1, "lower bound"),
            _ => unreachable!(),
        };
        println!(
            "{} projective ({scope}, seed {}), {}: {}",
            n,
            row.seed_projective,
            if row.meets_objective {
                "matched"
            } else {
                "unconfirmed or below target"
            },
            Polynomial::new(p.clone())
        );
    }
    Ok(())
}
