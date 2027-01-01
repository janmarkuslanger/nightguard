mod config;
mod job;
mod registry;
mod scheduler;

use registry::Registry;
use scheduler::{Change, Context, Entry, Error, Job, Scheduler};
use serde::Deserialize;
use std::{
    thread::sleep,
    time::{Duration, Instant},
};

// Temporary: replaced by real job types.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileExists {
    path: String,
}

impl Job for FileExists {
    fn run(&self, _ctx: &Context) -> Result<(), Error> {
        std::fs::metadata(&self.path)?;
        Ok(())
    }
}

fn build_file_exists(with: toml::Table) -> Result<Box<dyn Job>, Error> {
    let job: FileExists = with.try_into()?;
    Ok(Box::new(job))
}

fn report(change: &Change) {
    match &change.result {
        Ok(()) => println!("{}: OK", change.name),
        Err(error) => println!("{}: FAILED {error}", change.name),
    }
}

fn load(path: &str, registry: &Registry) -> Result<Vec<Entry>, Error> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let config = config::parse(&text)?;
    let mut entries = Vec::new();

    for job in config.jobs {
        let built = registry
            .build(&job.kind, job.with)
            .map_err(|error| format!("job {:?}: {error}", job.name))?;

        entries.push(Entry {
            name: job.name,
            every: Duration::from_secs(job.every.get()),
            timeout: Duration::from_secs(job.timeout.get()),
            job: built,
        });
    }

    Ok(entries)
}

fn run() -> Result<(), Error> {
    let path = std::env::args()
        .nth(1)
        .ok_or("usage: rounds <config.toml>")?;

    let mut registry = Registry::default();
    registry.register("file", Box::new(build_file_exists));

    let entries = load(&path, &registry)?;
    let mut scheduler = Scheduler::new(entries, Instant::now());

    while let Some(due) = scheduler.next_due() {
        sleep(due.saturating_duration_since(Instant::now()));

        if let Some(change) = scheduler.run_next(Instant::now()) {
            report(&change);
        }
    }

    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}
