mod research_cli;
use adyn::{
    Result,
    arithmetic::Q,
    certificate::{self, Certificate},
    construct, examples, generate, graph, parse,
    polynomial::Polynomial,
    portrait::Portrait,
    require, search,
};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    process::Command,
};

const HELP: &str = r#"adyn — exact polynomial dynamics over Q

USAGE
  adyn analyse POLYNOMIAL [--target Q] [--grid-limit N]
  adyn pte list (--size N | --input FILE) [--source known|families|all] [--parameter-height H | --curve-steps N]
  adyn research history|records|export|retry|import FILE [CERT ...] [--grid-limit N]
  adyn search points|orbit --degree D [--min-points N | --improve N] [--preperiod M --period N]
    [--min-fixed N --min-periodic N --min-component N --min-period N --min-preperiod M --next I,...] [--height H | --grid Q,...]
    [--source known|families|all | --input FILE | --roots Q,... | --base U --direction V --preserve Q,...]
    [--parameter-height H | --curve-steps N]
    [--from POLYNOMIAL | --catalogue FILE] [--catalogue-limit N]
    [--seconds N --budget N --offset N --count N --grid-limit N --ledger FILE --symmetry odd|even --json]
  adyn evaluate batch [--input FILE] [--output FILE] [--include-graphs] [--catalogue FILE] [--min-points N] [--fail-fast]
  adyn points POLYNOMIAL [--limit N] [--radius R --growth Q] [--json] [--certificate FILE]
  adyn inspect POLYNOMIAL [--json]
  adyn orbit POLYNOMIAL --start Q [--steps N] [--bits N] [--json]
  adyn census [CATALOGUE ...] --degree D --max-finite N [--signature KEY] [--json]
  adyn portrait-scan [CATALOGUE ...] --degree D (--grid Q,... | --height H) [--discover] [--seed N]
    [--signature KEY] [--count N] [--budget PREFIXES] [--seconds N] [--memory-mb N]
    [--grid-limit N] [--catalogue-limit N] [--support Q,...] [--json]
  adyn portrait-solve --coordinates 0,1,... --next I,... [--critical I,...] [--support Q,...] [--json]
  adyn interpolate --arrows X:Y,... | --cycle X,... | --tail X,... [--degree D] [--json]
  adyn conjugacy POLYNOMIAL POLYNOMIAL [--json]
  adyn fibre cofactor --roots Q,... [--image Q] --inputs Q,... (--outputs Q,... | --targets Q,...)
    For searches, replace --roots with --root-sets "Q,...;Q,..." and use [--unresolved-limit N]
  adyn fibre pte --roots Q,... (--support Q,... | --height H)
  adyn fibre affine|raise --roots Q,... (--support Q,... | --height H) [--min-seed-points N] [--min-complete-points N] [--count N]
  adyn catalogue import FILE CERT... | count FILE | compare FILE OTHER | export FILE [--json]
  adyn catalogue migrate FILE (--dry-run | --output NEWFILE)
  adyn catalogue stats FILE [--degree D] [--points N] | show FILE SIGNATURE
  adyn catalogue import FILE CERT... [--multiple] [--source LABEL] [--dry-run]
  adyn catalogue export FILE [--representatives]
  adyn catalogue list FILE [--min-multiplicity N] [--degree D] [--min-points N] [--max-points N] [--max-cycle N]
    [--max-tail N] [--periodic-points N] [--largest-component N] [--json]
  adyn verify CERTIFICATE.json [--signature ordinary|marked]
  adyn generate --degree D --count N [--expanded] [--json] [--certificate FILE]
  adyn construct cycle|tail --degree D [--certificate FILE] [--dot FILE] [--svg FILE]
  adyn search cycle|tail --degree D [--length N] [--seconds N] [--strategy auto|general|odd]
    [--support Q,...] [--width N] [--workers 1..4] [--memory-mb N] [--budget LEAVES]
    [--count N --unique polynomial|conjugacy|graph --novel-against FILE --grid-limit N]
    --improve L targets length L+1; use instead of --length.
  adyn examples [--degree D] [--min-points N] [--period N] [--tail N] [--json]

--min-points N includes infinity and accepts exactly N projective points.

POLYNOMIALS
  Expressions use exact rationals, x, + - * /, nonnegative powers and parentheses.
  Implicit multiplication such as 3x^2 is accepted. Division must be by a constant.
  Prefix an ascending coefficient list with 'coeff:', for example coeff:-29/16,0,1.

EXAMPLES
  adyn points "x^2 - 29/16"
  adyn orbit "x^2 - 29/16" --start 3/4
  adyn inspect "(x^5 - 125*x^3 + 3004*x)/720"
  adyn construct cycle --degree 20
  adyn search cycle --degree 15 --length 18 --seconds 600
"#;
fn options(args: &[String]) -> Result<(Vec<String>, BTreeMap<String, String>)> {
    let mut pos = Vec::new();
    let mut opt = BTreeMap::new();
    let mut i = 0;
    while i < args.len() {
        if let Some(k) = args[i].strip_prefix("--") {
            if matches!(
                k,
                "json"
                    | "expanded"
                    | "ascii"
                    | "summary"
                    | "discover"
                    | "include-graphs"
                    | "fail-fast"
                    | "irreducible"
                    | "dry-run"
                    | "multiple"
                    | "representatives"
            ) {
                opt.insert(k.into(), "true".into());
                i += 1
            } else {
                require(i + 1 < args.len(), format!("--{k} needs a value"))?;
                require(
                    opt.insert(k.into(), args[i + 1].clone()).is_none(),
                    format!("duplicate --{k}"),
                )?;
                i += 2
            }
        } else {
            pos.push(args[i].clone());
            i += 1
        }
    }
    Ok((pos, opt))
}
fn number<T: std::str::FromStr>(o: &BTreeMap<String, String>, k: &str, d: T) -> Result<T> {
    o.get(k)
        .map(|x| x.parse().map_err(|_| format!("invalid --{k} value '{x}'")))
        .unwrap_or(Ok(d))
}
fn output_line(line: std::fmt::Arguments<'_>) -> Result<()> {
    use std::io::Write;
    match writeln!(std::io::stdout().lock(), "{line}") {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}
fn json_out<T: serde::Serialize>(v: &T) -> Result<()> {
    output_line(format_args!(
        "{}",
        serde_json::to_string_pretty(v).map_err(|e| e.to_string())?
    ))
}
fn poly(s: &str) -> Result<Polynomial> {
    parse::polynomial_input(s).map_err(|e| format!("invalid polynomial: {e}"))
}
fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(2)
    }
}
fn run() -> Result<()> {
    let mut a: Vec<_> = env::args().skip(1).collect();
    if a.is_empty() || matches!(a[0].as_str(), "help" | "--help" | "-h") {
        print!("{HELP}");
        return Ok(());
    }
    if a.iter().any(|v| matches!(v.as_str(), "--help" | "-h")) {
        let prefix = format!("  adyn {} ", a[0]);
        let mut show = false;
        for line in HELP.lines() {
            if line.starts_with("  adyn ") {
                show = line.starts_with(&prefix)
            } else if !line.starts_with("    ") {
                show = false
            }
            if show {
                println!("{line}");
            }
        }
        if a[0] == "fibre" {
            println!(
                "For affine and raise, --min-seed-points N (alias --min-points) screens sampled invariant sets. --min-complete-points N requires enumeration and disables default screening. Both include infinity. Use --preimages Q,... for extra probes, --unique polynomial|graph|conjugacy, --grid-limit N and --json."
            );
        }
        return Ok(());
    }
    let cmd = a.remove(0);
    let (pos, o) = options(&a)?;
    let as_json = o.contains_key("json");
    match cmd.as_str() {
        "analyse" => {
            require(pos.len() == 1, "analyse needs a polynomial")?;
            return json_out(&adyn::analysis::analyse(
                &poly(&pos[0])?,
                number(&o, "grid-limit", 1000000)?,
                o.get("target").map(|s| parse::rational(s)).transpose()?,
            )?);
        }
        "pte" => return research_cli::library(&pos, &o),
        "research" => return research_cli::ledger(&pos, &o),
        "search" if pos == ["points"] || pos == ["orbit"] => return research_cli::search(&pos, &o),
        "evaluate" => {
            require(pos == ["batch"], "expected evaluate batch")?;
            let batch = adyn::batch::Batch {
                limit: number(&o, "grid-limit", 1000000)?,
                minimum: number(&o, "min-points", 0)?,
                graphs: o.contains_key("include-graphs"),
                fail_fast: o.contains_key("fail-fast"),
                known: if let Some(path) = o.get("catalogue") {
                    Some(
                        adyn::catalogue::Catalogue::load(
                            path.as_ref(),
                            number(&o, "catalogue-limit", 1000000)?,
                        )?
                        .keys(),
                    )
                } else {
                    None
                },
            };
            let reader: Box<dyn std::io::BufRead> = match o.get("input").map(String::as_str) {
                None | Some("-") => Box::new(std::io::stdin().lock()),
                Some(p) => Box::new(std::io::BufReader::new(
                    fs::File::open(p).map_err(|e| e.to_string())?,
                )),
            };
            let writer: Box<dyn std::io::Write> = match o.get("output").map(String::as_str) {
                None | Some("-") => Box::new(std::io::stdout().lock()),
                Some(p) => Box::new(fs::File::create_new(p).map_err(|e| e.to_string())?),
            };
            return batch.stream(reader, writer);
        }
        "census" => {
            let degree = number(&o, "degree", 3usize)?;
            let mut known = BTreeSet::new();
            for path in &pos {
                known.extend(
                    adyn::catalogue::Catalogue::load(
                        path.as_ref(),
                        number(&o, "grid-limit", 1000000usize)?,
                    )?
                    .entries
                    .into_iter()
                    .filter(|e| e.degree == degree)
                    .map(|e| e.signature),
                );
            }
            let mut rows =
                adyn::census::enumerate(degree, number(&o, "max-finite", 5usize)?, &known)?;
            if let Some(key) = o.get("signature") {
                rows.retain(|r| &r.signature == key)
            }
            let mut groups = BTreeMap::new();
            for r in &rows {
                let counts = groups
                    .entry((r.projective_count, r.finite_cycles.clone(), r.maximum_tail))
                    .or_insert([0usize; 2]);
                counts[usize::from(r.known)] += 1;
            }
            if !as_json {
                println!("Projective points | finite cycles | maximum tail | known | missing");
                for ((n, cycles, tail), [missing, known]) in groups {
                    println!("{n:>17} | {cycles:>13?} | {tail:>12} | {known:>5} | {missing:>7}");
                }
                if o.contains_key("signature") {
                    for row in &rows {
                        println!(
                            "{}  {}  finite successors {:?}",
                            row.signature,
                            if row.known { "known" } else { "missing" },
                            row.finite_successors
                        );
                    }
                }
                return Ok(());
            }
            let groups:Vec<_>=groups.into_iter().map(|((n,cycles,tail),[missing,known])|json!({"projective_count":n,"finite_cycles":cycles,"maximum_tail":tail,"known":known,"missing":missing})).collect();
            return json_out(&json!({"candidates":rows,"groups":groups}));
        }
        "portrait-solve" => {
            let xs = parse::list(o.get("coordinates").ok_or("missing --coordinates")?)?;
            require(
                xs.starts_with(&[0.into(), 1.into()]),
                "normalise the first two vertex coordinates to 0,1",
            )?;
            let indices = |s: &str| {
                s.split(',')
                    .map(|j| {
                        j.parse::<usize>()
                            .map_err(|_| "invalid vertex index".to_string())
                    })
                    .collect::<Result<Vec<_>>>()
            };
            let next = match (o.get("next"), o.get("signature")) {
                (Some(s), None) => indices(s)?,
                (None, Some(key)) => {
                    adyn::census::candidates(
                        xs.len().saturating_sub(1),
                        xs.len() + 1,
                        &BTreeSet::new(),
                        false,
                    )?
                    .into_iter()
                    .find(|r| &r.signature == key && r.finite_successors.len() == xs.len() + 1)
                    .ok_or("no census target of this size and degree")?
                    .finite_successors
                }
                _ => return Err("supply either --next or --signature".into()),
            };
            let crit = o
                .get("critical")
                .map(|s| indices(s))
                .transpose()?
                .unwrap_or_default();
            require(
                crit.iter().all(|&j| j < next.len()),
                "critical vertex out of range",
            )?;
            let cap = number(&o, "grid-limit", 100000usize)?;
            let excluded = if let Some(path) = o.get("novel-against") {
                adyn::catalogue::Catalogue::load(path.as_ref(), cap)?
                    .entries
                    .into_iter()
                    .filter(|e| e.degree == xs.len() - 1)
                    .map(|e| e.signature)
                    .collect()
            } else {
                Default::default()
            };
            let sink = adyn::collection::Collection::new(
                number(&o, "count", 100usize)?,
                o.get("unique").map_or("polynomial", String::as_str),
                cap,
                excluded,
                o.contains_key("novel-against"),
                64 * 1024 * 1024,
            )?;
            let support = o.get("support").map(|s| parse::list(s)).transpose()?;
            let (equation, _) =
                solve_prefix(&xs, &next, &crit, support.as_deref(), &sink, false, || {
                    false
                })?;
            if !as_json {
                println!("Last-coordinate equation: {equation} = 0");
                collection_summary(
                    &sink.lock().unwrap(),
                    o.contains_key("novel-against"),
                    o.contains_key("novel-against")
                        || o.get("unique").is_some_and(|s| s == "graph"),
                );
                return Ok(());
            }
            return json_out(
                &json!({"equation":equation.coefficients(),"bounded_roots":support.is_some(),"results":sink.lock().unwrap().results}),
            );
        }
        "portrait-scan" => {
            let degree = number(&o, "degree", 3usize)?;
            require((2..=7).contains(&degree), "scan degree must be 2..7")?;
            let n = degree + 2;
            let discover = o.contains_key("discover");
            let memory = number(&o, "memory-mb", 128usize)?;
            require((1..=65536).contains(&memory), "invalid memory allowance")?;
            let bytes = memory * 1024 * 1024;
            let mut grid = scan_grid(&o, bytes / 4)?;
            let support = o.get("support").map(|s| parse::list(s)).transpose()?;
            let cap = number(&o, "grid-limit", 100000usize)?;
            let mut known = BTreeSet::new();
            for path in &pos {
                known.extend(
                    adyn::catalogue::Catalogue::load(
                        path.as_ref(),
                        number(&o, "catalogue-limit", 1000000usize)?,
                    )?
                    .entries
                    .into_iter()
                    .filter(|e| e.degree == degree)
                    .map(|e| e.signature),
                );
            }
            let mut rows: Vec<_> = adyn::census::candidates(degree, n, &known, !discover)?
                .into_iter()
                .filter(|r| {
                    r.finite_successors.len() == n
                        && (discover || !r.known)
                        && o.get("signature").is_none_or(|s| s == &r.signature)
                })
                .collect();
            let mode = o.get("unique").map_or("graph", String::as_str);
            require(
                !discover || mode == "graph",
                "discovery requires graph uniqueness",
            )?;
            if discover || o.contains_key("seed") {
                adyn::portrait::shuffle_scan(number(&o, "seed", 42u64)?, &mut grid, &mut rows);
            }
            let cap = cap.min(bytes / 4 / 128);
            let sink = adyn::collection::Collection::new(
                number(&o, "count", 1usize)?,
                mode,
                cap,
                known,
                !pos.is_empty(),
                memory * 1024 * 1024 / 2,
            )?;
            let budget = number(&o, "budget", 10000usize)?;
            let seconds = number(&o, "seconds", 60u64)?;
            let start = std::time::Instant::now();
            let mut prefixes = 0;
            let mut unresolved_prefixes = 0;
            let mut identity_grid_prefixes = 0;
            let mut examined = 0;
            let mut status = "exhausted";
            if !rows.is_empty() && grid.len() >= n - 3 {
                coordinate_prefixes(&mut vec![0.into(), 1.into()], &grid, n - 1, &mut |xs| {
                    for (index, row) in rows.iter().enumerate() {
                        if prefixes >= budget {
                            status = "candidate_budget";
                            return Ok(true);
                        }
                        if start.elapsed().as_secs() >= seconds {
                            status = "time_limit";
                            return Ok(true);
                        }
                        prefixes += 1;
                        examined = examined.max(index + 1);
                        let mut result = solve_prefix(
                            xs,
                            &row.finite_successors,
                            &[],
                            support.as_deref(),
                            &sink,
                            !discover,
                            || start.elapsed().as_secs() >= seconds,
                        );
                        if discover
                            && result
                                .as_ref()
                                .is_err_and(|e| e.starts_with("identically zero equation"))
                        {
                            identity_grid_prefixes += 1;
                            result = solve_prefix(
                                xs,
                                &row.finite_successors,
                                &[],
                                Some(&grid),
                                &sink,
                                false,
                                || start.elapsed().as_secs() >= seconds,
                            );
                        }
                        match result {
                            Ok((_, true)) => {
                                status = if sink.lock().unwrap().results.storage_limit {
                                    "storage_limit"
                                } else if start.elapsed().as_secs() >= seconds {
                                    "time_limit"
                                } else {
                                    "count_reached"
                                };
                                return Ok(true);
                            }
                            Ok(_) => (),
                            Err(e) if e.ends_with("supply --support") => unresolved_prefixes += 1,
                            Err(e) => return Err(e),
                        }
                    }
                    Ok(false)
                })?;
            }
            let data = sink.lock().unwrap();
            let mut reasons = BTreeMap::new();
            for (_, reason) in &data.results.unresolved {
                *reasons
                    .entry(
                        resource_reason(reason)
                            .ok_or_else(|| format!("unexpected enumeration error: {reason}"))?,
                    )
                    .or_insert(0usize) += 1;
            }
            require(
                data.results.verification_failures == 0,
                "internal invariant-set verification failure",
            )?;
            if as_json {
                return json_out(
                    &json!({"status":status,"seed_portraits_examined":examined,"identity_grid_prefixes":identity_grid_prefixes,"exact_solutions":data.results.qualifying,"unresolved_reasons":reasons,"prefixes":prefixes,"unresolved_prefixes":unresolved_prefixes,"bounded_roots":support.is_some(),"results":data.results}),
                );
            }
            println!(
                "Scan status: {status}\nSeed portraits examined: {}\nCoordinate prefixes examined: {prefixes}\nExact solutions: {}\nUnresolved prefixes: {unresolved_prefixes}\nIdentity prefixes searched on the grid: {identity_grid_prefixes}",
                examined, data.results.qualifying
            );
            collection_summary(&data, !pos.is_empty(), true);
            for (reason, count) in reasons {
                println!("  {reason}: {count}");
            }
        }
        "fibre" if pos == ["cofactor"] => {
            let list = |k: &str| parse::list(o.get(k).ok_or_else(|| format!("missing --{k}"))?);
            require(
                o.contains_key("outputs") != o.contains_key("targets"),
                "supply --outputs or --targets",
            )?;
            require(
                o.contains_key("roots") != o.contains_key("root-sets"),
                "supply --roots or --root-sets",
            )?;
            let inputs = list("inputs")?;
            let image = o.get("image").map(|v| v.parse::<Q>()).transpose()?;
            if o.contains_key("outputs") {
                let roots = list("roots")?;
                let outputs = list("outputs")?;
                let (family, s) = if let Some(c) = image {
                    let family = adyn::cofactor::Family::new(&roots, c, &inputs)?;
                    let s = family.reconstruct(&outputs)?;
                    require(
                        s.degree() + 1 == inputs.len() && s != Polynomial::zero(),
                        "cofactor degree dropped",
                    )?;
                    (family, s)
                } else {
                    adyn::cofactor::Family::infer_image(&roots, &inputs, &outputs)?
                };
                let f = family.expand(&s);
                let mut result = json!({"coefficients":f.coefficients(),"cofactor_in_x_squared":s.coefficients(),"degree":f.degree()});
                if !o.contains_key("image") {
                    result["image"] = json!(family.image());
                }
                return json_out(&result);
            }
            let sets = if let Some(raw) = o.get("root-sets") {
                raw.split(';')
                    .map(parse::list)
                    .collect::<Result<Vec<_>>>()?
            } else {
                vec![list("roots")?]
            };
            let opts = adyn::cofactor::Bounds {
                detail_limit: number(&o, "unresolved-limit", 100)?,
                minimum: number(&o, "min-points", 0)?,
                limit: number(&o, "grid-limit", 100000)?,
                budget: number(&o, "budget", 10000)?,
                seconds: number(&o, "seconds", 60)?,
                offset: number(&o, "offset", 0)?,
                irreducible: o.contains_key("irreducible"),
            };
            let known = if let Some(p) = o.get("novel-against") {
                adyn::catalogue::Catalogue::load(p.as_ref(), 1000000)?
                    .entries
                    .into_iter()
                    .filter(|e| e.degree == sets[0].len() * 2 + 2)
                    .map(|e| e.signature)
                    .collect()
            } else {
                Default::default()
            };
            let sink = adyn::collection::Collection::new(
                number(&o, "count", 1)?,
                "graph",
                opts.limit,
                known,
                o.contains_key("novel-against"),
                64 * 1024 * 1024,
            )?;
            let report =
                adyn::cofactor::scan(&sets, image, &inputs, &list("targets")?, &opts, &sink)?;
            let mut result = json!(report);
            result["results"] = json!(sink.lock().unwrap().results);
            return json_out(&result);
        }
        "fibre" => {
            use std::sync::atomic::{AtomicBool, Ordering};
            require(
                pos.len() == 1 && matches!(pos[0].as_str(), "affine" | "raise" | "pte"),
                "expected fibre affine|raise|pte",
            )?;
            let roots = parse::list(o.get("roots").ok_or("missing --roots")?)?;
            let support = match (o.get("support"), o.get("height")) {
                (Some(v), None) => parse::list(v)?,
                (None, Some(_)) => adyn::discovery::grid(number(&o, "height", 0)?)?,
                _ => return Err("supply --support or --height".into()),
            };
            let workers = number(&o, "workers", 1usize)?;
            let mb = number(&o, "memory-mb", 128usize)?;
            require(
                (1..=4).contains(&workers) && (1..=65536).contains(&mb),
                "invalid worker or memory bound",
            )?;
            let bytes = mb * 1024 * 1024;
            require(
                (roots.len() + support.len()).saturating_mul(512 * workers) < bytes / 4,
                "support exceeds working budget",
            )?;
            let mut fam = adyn::fibre::Fibres::new(&roots, &support)?;
            if let Some(probes) = o.get("preimages") {
                require(pos[0] != "pte", "preimage probes apply to affine and raise")?;
                let probes = parse::list(probes)?;
                require(
                    (roots.len() + support.len() + probes.len()).saturating_mul(512 * workers)
                        < bytes / 4,
                    "preimage support exceeds working budget",
                )?;
                fam.probe_preimages(&probes);
            }
            if pos[0] == "pte" {
                require(
                    !["min-points", "min-seed-points", "min-complete-points"]
                        .iter()
                        .any(|k| o.contains_key(*k)),
                    "PTE pairs have no projective point count, so --min-points does not apply",
                )?;
                let certs: Vec<_> = fam
                    .pte()
                    .map(|(_, b)| Certificate::PtePair {
                        a: roots.clone(),
                        b: b.clone(),
                    })
                    .collect();
                for cert in &certs {
                    cert.verify()?;
                }
                if as_json {
                    return json_out(&certs);
                }
                println!("Verified ideal PTE partners: {}", certs.len());
                for (level, partner) in fam.pte() {
                    println!("  Fibre value {level}: {}", compact_set(partner));
                }
                return Ok(());
            }
            let cap = number(&o, "grid-limit", 100000usize)?;
            let raise = pos[0] == "raise";
            let excluded: BTreeSet<_> = if let Some(path) = o.get("novel-against") {
                adyn::catalogue::Catalogue::load(path.as_ref(), cap)?
                    .entries
                    .into_iter()
                    .filter(|e| e.degree == roots.len() + usize::from(raise))
                    .map(|e| e.signature)
                    .collect()
            } else {
                Default::default()
            };
            let sink = adyn::collection::Collection::new(
                number(&o, "count", 1usize)?,
                o.get("unique").map_or("polynomial", String::as_str),
                cap,
                excluded,
                o.contains_key("novel-against"),
                bytes / 2,
            )?;
            let budget = number(&o, "budget", 100000usize)?;
            let seconds = number(&o, "seconds", 60u64)?;
            // Fibres stores finite points only. Preserve the historical default
            // of one more finite point than the number of marked roots.
            require(
                !(o.contains_key("min-points") && o.contains_key("min-seed-points")),
                "use only one seed threshold",
            )?;
            let complete = o.contains_key("min-complete-points");
            if complete {
                sink.lock().unwrap().minimum_complete = Some(number(&o, "min-complete-points", 0)?);
            }
            let min_projective = number(
                &o,
                "min-seed-points",
                number(&o, "min-points", if complete { 1 } else { roots.len() + 2 })?,
            )?;
            let min_finite = min_projective.saturating_sub(1).max(usize::from(!complete));
            let start = std::time::Instant::now();
            let stop = AtomicBool::new(false);
            let used = std::sync::Mutex::new(0usize);
            std::thread::scope(|scope| {
                for worker in 0..workers {
                    let (fam, sink, stop, used) = (&fam, &sink, &stop, &used);
                    scope.spawn(move || {
                        fam.search(
                            raise,
                            min_finite,
                            worker,
                            workers,
                            || {
                                stop.load(Ordering::Relaxed)
                                    || start.elapsed().as_secs() >= seconds
                                    || {
                                        let mut n = used.lock().unwrap();
                                        if *n >= budget {
                                            true
                                        } else {
                                            *n += 1;
                                            false
                                        }
                                    }
                            },
                            |f, points| {
                                let done = sink.lock().unwrap().invariant(f, points);
                                if done {
                                    stop.store(true, Ordering::Relaxed)
                                }
                                done
                            },
                        )
                    });
                }
            });
            let candidates = used.into_inner().unwrap();
            let data = sink.lock().unwrap();
            if as_json {
                return json_out(&json!({"candidates":candidates,"results":data.results}));
            }
            println!("Fibre assignments examined: {candidates}");
            collection_summary(
                &data,
                o.contains_key("novel-against"),
                complete
                    || o.contains_key("novel-against")
                    || o.get("unique").is_some_and(|s| s == "graph"),
            );
        }
        "catalogue" => {
            use adyn::catalogue::{Catalogue, certificates, entry};
            use std::path::Path;
            require(
                pos.len() >= 2,
                "catalogue import|export|count|compare FILE [INPUT]",
            )?;
            let path = Path::new(&pos[1]);
            let limit = number(&o, "grid-limit", 1_000_000usize)?;
            let mut cat = if pos[0] == "import" && !path.exists() {
                Catalogue::default()
            } else {
                Catalogue::load(path, limit)?
            };
            match pos[0].as_str() {
                "migrate" => {
                    cat.format = "adyn-catalogue-2".into();
                    if !o.contains_key("dry-run") {
                        let dest = o.get("output").ok_or("supply a fresh --output path")?;
                        let mut file = fs::File::create_new(dest).map_err(|e| e.to_string())?;
                        serde_json::to_writer_pretty(&mut file, &cat).map_err(|e| e.to_string())?;
                    }
                    return json_out(
                        &json!({"validated":cat.entries.len(),"format":cat.format,"dry_run":o.contains_key("dry-run")}),
                    );
                }
                "stats" | "show" => {
                    let mut distribution = BTreeMap::new();
                    let mut classes = 0;
                    let mut reps = 0;
                    let mut graphs = 0;
                    let mut maxima = BTreeMap::<usize, (usize, usize, usize)>::new();
                    let degree = number(&o, "degree", 0usize)?;
                    let points = number(&o, "points", 0usize)?;
                    let mut matches = vec![];
                    for e in &cat.entries {
                        if (degree != 0 && degree != e.degree)
                            || (points != 0 && points != e.projective_count)
                            || pos.get(2).is_some_and(|k| k != &e.signature)
                        {
                            continue;
                        }
                        let m = e.classes()?.len();
                        graphs += 1;
                        classes += m;
                        reps += e.representatives().count();
                        *distribution.entry(m).or_insert(0usize) += 1;
                        let top = maxima.entry(e.degree).or_default();
                        if e.projective_count > top.0 {
                            *top = (e.projective_count, 0, 0)
                        }
                        if e.projective_count == top.0 {
                            top.1 += 1;
                            top.2 += m
                        }
                        if pos[0] == "show" {
                            matches.push(e);
                        }
                    }
                    if pos[0] == "show" {
                        return json_out(&matches);
                    }
                    return json_out(
                        &json!({"graphs":graphs,"classes":classes,"representatives":reps,"multiplicities":distribution,"maxima":maxima}),
                    );
                }
                "import" => {
                    require(
                        pos.len() >= 3,
                        "supply certificate or search report file(s)",
                    )?;
                    if !path.exists() && o.contains_key("multiple") {
                        cat.format = "adyn-catalogue-2".into();
                    }
                    let multiple = cat.format == "adyn-catalogue-2";
                    require(
                        multiple || !o.contains_key("multiple"),
                        "migrate legacy catalogue to a new file first",
                    )?;
                    let mut outcomes = BTreeMap::new();
                    let mut keys = cat.keys();
                    let before = keys.len();
                    let mut duplicates = 0;
                    let mut added_by_degree = BTreeMap::new();
                    for file in &pos[2..] {
                        for c in certificates(file.as_ref())? {
                            let source = o.get("source").map(String::as_str).unwrap_or_else(|| {
                                Path::new(file)
                                    .file_name()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("input")
                            });
                            let e = match entry(&c, source, limit) {
                                Ok(e) => e,
                                Err(reason) => {
                                    if as_json || multiple {
                                        json_out(
                                            &json!({"outcome":"verification_failed","reason":reason,"saved":false}),
                                        )?;
                                    }
                                    return Err(reason);
                                }
                            };
                            if keys.insert((e.degree, e.signature.clone())) {
                                *added_by_degree.entry(e.degree).or_insert(0usize) += 1;
                                *outcomes.entry("new_graph").or_insert(0usize) += 1;
                                cat.entries.push(e)
                            } else if multiple {
                                let existing = cat
                                    .entries
                                    .iter_mut()
                                    .find(|g| g.degree == e.degree && g.signature == e.signature)
                                    .ok_or("missing graph key")?;
                                let outcome = existing.merge(e)?;
                                *outcomes.entry(outcome).or_insert(0) += 1;
                                duplicates += usize::from(outcome == "duplicate");
                            } else {
                                duplicates += 1;
                            }
                        }
                    }
                    if !o.contains_key("dry-run") {
                        cat.save(path)?
                    }
                    if multiple {
                        return json_out(
                            &json!({"graphs":cat.entries.len(),"outcomes":outcomes,"dry_run":o.contains_key("dry-run")}),
                        );
                    }
                    let added = keys.len() - before;
                    if as_json {
                        json_out(
                            &json!({"added":added,"duplicates":duplicates,"total":keys.len(),"added_by_degree":added_by_degree}),
                        )?
                    } else {
                        println!(
                            "{} — added {added}, duplicates {duplicates}, total {} certified complete graph classes",
                            path.display(),
                            keys.len()
                        );
                        for (degree, n) in added_by_degree {
                            println!("  Degree {degree}: {n} added");
                        }
                    }
                }
                "list" => {
                    let degree = number(&o, "degree", 0usize)?;
                    let min = number(&o, "min-points", 0usize)?;
                    let max = number(&o, "max-points", usize::MAX)?;
                    require(min <= max, "minimum projective point count exceeds maximum")?;
                    let tail = number(&o, "max-tail", usize::MAX)?;
                    let cycle = number(&o, "max-cycle", usize::MAX)?;
                    let periodic = o
                        .get("periodic-points")
                        .map(|_| number(&o, "periodic-points", 0usize))
                        .transpose()?;
                    let component = o
                        .get("largest-component")
                        .map(|_| number(&o, "largest-component", 0usize))
                        .transpose()?;
                    let mut rows = Vec::new();
                    if !as_json {
                        output_line(format_args!(
                            "Degree  Projective  Periodic  Max cycle  Max tail  Largest component  Polynomial"
                        ))?;
                    }
                    for e in &cat.entries {
                        if o.contains_key("min-multiplicity")
                            && e.classes()?.len() < number(&o, "min-multiplicity", 1usize)?
                        {
                            continue;
                        }
                        let max_cycle = e.cycle_lengths.iter().max().copied().unwrap_or(0);
                        let periods = e.cycle_lengths.iter().sum::<usize>();
                        // Each bracketed component contains one opening parenthesis per vertex.
                        let largest = e
                            .signature
                            .split(']')
                            .map(|s| s.matches('(').count())
                            .max()
                            .unwrap_or(0);
                        if (o.contains_key("degree") && e.degree != degree)
                            || !(min..=max).contains(&e.projective_count)
                            || e.maximum_tail > tail
                            || max_cycle > cycle
                            || periodic.is_some_and(|n| n != periods)
                            || component.is_some_and(|n| n != largest)
                        {
                            continue;
                        }
                        let coeff = adyn::catalogue::polynomial(&e.certificate)?;
                        if as_json {
                            rows.push(json!({"degree":e.degree,"signature":e.signature,"projective_count":e.projective_count,"periodic_points":periods,"maximum_cycle":max_cycle,"maximum_tail":e.maximum_tail,"largest_component":largest,"polynomial":coeff}));
                        } else {
                            output_line(format_args!(
                                "{:>6}  {:>10}  {periods:>8}  {max_cycle:>9}  {:>8}  {largest:>17}  {}",
                                e.degree,
                                e.projective_count,
                                e.maximum_tail,
                                Polynomial::new(coeff.to_vec())
                            ))?;
                        }
                    }
                    if as_json {
                        json_out(&rows)?
                    }
                }
                "count" => {
                    let mut counts = BTreeMap::new();
                    for e in cat.entries {
                        *counts.entry(e.degree).or_insert(0) += 1
                    }
                    if as_json {
                        json_out(&counts)?
                    } else {
                        println!(
                            "{} — {} certified complete graph classes",
                            path.display(),
                            counts.values().sum::<usize>()
                        );
                        for (degree, n) in counts {
                            println!("  Degree {degree}: {n}");
                        }
                    }
                }
                "export" if o.contains_key("representatives") => json_out(
                    &cat.entries
                        .iter()
                        .flat_map(|e| e.representatives())
                        .collect::<Vec<_>>(),
                )?,
                "export" => json_out(
                    &cat.entries
                        .into_iter()
                        .map(|e| e.certificate)
                        .collect::<Vec<_>>(),
                )?,
                "compare" => {
                    let other = Catalogue::load(
                        pos.get(2).ok_or("supply second catalogue")?.as_ref(),
                        limit,
                    )?;
                    let (a, b) = (cat.keys(), other.keys());
                    if as_json {
                        json_out(
                            &json!({"shared":a.intersection(&b).count(),"only_first":a.difference(&b).collect::<Vec<_>>(),"only_second":b.difference(&a).collect::<Vec<_>>()}),
                        )?
                    } else {
                        let mut rows = BTreeMap::<usize, [usize; 3]>::new();
                        let mut totals = [0usize; 3];
                        for (key, column) in a
                            .intersection(&b)
                            .map(|k| (k, 0))
                            .chain(a.difference(&b).map(|k| (k, 1)))
                            .chain(b.difference(&a).map(|k| (k, 2)))
                        {
                            rows.entry(key.0).or_default()[column] += 1;
                            totals[column] += 1;
                        }
                        println!(
                            "Certified complete graph classes
First: {}
Second: {}",
                            pos[1], pos[2]
                        );
                        println!(
                            "{:>6}  {:>8}  {:>12}  {:>12}",
                            "Degree", "Shared", "Only first", "Only second"
                        );
                        for (degree, [s, f, b]) in rows {
                            println!("{degree:>6}  {s:>8}  {f:>12}  {b:>12}");
                        }
                        println!(
                            "{:>6}  {:>8}  {:>12}  {:>12}",
                            "Total", totals[0], totals[1], totals[2]
                        );
                    }
                }
                _ => return Err("unknown catalogue operation".into()),
            }
        }
        "points" => {
            require(pos.len() == 1, "points needs one polynomial")?;
            let f = poly(&pos[0])?;
            let limit = number(&o, "limit", 1_000_000usize)?;
            let radius = o
                .get("radius")
                .map(|x| x.parse::<i64>().map_err(|_| "invalid radius"))
                .transpose()?;
            let growth = o.get("growth").map(|x| x.parse::<Q>()).transpose()?;
            require(
                radius.is_some() == growth.is_some(),
                "--radius and --growth must be supplied together",
            )?;
            let bound = radius.zip(growth.clone());
            let g = graph::enumerate_with_radius(&f, limit, bound)?;
            let poly_label = f.to_string();
            let portrait = Portrait {
                polynomial: &poly_label,
                degree: f.degree(),
                points: &g.points,
                successors: &g.successors,
                complete: true,
            };
            export_portrait(&portrait, o.get("dot"), o.get("svg"))?;
            if let Some(path) = o.get("certificate") {
                certificate::write(
                    path,
                    &Certificate::CompleteGraph {
                        polynomial: f.coefficients().to_vec(),
                        points: g.points.clone(),
                        successors: g.successors.clone(),
                        grid_limit: limit,
                        radius,
                        growth,
                    },
                )?
            }
            let signature = if o.contains_key("signature") {
                Some(adyn::signature::projective(
                    &g.points,
                    &g.successors,
                    marked(&o)?,
                    true,
                )?)
            } else {
                None
            };
            if as_json {
                json_out(
                    &json!({"polynomial":f.to_string(),"degree":f.degree(),"graph":g,"signature":signature}),
                )?
            } else {
                println!(
                    "Polynomial: {f}\nDegree: {}\nCertified complete: yes\nFinite points: {}\nProjective points: {}\nMaximum period: {}\nMaximum tail: {}\nDenominator bound: denominators divide {}\nEscape bound: |x| >= {} escapes with certified growth\nGrid examined: {}",
                    f.degree(),
                    g.points.len(),
                    g.points.len() + 1,
                    g.max_period,
                    g.max_tail,
                    g.denominator_bound,
                    g.escape_radius,
                    g.grid_size
                );
                if let Some(key) = signature {
                    println!("{key}");
                }
                println!(
                    "Points: {}",
                    g.points
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                println!(
                    "\n{}",
                    portrait.text(o.contains_key("ascii"), o.contains_key("summary"))?
                );
            }
        }
        "inspect" => {
            require(pos.len() == 1, "inspect needs one polynomial")?;
            let f = poly(&pos[0])?;
            let d = f.derivative();
            let fixed = f.sub(&Polynomial::x());
            let (roots, status) = adyn::roots::rational(&fixed, 100_000);
            let data: Vec<_> = roots
                .iter()
                .map(|x| json!({"point":x,"multiplier":d.eval(x)}))
                .collect();
            if as_json {
                json_out(
                    &json!({"polynomial":f.to_string(),"coefficients":f.coefficients(),"degree":f.degree(),"leading_coefficient":f.leading(),"derivative":d.to_string(),"rational_fixed_points":data,"root_search":"rational-root theorem; trial bound 100000","root_status":status}),
                )?
            } else {
                println!(
                    "Polynomial: {f}\nDegree: {}\nLeading coefficient: {}\nDerivative: {d}",
                    f.degree(),
                    f.leading()
                );
                if status != "complete" {
                    println!("Rational fixed point search: {status}");
                }
                if roots.is_empty() && status == "complete" {
                    println!("Rational fixed points: none (complete)")
                } else {
                    for x in roots {
                        println!("Fixed point {x}, multiplier {}", d.eval(&x))
                    }
                }
                if f.degree() >= 2 {
                    let lc = f.leading();
                    let next = f
                        .coefficients()
                        .get(f.degree() - 1)
                        .cloned()
                        .unwrap_or(0.into());
                    let shift = -&(&next / &(&Q::from(f.degree() as i64) * lc));
                    if shift.is_zero() {
                        println!("Affine normalisation: already centered")
                    } else {
                        println!("Centered translation: x = y + {shift}")
                    }
                }
            }
        }
        "orbit" => {
            require(pos.len() == 1, "orbit needs one polynomial")?;
            let f = poly(&pos[0])?;
            let mut x: Q = o.get("start").ok_or("orbit requires --start Q")?.parse()?;
            let steps = number(&o, "steps", 100usize)?;
            let bits = number(&o, "bits", 100_000usize)?;
            let radius = graph::auto_radius(&f).ok();
            let mut seen = BTreeMap::new();
            let mut orbit = Vec::new();
            let mut status = "limit";
            for i in 0..steps {
                if let Some(&j) = seen.get(&x) {
                    if as_json {
                        json_out(
                            &json!({"polynomial":f.to_string(),"orbit":orbit,"status":"repeated","tail":j,"period":i-j}),
                        )?
                    } else {
                        println!(
                            "Orbit: {}",
                            orbit
                                .iter()
                                .map(ToString::to_string)
                                .collect::<Vec<_>>()
                                .join(" -> ")
                        );
                        println!("Repeated after tail {j}; period {}", i - j)
                    }
                    return Ok(());
                }
                if x.numerator().to_string().len() * 4 + x.denominator().to_string().len() * 4
                    > bits
                {
                    status = "arithmetic_limit";
                    break;
                }
                if let Some(r) = radius {
                    if x.abs() >= Q::from(r) && f.eval(&x).abs() > x.abs() {
                        status = "certified_escape";
                        orbit.push(x);
                        break;
                    }
                }
                seen.insert(x.clone(), i);
                orbit.push(x.clone());
                x = f.eval(&x)
            }
            if as_json {
                json_out(
                    &json!({"polynomial":f.to_string(),"orbit":orbit,"status":status,"escape_radius":radius}),
                )?
            } else {
                println!(
                    "Orbit: {}",
                    orbit
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(" -> ")
                );
                println!(
                    "Status: {status}{}",
                    if status == "limit" {
                        " (no escape or periodicity claim)"
                    } else {
                        ""
                    }
                )
            }
        }
        "interpolate" => {
            let (mut xs, mut ys, mut kind) = (Vec::new(), Vec::new(), "arrows");
            if let Some(s) = o.get("arrows") {
                for item in s.split(',') {
                    let (a, b) = item.split_once(':').ok_or("arrows must be X:Y pairs")?;
                    xs.push(a.parse()?);
                    ys.push(b.parse()?);
                }
            } else if let Some(s) = o.get("cycle") {
                kind = "cycle";
                xs = parse::list(s)?;
                require(xs.len() >= 2, "cycle needs at least two points")?;
                ys = xs.iter().cycle().skip(1).take(xs.len()).cloned().collect()
            } else if let Some(s) = o.get("tail") {
                kind = "tail";
                xs = parse::list(s)?;
                require(xs.len() >= 2, "tail needs at least two points")?;
                ys = xs
                    .iter()
                    .skip(1)
                    .cloned()
                    .chain(std::iter::once(xs.last().unwrap().clone()))
                    .collect()
            } else {
                return Err("interpolate needs --arrows, --cycle, or --tail".into());
            }
            let f = Polynomial::interpolate(&xs, &ys)?;
            if let Some(d) = o.get("degree") {
                let d = d.parse::<usize>().map_err(|_| "invalid degree")?;
                require(
                    f.degree() == d,
                    format!("unique interpolant has degree {}, not {d}", f.degree()),
                )?
            }
            for (x, y) in xs.iter().zip(&ys) {
                require(
                    f.eval(x) == *y,
                    "internal interpolation verification failed",
                )?
            }
            if as_json {
                json_out(
                    &json!({"kind":kind,"polynomial":f.to_string(),"coefficients":f.coefficients(),"degree":f.degree(),"inputs":xs,"outputs":ys,"unique_among_degree_at_most":xs.len()-1}),
                )?
            } else {
                println!(
                    "Polynomial: {f}\nDegree: {}\nAll {} arrows verified exactly.\nThe data determine a unique polynomial of degree at most {}.",
                    f.degree(),
                    xs.len(),
                    xs.len() - 1
                )
            }
        }
        "conjugacy" => {
            require(pos.len() == 2, "conjugacy needs two polynomials")?;
            let (f, g) = (poly(&pos[0])?, poly(&pos[1])?);
            let ans = f.affine_conjugacy(&g)?;
            if as_json {
                json_out(
                    &json!({"affinely_conjugate_over_Q":ans.is_some(),"transformation":ans.as_ref().map(|(s,t)|json!({"slope":s,"offset":t})),"scope":"rational affine conjugacy"}),
                )?
            } else if let Some((s, t)) = ans {
                println!("Affinely conjugate over Q by L(x)={s}*x + {t}; g = L o f o L^-1")
            } else {
                println!(
                    "No rational affine conjugacy found by the exact leading-coefficient test. This says nothing about non-affine conjugacy over an algebraic closure."
                )
            }
        }
        "verify" => {
            if o.contains_key("signature") {
                require(pos.len() == 1, "supply certificate file")?;
                for c in adyn::catalogue::certificates(pos[0].as_ref())? {
                    println!("{}", certificate::signature(&c, marked(&o)?)?)
                }
                return Ok(());
            }
            require(pos.len() == 1, "verify needs one certificate file")?;
            for result in certificate::verify_file(&pos[0])? {
                println!("{result}");
            }
        }
        "generate" => {
            let d = number(&o, "degree", 0usize)?;
            let n = number(&o, "count", 1usize)?;
            let certs = generate::generate(d, n)?;
            if let Some(path) = o.get("certificate") {
                if certs.len() == 1 {
                    certificate::write(path, &certs[0])?
                } else {
                    fs::write(
                        path,
                        serde_json::to_string_pretty(&certs).map_err(|e| e.to_string())? + "\n",
                    )
                    .map_err(|e| e.to_string())?
                }
            }
            if as_json {
                json_out(&certs)?
            } else {
                if let Some(Certificate::Generated { a, b, points, .. }) = certs.first() {
                    let (_, k) = adyn::polynomial::pte(a, b)?;
                    println!(
                        "Generated {} pairwise non-conjugate polynomials.\nDegree: {d}\nGuaranteed projective points per map: at least {}\n\nF_t(x) = x + (t-x)*P(x)/K\nA = {}\nB = {}\nP(x) = {}\nK = {k}\nAttachment target a0 = {}\n\n #  u  t  max |fixed multiplier|",
                        certs.len(),
                        points.len() + 1,
                        compact_set(a),
                        compact_set(b),
                        factored_roots(a),
                        a[0]
                    );
                }
                for (i, c) in certs.iter().enumerate() {
                    if let Certificate::Generated {
                        polynomial,
                        t,
                        u,
                        max_abs_multiplier,
                        ..
                    } = c
                    {
                        println!("{:>2}  {u}  {t}  {max_abs_multiplier}", i + 1);
                        if o.contains_key("expanded") {
                            println!("    {}", Polynomial::new(polynomial.clone()));
                        }
                    }
                }
                println!(
                    "\nNon-conjugacy: certified by the strictly increasing maximum absolute fixed-point multiplier."
                );
            }
            if o.contains_key("dot") || o.contains_key("svg") {
                require(
                    certs.len() == 1,
                    "portrait export from generate requires --count 1",
                )?;
                if let Certificate::Generated {
                    polynomial,
                    points,
                    successors,
                    ..
                } = &certs[0]
                {
                    let f = Polynomial::new(polynomial.clone());
                    let label = f.to_string();
                    let portrait = Portrait {
                        polynomial: &label,
                        degree: f.degree(),
                        points,
                        successors,
                        complete: false,
                    };
                    export_portrait(&portrait, o.get("dot"), o.get("svg"))?;
                }
            }
        }
        "construct" => {
            require(
                pos.len() == 1 && matches!(pos[0].as_str(), "cycle" | "tail"),
                "construct needs cycle or tail",
            )?;
            let degree = number(&o, "degree", 0usize)?;
            let tail = pos[0] == "tail";
            let c = construct::elementary(degree, tail)?;
            let cert = construct::certificate(&c);
            if let Some(path) = o.get("certificate") {
                certificate::write(path, &cert)?;
            }
            let successors: Vec<_> = c
                .orbit
                .iter()
                .skip(1)
                .cloned()
                .chain(std::iter::once(if tail {
                    c.orbit.last().unwrap().clone()
                } else {
                    c.orbit[0].clone()
                }))
                .collect();
            let label = c.polynomial.to_string();
            let portrait = Portrait {
                polynomial: &label,
                degree,
                points: &c.orbit,
                successors: &successors,
                complete: false,
            };
            export_portrait(&portrait, o.get("dot"), o.get("svg"))?;
            if as_json {
                json_out(&cert)?;
            } else {
                println!(
                    "Polynomial: {}\nDegree: {degree}\nCertified {} length: {}\nOrbit: {}\nComplete rational graph: not claimed",
                    c.polynomial,
                    if tail { "tail" } else { "cycle" },
                    c.orbit.len() - usize::from(tail),
                    c.orbit
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(" -> ")
                );
            }
        }
        "search" => {
            require(
                pos.len() == 1 && matches!(pos[0].as_str(), "cycle" | "tail"),
                "search needs cycle or tail",
            )?;
            let kind = if pos[0] == "cycle" {
                search::Kind::Cycle
            } else {
                search::Kind::Tail
            };
            let degree = number(&o, "degree", 0usize)?;
            require(
                !(o.contains_key("length") && o.contains_key("improve")),
                "choose --length or --improve",
            )?;
            let length = o
                .get("length")
                .map(|x| x.parse::<usize>().map_err(|_| "invalid --length"))
                .transpose()?;
            let length = if let Some(s) = o.get("improve") {
                Some(
                    s.parse::<usize>()
                        .ok()
                        .and_then(|x| x.checked_add(1))
                        .ok_or("invalid --improve lower bound")?,
                )
            } else {
                length
            };
            let workers = number(&o, "workers", 1usize)?;

            let opts = search::Options {
                workers,
                memory_mb: number(&o, "memory-mb", 256usize)?,
                degree,
                length,
                seconds: number(&o, "seconds", 30u64)?,
                budget: number(&o, "budget", 1_000_000u64)?,
                seed: number(&o, "seed", 1u64)?,
                bound: number(&o, "bound", degree.saturating_add(5) as i64)?,
                support: o.get("support").map(|s| parse::list(s)).transpose()?,
                width: o
                    .get("width")
                    .map(|s| s.parse().map_err(|_| "invalid --width"))
                    .transpose()?,
                strategy: o.get("strategy").cloned().unwrap_or("auto".into()),
            };
            if ["count", "unique", "novel-against"]
                .iter()
                .any(|k| o.contains_key(*k))
            {
                require(
                    (32..=4096).contains(&opts.memory_mb),
                    "multi-result searches need 32..4096 MiB (half is reserved for the search engine)",
                )?;
                require(
                    !o.contains_key("svg") && !o.contains_key("dot"),
                    "use a single-witness search for direct portrait export",
                )?;
                let memory = opts.memory_mb * 1024 * 1024;
                let cap = number(&o, "grid-limit", 100000usize)?.min(memory / 4 / 128);
                let excluded: BTreeSet<String> = if let Some(path) = o.get("novel-against") {
                    adyn::catalogue::Catalogue::load(
                        path.as_ref(),
                        number(&o, "catalogue-limit", 1000000usize)?,
                    )?
                    .entries
                    .into_iter()
                    .filter(|e| e.degree == degree)
                    .map(|e| e.signature)
                    .collect()
                } else {
                    Default::default()
                };
                let key_bytes: usize = excluded.iter().map(|k| k.len() + 128).sum();
                require(
                    key_bytes < memory / 4,
                    "catalogue exclusion keys exceed result memory budget",
                )?;
                let sink = adyn::collection::Collection::new(
                    number(&o, "count", 1usize)?,
                    o.get("unique").map_or("polynomial", String::as_str),
                    cap,
                    excluded,
                    o.contains_key("novel-against"),
                    memory / 4 - key_bytes,
                )?;
                let mut search_opts = opts.clone();
                search_opts.memory_mb /= 2;
                let mut report =
                    search::run_collect(kind, &search_opts, Some(sink.clone()), |n, t, s| {
                        eprintln!("{s}: {n} leaves in {:.1}s", t.as_secs_f64())
                    })?;
                let data = sink.lock().unwrap();
                report.witness = None;
                if data.results.storage_limit {
                    report.status = "storage_limit".into();
                    report.finite_domain_complete = false
                }
                if let Some(path) = o.get("certificate") {
                    let batch: Vec<_> = data
                        .results
                        .accepted
                        .iter()
                        .chain(&data.results.complete_graphs)
                        .chain(data.results.unresolved.iter().map(|(c, _)| c))
                        .collect();
                    if !batch.is_empty() {
                        let file = fs::OpenOptions::new()
                            .write(true)
                            .create_new(true)
                            .open(path)
                            .map_err(|e| e.to_string())?;
                        serde_json::to_writer_pretty(file, &batch).map_err(|e| e.to_string())?;
                    }
                }
                if as_json {
                    json_out(&json!({"search":report,"results":data.results}))?
                } else {
                    println!(
                        "Search status: {}\nCandidates examined: {}",
                        report.status, report.candidates_examined
                    );
                    collection_summary(
                        &data,
                        o.contains_key("novel-against"),
                        o.contains_key("novel-against")
                            || o.get("unique").is_some_and(|s| s == "graph"),
                    );
                }
                return Ok(());
            }
            let report = search::run(kind, &opts, |c, elapsed, strategy| {
                eprintln!(
                    "search: {:.1}s, {c} candidates, strategy {strategy}",
                    elapsed.as_secs_f64()
                );
            })?;
            if let (Some(path), Some(cert)) = (o.get("certificate"), report.witness.as_ref()) {
                certificate::write(path, cert)?;
            }
            if let Some(
                cert @ Certificate::SearchWitness {
                    polynomial,
                    points,
                    tail,
                    ..
                },
            ) = report.witness.as_ref()
            {
                cert.verify()?;
                let f = Polynomial::new(polynomial.clone());
                let successors: Vec<_> = points
                    .iter()
                    .skip(1)
                    .cloned()
                    .chain(std::iter::once(if *tail {
                        points.last().unwrap().clone()
                    } else {
                        points[0].clone()
                    }))
                    .collect();
                let label = f.to_string();
                let portrait = Portrait {
                    polynomial: &label,
                    degree: f.degree(),
                    points,
                    successors: &successors,
                    complete: false,
                };
                export_portrait(&portrait, o.get("dot"), o.get("svg"))?;
            }
            if as_json {
                json_out(&report)?;
            } else {
                println!(
                    "Search status: {}\nObjective: degree-{} {} of length {}\nStrategy: {}\nSeed: {}\nCandidates examined: {}\nElapsed: {:.3}s\nFinite domain completed: {}",
                    report.status,
                    report.degree,
                    report.objective,
                    report.target_length,
                    report.strategy,
                    report.seed,
                    report.candidates_examined,
                    report.elapsed_ms as f64 / 1000.0,
                    if report.finite_domain_complete {
                        "yes"
                    } else {
                        "no"
                    }
                );
                if let Some(Certificate::SearchWitness {
                    polynomial,
                    points,
                    tail,
                    ..
                }) = &report.witness
                {
                    println!(
                        "Certified witness: {}\nPolynomial: {}\nComplete graph: not claimed",
                        points.len() - usize::from(*tail),
                        Polynomial::new(polynomial.clone())
                    );
                } else {
                    println!(
                        "No witness was found in this bounded search; no global nonexistence claim is made."
                    );
                }
            }
        }
        "examples" => {
            let d = o
                .get("degree")
                .map(|x| x.parse::<usize>().map_err(|_| "invalid degree"))
                .transpose()?;
            let min = number(&o, "min-points", 0usize)?;
            let per = o
                .get("period")
                .map(|x| x.parse::<usize>().map_err(|_| "invalid period"))
                .transpose()?;
            let tail = o
                .get("tail")
                .map(|x| x.parse::<usize>().map_err(|_| "invalid tail"))
                .transpose()?;
            let e: Vec<_> = examples::catalogue()?
                .into_iter()
                .filter(|e| {
                    d.is_none_or(|x| e.degree == x)
                        && (e.finite_points.unwrap_or(0) + 1 >= min)
                        && per.is_none_or(|x| e.period == Some(x))
                        && tail.is_none_or(|x| e.tail == Some(x))
                })
                .collect();
            if as_json {
                json_out(&e)?
            } else {
                for x in e {
                    println!(
                        "{}: degree {}, {}, points {}, certification {}, provenance: {}",
                        x.name,
                        x.degree,
                        examples::polynomial(&x),
                        x.finite_points
                            .map(|n| (n + 1).to_string())
                            .unwrap_or("unrecorded".into()),
                        if x.complete {
                            "complete"
                        } else {
                            "lower bound"
                        },
                        x.provenance
                    )
                }
            }
        }
        _ => return Err(format!("unknown command '{cmd}'\n\n{HELP}")),
    }
    Ok(())
}

fn export_portrait(p: &Portrait<'_>, dot: Option<&String>, svg: Option<&String>) -> Result<()> {
    if dot.is_none() && svg.is_none() {
        return Ok(());
    }
    let source = p.dot()?;
    if let Some(path) = dot {
        fs::write(path, &source)
            .map_err(|e| format!("could not write DOT portrait '{path}': {e}"))?;
    }
    if let Some(path) = svg {
        let mut child = Command::new("dot").args(["-Tsvg", "-o", path]).stdin(std::process::Stdio::piped())
            .spawn().map_err(|e| format!("SVG export needs the optional Graphviz 'dot' executable ({e}); install Graphviz or use --dot FILE"))?;
        use std::io::Write;
        child
            .stdin
            .as_mut()
            .ok_or("could not open Graphviz input")?
            .write_all(source.as_bytes())
            .map_err(|e| format!("could not send portrait to Graphviz: {e}"))?;
        let status = child.wait().map_err(|e| format!("Graphviz failed: {e}"))?;
        require(status.success(), "Graphviz dot failed to render SVG")?;
    }
    Ok(())
}

fn compact_set(values: &[Q]) -> String {
    let set: BTreeSet<_> = values.iter().cloned().collect();
    let symmetric = set.iter().all(|q| set.contains(&(-q)));
    if symmetric {
        let mut parts = Vec::new();
        if set.contains(&Q::from(0)) {
            parts.push("0".into());
        }
        parts.extend(set.iter().filter(|q| q.sign() > 0).map(|q| format!("±{q}")));
        format!("{{{}}}", parts.join(", "))
    } else {
        format!(
            "{{{}}}",
            values
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

fn factored_roots(values: &[Q]) -> String {
    values
        .iter()
        .map(|a| {
            if a.is_zero() {
                "x".into()
            } else if a.sign() < 0 {
                format!("(x + {})", a.abs())
            } else {
                format!("(x - {a})")
            }
        })
        .collect::<Vec<_>>()
        .join("")
}
fn marked(o: &BTreeMap<String, String>) -> Result<bool> {
    match o.get("signature").map(String::as_str) {
        Some("marked") => Ok(true),
        Some("ordinary") | None => Ok(false),
        _ => Err("--signature ordinary or marked".into()),
    }
}

fn solve_prefix(
    xs: &[Q],
    next: &[usize],
    crit: &[usize],
    support: Option<&[Q]>,
    sink: &adyn::collection::Shared,
    exact: bool,
    expired: impl Fn() -> bool,
) -> Result<(Polynomial, bool)> {
    let (a, b, equation) = adyn::portrait::eliminate_vertex(xs, next)?;

    let candidates = if let Some(s) = support {
        s.to_vec()
    } else {
        require(
            equation != Polynomial::zero(),
            "identically zero equation: supply --support",
        )?;
        // Bound total trial division and avoid silent partial divisor lists.
        let (c, _) = equation.clear();
        for v in [c.last(), c.iter().find(|v| !v.is_zero())]
            .into_iter()
            .flatten()
        {
            require(
                v.to_i64().is_some_and(|k| k.unsigned_abs() <= 10000000000),
                "divisor search too large: supply --support",
            )?;
        }
        adyn::roots::rational(&equation, 200002).0
    };
    for z in candidates {
        if expired() {
            return Ok((equation, true));
        }
        if xs.contains(&z) || !equation.eval(&z).is_zero() {
            continue;
        }
        let f = a.add(&b.scale(&z));
        if f.degree() != xs.len() - 1 {
            continue;
        }
        let mut points = xs.to_vec();
        points.push(z);
        if crit
            .iter()
            .any(|&j| !f.derivative().eval(&points[j]).is_zero())
        {
            continue;
        }
        require(
            points
                .iter()
                .zip(next)
                .all(|(x, &j)| f.eval(x) == points[j]),
            "elimination produced a false arrow",
        )?;
        let mut sink = sink.lock().unwrap();
        let before = sink.results.unresolved.len();
        let stop = if exact {
            sink.exact_portrait(f, points)
        } else {
            sink.invariant(f, points)
        };
        if let Some((_, reason)) = sink.results.unresolved.get(before) {
            require(
                resource_reason(reason).is_some(),
                format!("unexpected enumeration error: {reason}"),
            )?;
        }
        require(
            sink.results.verification_failures == 0,
            "internal invariant-set verification failure",
        )?;
        if stop {
            return Ok((equation, true));
        }
    }
    Ok((equation, false))
}

fn coordinate_prefixes(
    xs: &mut Vec<Q>,
    grid: &[Q],
    length: usize,
    visit: &mut impl FnMut(&[Q]) -> Result<bool>,
) -> Result<bool> {
    if xs.len() == length {
        return visit(xs);
    }
    for x in grid {
        if xs.contains(x) {
            continue;
        }
        xs.push(x.clone());
        let stop = coordinate_prefixes(xs, grid, length, visit)?;
        xs.pop();
        if stop {
            return Ok(true);
        }
    }
    Ok(false)
}

fn collection_summary(data: &adyn::collection::Collection, novelty: bool, enumerated: bool) {
    let r = &data.results;
    println!(
        "Accepted witnesses: {}   Duplicates or excluded: {}",
        r.accepted.len(),
        r.duplicates
    );
    if enumerated {
        println!(
            "Distinct certified complete graph classes accepted: {}",
            data.distinct_complete_graphs()
        );
        if novelty {
            println!(
                "Novel classes relative to the reference: {}",
                data.distinct_complete_graphs()
            );
        }
        println!("Unresolved complete graphs: {}", r.incomplete_graphs);
    }
    if r.below_complete_minimum > 0 {
        println!("Below complete threshold: {}", r.below_complete_minimum);
    }
    if r.storage_limit {
        println!("Result storage limit reached.");
    }
    if r.verification_failures > 0 {
        println!("Verification failures: {}", r.verification_failures);
    }
    let certs = if enumerated {
        &r.complete_graphs
    } else {
        &r.accepted
    };
    let mut counts = BTreeMap::new();
    let mut largest = None;
    for c in certs {
        let (points, poly) = match c {
            Certificate::CompleteGraph {
                points, polynomial, ..
            }
            | Certificate::InvariantSet {
                points, polynomial, ..
            }
            | Certificate::SearchWitness {
                points, polynomial, ..
            } => (points, polynomial),
            _ => continue,
        };
        let n = points.len() + 1;
        *counts.entry(n).or_insert(0usize) += 1;
        if largest.is_none_or(|(old, _)| n > old) {
            largest = Some((n, poly));
        }
    }
    if let Some((n, poly)) = largest {
        let scope = if enumerated {
            "complete graphs"
        } else {
            "invariant subsets (lower bounds)"
        };
        let unit = if data.graph_uniqueness() {
            "graph classes"
        } else {
            "polynomials"
        };
        println!("Projective points in {scope}, including infinity (points → {unit}):");
        for (size, count) in counts {
            println!("  {size} → {count}");
        }
        println!(
            "Largest example: {} ({n} projective points in the certified set)",
            Polynomial::new(poly.clone())
        );
    }
}

fn resource_reason(reason: &str) -> Option<&str> {
    if reason.starts_with("certified grid has ") {
        Some("enumeration grid limit")
    } else if matches!(
        reason,
        "grid bound overflow"
            | "grid size overflow"
            | "escape radius exceeds i64"
            | "denominator modulus exceeds i64"
    ) {
        Some(reason)
    } else {
        None
    }
}
fn scan_grid(o: &BTreeMap<String, String>, bytes: usize) -> Result<Vec<Q>> {
    let mut values = BTreeSet::new();
    match (o.get("grid"), o.get("height")) {
        (Some(s), None) => {
            require(
                s.split(',').count() <= bytes / 256,
                "grid exceeds memory allowance",
            )?;
            values.extend(parse::list(s)?);
        }
        (None, Some(_)) => {
            let h = number(o, "height", 0usize)?;
            require(
                h > 0 && h.checked_mul(h).is_some_and(|v| v <= bytes / 512),
                "height must be positive and fit the grid memory allowance",
            )?;
            for q in 1..=h as i64 {
                for p in -(h as i64)..=h as i64 {
                    values.insert(Q::new(p.into(), q.into()));
                }
            }
        }
        _ => return Err("supply either --grid or --height".into()),
    }
    values.remove(&0.into());
    values.remove(&1.into());
    Ok(values.into_iter().collect())
}
