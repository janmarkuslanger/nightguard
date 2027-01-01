# nightguard-scheduler

The scheduler behind [nightguard](../../README.md). It runs jobs at fixed intervals and returns a change when a job's result changes. It uses only `std`.

## What it does

- Keeps a queue of jobs and tells you when the next one is due.
- Runs one due job per call to `run_next`.
- Returns a `Change` on the first run of a job and whenever it switches between OK and failed.
- Catches panics in jobs and counts them as failed.
- Skips missed runs instead of catching up.

The caller passes in the time and does the waiting. The scheduler never sleeps and never reads the clock.

## Example

```rust
use scheduler::{Context, Entry, Error, Job, Scheduler};
use std::time::{Duration, Instant};

struct Hello;

impl Job for Hello {
    fn run(&self, _ctx: &Context) -> Result<(), Error> {
        println!("hello");
        Ok(())
    }
}

fn main() {
    let now = Instant::now();
    let entry = Entry {
        name: "hello".to_string(),
        every: Duration::from_secs(60),
        timeout: Duration::from_secs(5),
        job: Box::new(Hello),
    };
    let mut scheduler = Scheduler::new(vec![entry], now);

    // Every job is due immediately.
    let change = scheduler.run_next(now).unwrap();
    assert_eq!(change.name, "hello");
    assert!(change.result.is_ok());

    // The next run is due one interval later.
    assert_eq!(scheduler.next_due(), Some(now + Duration::from_secs(60)));
}
```

The example imports the crate as `scheduler`, like nightguard does:

```toml
[dependencies]
scheduler = { package = "nightguard-scheduler", path = "../scheduler" }
```

## What it does not do

- No config: you build the entries in code.
- No built-in jobs: you implement the `Job` trait.
- No threads yet: jobs run one after another on the calling thread, so a slow job delays the others.
- No enforced timeouts: `ctx.timeout` is passed to the job, which must respect it.
