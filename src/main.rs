mod config;
mod job;
mod scheduler;

use scheduler::{Change, Context, Entry, Error, Job, Scheduler};
use std::{
    thread::sleep,
    time::{Duration, Instant},
};

// Temporary: replaced by config and real job types.
struct FileExists {
    path: String,
}

impl Job for FileExists {
    fn run(&self, _ctx: &Context) -> Result<(), Error> {
        std::fs::metadata(&self.path)?;
        Ok(())
    }
}

fn report(change: &Change) {
    match &change.result {
        Ok(()) => println!("{}: OK", change.name),
        Err(error) => println!("{}: FAILED {error}", change.name),
    }
}

fn main() {
    let entries = vec![Entry {
        name: "demo".to_string(),
        every: Duration::from_secs(2),
        timeout: Duration::from_secs(1),
        job: Box::new(FileExists {
            path: "/tmp/rounds-demo".to_string(),
        }),
    }];
    let mut scheduler = Scheduler::new(entries, Instant::now());

    while let Some(due) = scheduler.next_due() {
        sleep(due.saturating_duration_since(Instant::now()));

        if let Some(change) = scheduler.run_next(Instant::now()) {
            report(&change);
        }
    }
}
