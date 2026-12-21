use crate::{Result, arithmetic::Q, polynomial::Polynomial};
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Serialize)]
pub struct Example {
    pub name: String,
    pub degree: usize,
    pub polynomial: Vec<Q>,
    pub finite_points: Option<usize>,
    pub period: Option<usize>,
    pub tail: Option<usize>,
    pub complete: bool,
    pub provenance: String,
}

fn coeffs(v: &Value) -> Result<Vec<Q>> {
    v.as_array()
        .ok_or("catalogue coefficients are not an array")?
        .iter()
        .map(|x| {
            x.as_str()
                .ok_or("catalogue coefficient is not a string")?
                .parse()
        })
        .collect()
}
pub fn catalogue() -> Result<Vec<Example>> {
    let manuscript: Value =
        serde_json::from_str(include_str!("../data/manuscript.json")).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for row in manuscript["certificates"]
        .as_array()
        .ok_or("missing manuscript certificates")?
    {
        let degree = row["degree"].as_u64().ok_or("missing degree")? as usize;
        let metric = row["metric"].as_str().ok_or("missing metric")?;
        out.push(Example {
            name: format!("manuscript-{metric}-d{degree}"),
            degree,
            polynomial: coeffs(&row["coefficients"])?,
            finite_points: if metric == "points" {
                row["finite_points"].as_array().map(Vec::len)
            } else {
                None
            },
            period: if metric == "period" {
                row["length"].as_u64().map(|x| x as usize)
            } else {
                None
            },
            tail: if metric == "tail" {
                row["length"].as_u64().map(|x| x as usize)
            } else {
                None
            },
            complete: metric == "points",
            provenance: "v1.0.0 manuscript certificate catalogue; exact certificate".into(),
        });
    }
    let extensions: Value =
        serde_json::from_str(include_str!("../data/extensions.json")).map_err(|e| e.to_string())?;
    for (row_index, row) in extensions["witnesses"]
        .as_array()
        .ok_or("missing extension witnesses")?
        .iter()
        .enumerate()
    {
        let degree = row["degree"].as_u64().ok_or("extension missing degree")? as usize;
        let graph = row["finite_points"].as_array().map(Vec::len);
        let orbit = row["orbit"].as_array().map(Vec::len);
        let profile = row["profile_of"].as_str().unwrap_or("example");
        out.push(Example {
            name: format!("extension-{profile}-d{degree}-{}", row_index + 1),
            degree,
            polynomial: coeffs(&row["coefficients"])?,
            finite_points: graph,
            period: if profile == "cycle" { orbit } else { None },
            tail: if profile == "tail" {
                row["length"].as_u64().map(|x| x as usize).or(orbit)
            } else {
                None
            },
            complete: graph.is_some(),
            provenance: "post-publication extension certificate".into(),
        });
    }
    Ok(out)
}
pub fn polynomial(e: &Example) -> Polynomial {
    Polynomial::new(e.polynomial.clone())
}
