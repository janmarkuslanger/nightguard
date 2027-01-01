mod config;
mod job;
mod registry;
mod scheduler;

use registry::Registry;
use scheduler::{Change, Entry, Error, Scheduler};
use std::{
    thread::sleep,
    time::{Duration, Instant},
};

fn report(change: &Change) {
    match &change.result {
        Ok(()) => println!("{}: OK", change.name),
        Err(error) => {
            let reason = error.to_string().replace('\n', " ");
            println!("{}: FAILED {reason}", change.name);
        }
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

fn run_loop(mut scheduler: Scheduler) {
    while let Some(due) = scheduler.next_due() {
        sleep(due.saturating_duration_since(Instant::now()));

        if let Some(change) = scheduler.run_next(Instant::now()) {
            report(&change);
        }
    }
}

fn run() -> Result<(), Error> {
    let path = std::env::args()
        .nth(1)
        .ok_or("usage: rounds <config.toml>")?;

    let mut registry = Registry::default();
    #[cfg(feature = "uptime-check")]
    registry.register("uptime-check", Box::new(job::uptime_check::build));
    #[cfg(feature = "disk-check")]
    registry.register("disk-check", Box::new(job::disk_check::build));

    let entries = load(&path, &registry)?;
    run_loop(Scheduler::new(entries, Instant::now()));

    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}
