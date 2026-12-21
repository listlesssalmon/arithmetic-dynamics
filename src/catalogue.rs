//! Local verified projective graph representatives over Q.
use crate::{
    Result, arithmetic::Q, certificate::Certificate, graph, polynomial::Polynomial, require,
    signature,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, io::Write, path::Path};
#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub degree: usize,
    pub field: String,
    pub signature: String,
    pub projective_count: usize,
    pub cycle_lengths: Vec<usize>,
    pub maximum_tail: usize,
    pub verified: bool,
    pub provenance: String,
    pub certificate: Certificate,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub sources: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternatives: Vec<Representative>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Representative {
    pub certificate: Certificate,
    pub sources: BTreeSet<String>,
}
#[derive(Serialize, Deserialize)]
pub struct Catalogue {
    pub format: String,
    pub entries: Vec<Entry>,
}
impl Default for Catalogue {
    fn default() -> Self {
        Self {
            format: "adyn-catalogue-1".into(),
            entries: vec![],
        }
    }
}
pub fn polynomial(c: &Certificate) -> Result<&[Q]> {
    match c {
        Certificate::CompleteGraph { polynomial, .. }
        | Certificate::InvariantSet { polynomial, .. }
        | Certificate::Generated { polynomial, .. }
        | Certificate::SearchWitness { polynomial, .. }
        | Certificate::OrderedOrbit { polynomial, .. } => Ok(polynomial),
        _ => Err("certificate has no dynamical graph".into()),
    }
}
pub fn entry(c: &Certificate, source: &str, limit: usize) -> Result<Entry> {
    let p = Polynomial::new(polynomial(c)?.to_vec());
    let (radius, growth) = if let Certificate::CompleteGraph { radius, growth, .. } = c {
        require(
            radius.is_some() == growth.is_some(),
            "missing growth or radius",
        )?;
        (*radius, growth.clone())
    } else {
        c.verify()?;
        (None, None)
    };
    let g = graph::enumerate_with_radius(&p, limit, radius.zip(growth.clone()))?;
    if let Certificate::CompleteGraph {
        points, successors, ..
    } = c
    {
        require(
            *points == g.points && *successors == g.successors,
            "false complete graph",
        )?
    }
    let mut cycles: Vec<_> = g.components.iter().map(|c| c.cycle.len()).collect();
    cycles.push(1);
    cycles.sort();
    Ok(Entry {
        alternatives: vec![],
        sources: BTreeSet::new(),
        degree: p.degree(),
        field: "Q".into(),
        signature: signature::projective(&g.points, &g.successors, false, true)?,
        projective_count: g.points.len() + 1,
        cycle_lengths: cycles,
        maximum_tail: g.max_tail,
        verified: true,
        provenance: source.into(),
        certificate: Certificate::CompleteGraph {
            polynomial: p.coefficients().to_vec(),
            points: g.points,
            successors: g.successors,
            grid_limit: g.grid_size,
            radius,
            growth,
        },
    })
}
impl Catalogue {
    pub fn load(path: &Path, limit: usize) -> Result<Self> {
        let v: Self = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        require(
            matches!(v.format.as_str(), "adyn-catalogue-1" | "adyn-catalogue-2"),
            "unknown catalogue format",
        )?;
        let mut keys = BTreeSet::new();
        for e in &v.entries {
            let mut truth = entry(&e.certificate, &e.provenance, limit)?;
            require(
                v.format == "adyn-catalogue-2"
                    || (e.sources.is_empty() && e.alternatives.is_empty()),
                "multiplicities require version 2",
            )?;
            truth.sources = e.sources.clone();
            let mut seen = BTreeSet::from([polynomial(&e.certificate)?]);
            for a in &e.alternatives {
                let verified = entry(&a.certificate, "", limit)?;
                require(
                    verified.signature == e.signature
                        && verified.degree == e.degree
                        && seen.insert(polynomial(&a.certificate)?)
                        && !a.sources.is_empty()
                        && serde_json::to_value(&verified.certificate).unwrap()
                            == serde_json::to_value(&a.certificate).unwrap(),
                    "inconsistent representative",
                )?;
            }
            truth.alternatives = e.alternatives.clone();
            require(
                serde_json::to_value(e).unwrap() == serde_json::to_value(truth).unwrap(),
                "catalogue metadata differs from verified graph",
            )?;
            require(
                keys.insert((e.degree, &e.signature)),
                "duplicate catalogue key",
            )?;
        }
        Ok(v)
    }
    pub fn keys(&self) -> BTreeSet<(usize, String)> {
        self.entries
            .iter()
            .map(|e| (e.degree, e.signature.clone()))
            .collect()
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        let temp = path.with_extension(format!("adyn-{}.tmp", std::process::id()));
        let mut f = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        serde_json::to_writer_pretty(&mut f, self).map_err(|e| e.to_string())?;
        f.flush()
            .and_then(|_| f.sync_all())
            .and_then(|_| fs::rename(temp, path))
            .map_err(|e| e.to_string())
    }
}
pub fn certificates(path: &Path) -> Result<Vec<Certificate>> {
    if path.extension().is_some_and(|ext| ext == "jsonl") {
        use std::io::BufRead;
        let file = fs::File::open(path).map_err(|e| e.to_string())?;
        let mut certs = vec![];
        for (i, line) in std::io::BufReader::new(file).lines().enumerate() {
            let row: serde_json::Value = serde_json::from_str(&line.map_err(|e| e.to_string())?)
                .map_err(|e| format!("line {}: {e}", i + 1))?;
            if row["meets_minimum"] == false && row["complete"] == true {
                continue;
            }
            certs.push(
                serde_json::from_value(row["certificate"].clone())
                    .map_err(|e| format!("line {} needs a certificate: {e}", i + 1))?,
            );
        }
        return Ok(certs);
    }
    let value: serde_json::Value =
        serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    if let Some(rows) = value
        .get("certificates")
        .or_else(|| value.get("witnesses"))
        .and_then(|x| x.as_array())
    {
        let mut graphs = Vec::new();
        for row in rows.iter().filter(|r| r["finite_points"].is_array()) {
            let polynomial: Vec<Q> =
                serde_json::from_value(row["coefficients"].clone()).map_err(|e| e.to_string())?;
            let f = Polynomial::new(polynomial.clone());
            let mut points: Vec<Q> =
                serde_json::from_value(row["finite_points"].clone()).map_err(|e| e.to_string())?;
            points.sort();
            require(
                row["degree"].as_u64() == Some(f.degree() as u64)
                    && row["count"].as_u64() == Some((points.len() + 1) as u64),
                "historical count or degree mismatch",
            )?;
            let successors = points.iter().map(|x| f.eval(x)).collect();
            let radius = row["radius"].as_i64();
            let growth = radius
                .map(|_| row["growth"].as_str().unwrap_or("2").parse())
                .transpose()?;
            graphs.push(Certificate::CompleteGraph {
                polynomial,
                points,
                successors,
                radius,
                growth,
                grid_limit: 1_000_000,
            });
        }
        require(!graphs.is_empty(), "no historical complete-graph rows")?;
        return Ok(graphs);
    }
    let value = if let Some(r) = value.get("results") {
        let full = r["complete_graphs"]
            .as_array()
            .ok_or("invalid search results")?;
        if full.is_empty() {
            r["accepted"].clone()
        } else {
            r["complete_graphs"].clone()
        }
    } else {
        value
    };
    if value.is_array() {
        serde_json::from_value(value)
    } else {
        serde_json::from_value(value).map(|c| vec![c])
    }
    .map_err(|e| e.to_string())
}

impl Entry {
    pub fn representatives(&self) -> impl Iterator<Item = &Certificate> {
        std::iter::once(&self.certificate).chain(self.alternatives.iter().map(|a| &a.certificate))
    }
    pub fn classes(&self) -> Result<Vec<Polynomial>> {
        let mut classes: Vec<Polynomial> = vec![];
        'outer: for cert in self.representatives() {
            let f = Polynomial::new(polynomial(cert)?.to_vec());
            for g in &classes {
                if g.affine_conjugacy(&f)?.is_some() {
                    continue 'outer;
                }
            }
            classes.push(f);
        }
        Ok(classes)
    }
    pub fn merge(&mut self, e: Entry) -> Result<&'static str> {
        let coeff = polynomial(&e.certificate)?;
        if polynomial(&self.certificate)? == coeff {
            return Ok(
                if self.provenance != e.provenance && self.sources.insert(e.provenance) {
                    "new_provenance"
                } else {
                    "duplicate"
                },
            );
        }
        for a in &mut self.alternatives {
            if polynomial(&a.certificate)? == coeff {
                return Ok(if a.sources.insert(e.provenance) {
                    "new_provenance"
                } else {
                    "duplicate"
                });
            }
        }
        let f = Polynomial::new(coeff.to_vec());
        let mut outcome = "new_class";
        for g in self.classes()? {
            if g.affine_conjugacy(&f)?.is_some() {
                outcome = "new_representative";
                break;
            }
        }
        self.alternatives.push(Representative {
            certificate: e.certificate,
            sources: BTreeSet::from([e.provenance]),
        });
        Ok(outcome)
    }
}
