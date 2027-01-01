use crate::scheduler::{Context, Error, Job};
use rustix::fs::statvfs;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiskCheck {
    pub path: String,
    pub max_percent: u16,
}

fn used_percent(blocks: u64, free: u64, available: u64) -> Option<u64> {
    let used = blocks - free;
    let usable = used + available;

    if usable == 0 {
        return None;
    }

    Some((used * 100).div_ceil(usable))
}

impl Job for DiskCheck {
    fn run(&self, _ctx: &Context) -> Result<(), Error> {
        let stats = statvfs(&self.path)?;
        let percent = used_percent(stats.f_blocks, stats.f_bfree, stats.f_bavail)
            .ok_or("file system has no usable blocks")?;

        if percent >= self.max_percent.into() {
            return Err(format!(
                "disk space is critical {} is used on path {}",
                percent, self.path
            )
            .into());
        }

        Ok(())
    }
}

fn parse(with: toml::Table) -> Result<DiskCheck, Error> {
    let check: DiskCheck = with.try_into()?;

    if !(1..=99).contains(&check.max_percent) {
        return Err("percent must be between 1 and 99".into());
    }

    Ok(check)
}

pub fn build(with: toml::Table) -> Result<Box<dyn Job>, Error> {
    Ok(Box::new(parse(with)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn used_percent_matches_df() {
        assert_eq!(used_percent(1000, 300, 250), Some(74));
        assert_eq!(used_percent(120_699_413, 13_585_907, 13_585_907), Some(89));
    }

    #[test]
    fn used_percent_needs_usable_blocks() {
        assert_eq!(used_percent(0, 0, 0), None);
    }
}
