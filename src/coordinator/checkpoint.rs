use super::{Config, State, plan::Task, read_json, validate_config, waves, write_json};
use crate::{
    fingerprint::fingerprint,
    math::{Result, require},
};
use serde::{Deserialize, Serialize};
use std::path::Path;

const SCHEMA: u32 = 2;
pub const BUILD_ID: &str = env!("SEARCH_BUILD_ID");

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    schema: u32,
    software: String,
    build: String,
    config: Config,
    state: State,
    checksum: String,
}

fn checksum(config: &Config, state: &State) -> Result<String> {
    let payload = serde_json::to_vec(&(SCHEMA, env!("CARGO_PKG_VERSION"), BUILD_ID, config, state))
        .map_err(|e| e.to_string())?;
    Ok(format!("{:016x}", fingerprint(&payload)))
}

pub fn save(directory: &Path, config: &Config, state: &State) -> Result<()> {
    write_json(
        &directory.join("checkpoint.json"),
        &Checkpoint {
            schema: SCHEMA,
            software: env!("CARGO_PKG_VERSION").into(),
            build: BUILD_ID.into(),
            config: config.clone(),
            state: state.clone(),
            checksum: checksum(config, state)?,
        },
    )
}

pub fn load(directory: &Path) -> Result<(Config, State)> {
    let path = directory.join("checkpoint.json");
    let format: serde_json::Value = read_json(&path)?;
    require(
        format["schema"] == SCHEMA,
        "unsupported checkpoint schema; start a fresh search",
    )?;
    let saved: Checkpoint =
        serde_json::from_value(format).map_err(|e| format!("invalid checkpoint: {e}"))?;
    require(
        saved.software == env!("CARGO_PKG_VERSION") && saved.build == BUILD_ID,
        "checkpoint software, build profile, engines or retained inputs differ; start a fresh search",
    )?;
    validate_config(&saved.config)?;
    let tasks = waves(&saved.config)?;
    let task_for = |id: &str| tasks.iter().flatten().find(|task| task.id == id);
    for id in &saved.state.completed {
        require(
            task_for(id).is_some(),
            format!("unknown completed checkpoint task {id}"),
        )?;
    }
    for id in &saved.state.non_exhaustive {
        require(
            task_for(id).is_some(),
            format!("unknown bounded checkpoint task {id}"),
        )?;
    }
    for (id, &cursor) in &saved.state.cursors {
        let task = task_for(id).ok_or_else(|| format!("unknown checkpoint cursor task {id}"))?;
        require(
            task.resumable()
                && (1..task.quota).contains(&cursor)
                && !saved.state.completed.contains(id),
            format!(
                "invalid checkpoint cursor {cursor} for {id} (quota {})",
                task.quota
            ),
        )?;
    }
    if let Some(best) = &saved.state.best {
        // --continue can add jobs or change their order. Admit an incumbent
        // from the base plan only if its entire recipe is still canonical.
        let belongs = |plan: &[Vec<Task>]| plan.iter().flatten().any(|task| task == &best.task);
        let mut base = saved.config.clone();
        base.keep_going = false;
        require(
            belongs(&tasks) || (saved.config.keep_going && belongs(&waves(&base)?)),
            "checkpoint incumbent task or input provenance differs from the current search recipes",
        )?;
        require(
            best.reproduction_level
                .is_none_or(|level| level == best.task.level),
            "checkpoint incumbent reproduction level differs from its search recipe",
        )?;
    }
    require(
        saved.checksum == checksum(&saved.config, &saved.state)?,
        "checkpoint checksum mismatch; start a fresh search",
    )?;
    Ok((saved.config, saved.state))
}
