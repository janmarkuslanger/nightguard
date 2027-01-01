use std::{collections::HashSet, num::NonZeroU64};

use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(rename = "job")]
    pub jobs: Vec<JobConfig>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobConfig {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub every: NonZeroU64,
    pub timeout: NonZeroU64,
    pub with: toml::Table,
}

pub fn parse(text: &str) -> Result<Config, Box<dyn std::error::Error + Send + Sync>> {
    let config = toml::from_str(text)?;
    validate(&config)?;
    Ok(config)
}

fn validate(config: &Config) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if config.jobs.is_empty() {
        return Err("config has no jobs".into());
    }

    let mut names = HashSet::new();

    for job in &config.jobs {
        if job.name.is_empty() {
            return Err("job name is empty".into());
        }

        if !names.insert(&job.name) {
            return Err(format!("job {:?}: name is used twice", job.name).into());
        }

        if job.timeout > job.every {
            return Err(format!(
                "job {:?}: timeout ({}) is bigger than every ({})",
                job.name, job.timeout, job.every
            )
            .into());
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = r#"
        [[job]]
        name = "disk-root"
        type = "disk"
        every = 600
        timeout = 5
        with = { path = "/", max_percent = 85 }
    "#;

    #[test]
    fn parse_reads_a_job() {
        let config = parse(VALID).unwrap();
        let job = &config.jobs[0];

        assert_eq!(config.jobs.len(), 1);
        assert_eq!(job.name, "disk-root");
        assert_eq!(job.kind, "disk");
        assert_eq!(job.every.get(), 600);
        assert_eq!(job.timeout.get(), 5);
        assert_eq!(job.with["path"].as_str(), Some("/"));
    }

    #[test]
    fn parse_rejects_a_typo() {
        let text = VALID.replace("every", "evry");

        let error = parse(&text).unwrap_err().to_string();

        assert!(error.contains("unknown field `evry`"));
    }

    #[test]
    fn parse_rejects_zero_seconds() {
        let text = VALID.replace("every = 600", "every = 0");

        let error = parse(&text).unwrap_err().to_string();

        assert!(error.contains("nonzero"));
    }
}
