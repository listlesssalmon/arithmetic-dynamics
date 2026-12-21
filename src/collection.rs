//! One result sink shared by all assignment workers in a search.
use crate::{
    Result, arithmetic::Q, certificate::Certificate, graph, polynomial::Polynomial, require,
    signature,
};
use serde::Serialize;
use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex},
};
pub type Shared = Arc<Mutex<Collection>>;
#[derive(Default, Serialize)]
pub struct Results {
    pub below_complete_minimum: usize,
    pub qualifying: usize,
    pub duplicates: usize,
    pub verification_failures: usize,
    pub incomplete_graphs: usize,
    #[serde(skip_serializing_if = "is_zero")]
    pub larger_graphs: usize,
    pub accepted: Vec<Certificate>,
    pub unresolved: Vec<(Certificate, String)>,
    pub complete_graphs: Vec<Certificate>,
    pub storage_limit: bool,
}
fn is_zero(n: &usize) -> bool {
    *n == 0
}
pub struct Collection {
    pub results: Results,
    pub minimum_complete: Option<usize>,
    count: usize,
    mode: String,
    cap: usize,
    excluded: BTreeSet<String>,
    seen: BTreeSet<Vec<Q>>,
    graphs: BTreeSet<String>,
    representatives: Vec<Polynomial>,
    novelty: bool,
    remaining: usize,
}
impl Collection {
    pub fn new(
        count: usize,
        mode: &str,
        cap: usize,
        excluded: BTreeSet<String>,
        novelty: bool,
        bytes: usize,
    ) -> Result<Shared> {
        require(
            count > 0 && matches!(mode, "polynomial" | "graph" | "conjugacy"),
            "positive --count and --unique polynomial|graph|conjugacy required",
        )?;
        Ok(Arc::new(Mutex::new(Self {
            results: Results::default(),
            minimum_complete: None,
            count,
            mode: mode.into(),
            cap,
            excluded,
            seen: Default::default(),
            graphs: Default::default(),
            representatives: vec![],
            novelty,
            remaining: bytes,
        })))
    }
    pub fn graph_uniqueness(&self) -> bool {
        self.mode == "graph"
    }
    pub fn distinct_complete_graphs(&self) -> usize {
        self.graphs.len()
    }
    pub fn visit(
        &mut self,
        f: Polynomial,
        path: &[Q],
        tail: bool,
        strategy: &str,
        parameters: serde_json::Value,
    ) -> bool {
        self.consider(f, None, |f| Certificate::SearchWitness {
            polynomial: f.coefficients().to_vec(),
            degree: f.degree(),
            points: path.to_vec(),
            tail,
            strategy: strategy.into(),
            parameters,
            complete_graph: false,
        })
    }
    pub fn invariant(&mut self, f: Polynomial, points: Vec<Q>) -> bool {
        self.with_size(f, points, None)
    }
    /// A closed subset of the enumerated finite graph is the complete graph
    /// exactly when their cardinalities coincide.
    pub fn exact_portrait(&mut self, f: Polynomial, points: Vec<Q>) -> bool {
        let size = points.len();
        self.with_size(f, points, Some(size))
    }
    fn with_size(&mut self, f: Polynomial, points: Vec<Q>, size: Option<usize>) -> bool {
        self.consider(f, size, |f| Certificate::InvariantSet {
            polynomial: f.coefficients().to_vec(),
            successors: points.iter().map(|x| f.eval(x)).collect(),
            points,
        })
    }
    fn consider(
        &mut self,
        f: Polynomial,
        target_size: Option<usize>,
        build: impl FnOnce(&Polynomial) -> Certificate,
    ) -> bool {
        if self.results.accepted.len() >= self.count || self.results.storage_limit {
            return true;
        }
        self.results.qualifying += 1;
        if self.seen.contains(f.coefficients()) {
            self.results.duplicates += 1;
            return false;
        }
        let cert = build(&f);
        let charge = serde_json::to_vec(&cert).unwrap().len() * 16 + 4096;
        if charge > self.remaining {
            self.results.storage_limit = true;
            return true;
        }
        self.remaining -= charge;
        self.seen.insert(f.coefficients().to_vec());
        if cert.verify().is_err() {
            self.results.verification_failures += 1;
            return false;
        }
        if self.mode == "conjugacy"
            && self
                .representatives
                .iter()
                .any(|p| matches!(p.affine_conjugacy(&f), Ok(Some(_))))
        {
            self.results.duplicates += 1;
            return false;
        }
        if self.mode == "graph"
            || self.novelty
            || target_size.is_some()
            || self.minimum_complete.is_some()
        {
            match graph::enumerate(&f, self.cap) {
                Ok(g) => {
                    if self
                        .minimum_complete
                        .is_some_and(|n| g.points.len() + 1 < n)
                    {
                        self.results.below_complete_minimum += 1;
                        return false;
                    }
                    if target_size.is_some_and(|n| g.points.len() != n) {
                        self.results.larger_graphs += 1;
                        return false;
                    }
                    let key = signature::projective(&g.points, &g.successors, false, true)
                        .expect("enumerated graph");
                    if self.excluded.contains(&key)
                        || (self.mode == "graph" && self.graphs.contains(&key))
                    {
                        self.results.duplicates += 1;
                        return false;
                    }
                    let complete = Certificate::CompleteGraph {
                        polynomial: f.coefficients().to_vec(),
                        points: g.points,
                        successors: g.successors,
                        grid_limit: self.cap,
                        radius: None,
                        growth: None,
                    };
                    let bytes = serde_json::to_vec(&complete).unwrap().len() * 16 + key.len();
                    if bytes > self.remaining {
                        self.results.storage_limit = true;
                        return true;
                    }
                    self.remaining -= bytes;
                    self.graphs.insert(key);
                    self.results.complete_graphs.push(complete);
                }
                Err(e) => {
                    self.results.incomplete_graphs += 1;
                    self.results.unresolved.push((cert, e));
                    return false;
                }
            }
        }
        if self.mode == "conjugacy" {
            self.representatives.push(f)
        }
        self.results.accepted.push(cert);
        self.results.accepted.len() >= self.count
    }
}
