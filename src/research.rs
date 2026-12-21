//! Append-only runs. Rebuild the evidence index by exact polynomial on read.
use crate::{
    Result,
    arithmetic::Q,
    certificate::Certificate,
    discovery::{Run, complete, invariant},
    polynomial::Polynomial,
    require,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{File, OpenOptions},
    io::{BufRead, BufReader, Write},
    path::Path,
};
pub fn append(path: &Path, run: &Run) -> Result<()> {
    let mut data = serde_json::to_vec(run).map_err(|e| e.to_string())?;
    data.push(b'\n');
    if path.exists() {
        read(path)?;
        use std::io::{Read, Seek, SeekFrom};
        let mut previous = File::open(path).map_err(|e| e.to_string())?;
        if previous.metadata().map_err(|e| e.to_string())?.len() > 0 {
            previous
                .seek(SeekFrom::End(-1))
                .map_err(|e| e.to_string())?;
            let mut last = [0u8];
            previous.read_exact(&mut last).map_err(|e| e.to_string())?;
            require(
                last[0] == b'\n',
                "ledger missing final newline, check for a truncated record",
            )?;
        }
    }
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    f.write_all(&data)
        .and_then(|_| f.sync_data())
        .map_err(|e| e.to_string())
}
pub fn read(path: &Path) -> Result<Vec<Run>> {
    let f = File::open(path).map_err(|e| e.to_string())?;
    let mut runs = vec![];
    for line in BufReader::new(f).lines() {
        let r: Run =
            serde_json::from_str(&line.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        runs.push(r)
    }
    Ok(runs)
}
pub fn merge(certs: impl IntoIterator<Item = Certificate>) -> Result<Vec<Certificate>> {
    let mut maps = BTreeMap::<Vec<Q>, (BTreeSet<Q>, Option<Certificate>)>::new();
    for cert in certs {
        cert.verify()?;
        let (p, pts) = match &cert {
            Certificate::InvariantSet {
                polynomial, points, ..
            }
            | Certificate::CompleteGraph {
                polynomial, points, ..
            }
            | Certificate::Generated {
                polynomial, points, ..
            }
            | Certificate::SearchWitness {
                polynomial, points, ..
            }
            | Certificate::OrderedOrbit {
                polynomial,
                points,
                cycle: true,
            } => (polynomial, points),
            _ => return Err("expected closed dynamical witness".into()),
        };
        let f = Polynomial::new(p.clone());
        require(f.degree() >= 2, "need degree at least two")?;
        let (set, full) = maps.entry(f.coefficients().to_vec()).or_default();
        set.extend(pts.iter().cloned());
        if matches!(cert, Certificate::CompleteGraph { .. }) {
            *full = Some(cert);
        }
    }
    Ok(maps
        .into_iter()
        .map(|(p, (set, full))| {
            full.unwrap_or_else(|| invariant(&Polynomial::new(p), set.into_iter().collect()))
        })
        .collect())
}
pub fn retry(certs: Vec<Certificate>, limit: usize) -> Run {
    let start = std::time::Instant::now();
    let mut run = Run {
        settings: json!({"action":"retry","grid_limit":limit}),
        stopped: "retry finished".into(),
        ..Default::default()
    };
    for cert in certs {
        let Certificate::InvariantSet {
            ref polynomial,
            ref points,
            ..
        } = cert
        else {
            continue;
        };
        let seed_projective = points.len() + 1;
        run.examined += 1;
        let (certificate, unresolved) = match complete(&Polynomial::new(polynomial.clone()), limit)
        {
            Ok(full) => (full, None),
            Err(e) => {
                run.unresolved += 1;
                (cert, Some(e))
            }
        };
        run.best_lower_bound = run.best_lower_bound.max(Some(seed_projective));
        if let Certificate::CompleteGraph { points, .. } = &certificate {
            run.best_complete = run.best_complete.max(Some(points.len() + 1));
            run.matched += 1;
        }
        run.findings.push(crate::discovery::Finding {
            origin: Value::String("retry".into()),
            seed_projective,
            meets_objective: unresolved.is_none(),
            certificate,
            unresolved,
        });
    }
    run.elapsed_ms = start.elapsed().as_millis();
    run
}

/// Local maxima only. Never interpret a ledger as a global upper bound.
pub fn records(certs: &[Certificate]) -> Value {
    let mut maxima = BTreeMap::new();
    for cert in certs {
        let (scope, p, pts) = match cert {
            Certificate::CompleteGraph {
                polynomial, points, ..
            } => ("complete", polynomial, points),
            Certificate::InvariantSet {
                polynomial, points, ..
            } => ("invariant_subset", polynomial, points),
            _ => continue,
        };
        let degree = Polynomial::new(p.clone()).degree();
        let e = maxima.entry((degree, scope)).or_insert((0, p));
        if pts.len() + 1 > e.0 {
            *e = (pts.len() + 1, p);
        }
    }
    json!(maxima.into_iter().map(|((degree,scope),(projective,coefficients))|json!({"degree":degree,"scope":scope,"local_projective_maximum":projective,"coefficients":coefficients})).collect::<Vec<_>>())
}
