use crate::{Result, arithmetic::Q, graph, polynomial::Polynomial, require, signature};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::{BufRead, ErrorKind, Write},
};

pub struct Batch {
    pub limit: usize,
    pub minimum: usize,
    pub graphs: bool,
    pub fail_fast: bool,
    pub known: Option<BTreeSet<(usize, String)>>,
}
impl Batch {
    pub fn evaluate(&self, input: &Value) -> Result<Value> {
        let raw = input
            .get("coefficients")
            .or_else(|| input.get("polynomial"))
            .and_then(Value::as_array)
            .ok_or("expected coefficients array")?;
        require(!raw.is_empty(), "empty coefficient vector")?;
        let coefficients = raw
            .iter()
            .map(|v| match v {
                Value::String(s) => s.parse::<Q>(),
                Value::Number(n) if n.is_i64() || n.is_u64() => n.to_string().parse(),
                _ => Err("use exact rational strings or integer literals".into()),
            })
            .collect::<Result<Vec<_>>>()?;
        let f = Polynomial::new(coefficients);
        require(f.degree() >= 2, "degree below two is unsupported")?;
        let g = graph::enumerate(&f, self.limit)?;
        let key = signature::projective(&g.points, &g.successors, false, true)?;
        let mut cycles: Vec<_> = g.components.iter().map(|c| c.cycle.len()).collect();
        cycles.push(1);
        cycles.sort();
        let count = g.points.len() + 1;
        let mut out = json!({"status":"complete","complete":true,"verified":true,"degree":f.degree(),"coefficients":f.coefficients(),"finite_count":count-1,"projective_count":count,"meets_minimum":count>=self.minimum,"signature":key,"cycle_lengths":cycles,"components":cycles.len(),"maximum_tail":g.max_tail});
        if let Some(keys) = &self.known {
            out["novel"] = json!(!keys.contains(&(f.degree(), key)));
        }
        if self.graphs && count >= self.minimum {
            out["certificate"] =
                serde_json::to_value(crate::certificate::Certificate::CompleteGraph {
                    polynomial: f.coefficients().to_vec(),
                    points: g.points,
                    successors: g.successors,
                    grid_limit: g.grid_size,
                    radius: None,
                    growth: None,
                })
                .map_err(|e| e.to_string())?;
        }
        Ok(out)
    }
    pub fn stream(&self, reader: impl BufRead, mut writer: impl Write) -> Result<()> {
        for (i, line) in reader.lines().enumerate() {
            let line = line.map_err(|e| e.to_string())?;
            let parsed = serde_json::from_str::<Value>(&line).map_err(|e| e.to_string());
            let mut out = match parsed
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|v| self.evaluate(v))
            {
                Ok(v) => v,
                Err(e) => json!({"status":"error","complete":false,"error":e}),
            };
            out["line"] = json!(i + 1);
            if let Ok(v) = parsed {
                for k in ["id", "metadata"] {
                    if let Some(field) = v.get(k) {
                        out[k] = field.clone();
                    }
                }
            }
            if let Err(e) = writeln!(writer, "{out}").and_then(|_| writer.flush()) {
                if e.kind() == ErrorKind::BrokenPipe {
                    return Ok(());
                }
                return Err(e.to_string());
            }
            if self.fail_fast && out["status"] == "error" {
                return Err(format!("candidate {} failed", i + 1));
            }
        }
        Ok(())
    }
}
