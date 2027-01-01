use std::{
    cmp::Reverse,
    collections::BinaryHeap,
    panic::{AssertUnwindSafe, catch_unwind},
    time::{Duration, Instant},
};

pub type Error = Box<dyn std::error::Error + Send + Sync>;

pub struct Context {
    pub timeout: Duration,
}

pub trait Job: Send {
    fn run(&self, ctx: &Context) -> Result<(), Error>;
}

pub struct Entry {
    pub name: String,
    pub every: Duration,
    pub timeout: Duration,
    pub job: Box<dyn Job>,
}

struct Slot {
    entry: Entry,
    last_ok: Option<bool>,
}

pub struct Scheduler {
    slots: Vec<Slot>,
    queue: BinaryHeap<Reverse<(Instant, usize)>>,
}

pub struct Change {
    pub name: String,
    pub result: Result<(), Error>,
}

impl Scheduler {
    pub fn new(entries: Vec<Entry>, now: Instant) -> Self {
        let mut slots = Vec::new();
        let mut queue = BinaryHeap::new();

        for (index, entry) in entries.into_iter().enumerate() {
            slots.push(Slot {
                entry,
                last_ok: None,
            });
            queue.push(Reverse((now, index)));
        }

        Self { slots, queue }
    }

    pub fn next_due(&self) -> Option<Instant> {
        let Reverse((due, _)) = self.queue.peek()?;
        Some(*due)
    }

    pub fn run_next(&mut self, now: Instant) -> Option<Change> {
        if self.next_due()? > now {
            return None;
        }

        let Reverse((due, index)) = self.queue.pop()?;
        let slot = &mut self.slots[index];
        let entry = &slot.entry;

        let ctx = Context {
            timeout: entry.timeout,
        };

        let result = catch_unwind(AssertUnwindSafe(|| entry.job.run(&ctx)))
            .unwrap_or_else(|_| Err("job panicked".into()));

        let next = due + entry.every;
        let next = if next > now { next } else { now + entry.every };
        self.queue.push(Reverse((next, index)));

        let ok = result.is_ok();
        let changed = slot.last_ok != Some(ok);
        slot.last_ok = Some(ok);

        if !changed {
            return None;
        }

        Some(Change {
            name: entry.name.clone(),
            result,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeJob;

    impl Job for FakeJob {
        fn run(&self, _ctx: &Context) -> Result<(), Error> {
            Err("fake error".into())
        }
    }

    fn assert_send<T: Send + ?Sized>() {}

    #[test]
    fn job_meets_the_contract() {
        assert_send::<dyn Job>();
        assert_send::<Error>();

        let ctx = Context {
            timeout: Duration::from_secs(1),
        };
        let jobs: Vec<Box<dyn Job>> = vec![Box::new(FakeJob)];
        assert!(jobs[0].run(&ctx).is_err());
    }

    fn entry(name: &str) -> Entry {
        Entry {
            name: name.to_string(),
            every: Duration::from_secs(60),
            timeout: Duration::from_secs(1),
            job: Box::new(FakeJob),
        }
    }

    #[test]
    fn new_makes_every_job_due_immediately() {
        let now = Instant::now();
        let mut scheduler = Scheduler::new(vec![entry("a"), entry("b")], now);

        assert_eq!(scheduler.slots.len(), 2);
        assert_eq!(scheduler.slots[0].last_ok, None);
        assert_eq!(scheduler.queue.pop(), Some(Reverse((now, 0))));
        assert_eq!(scheduler.queue.pop(), Some(Reverse((now, 1))));
        assert_eq!(scheduler.queue.pop(), None);
    }

    #[test]
    fn next_due_is_the_earliest_time() {
        let now = Instant::now();
        let early = now + Duration::from_secs(10);
        let late = now + Duration::from_secs(30);

        let mut scheduler = Scheduler::new(vec![entry("a"), entry("b")], now);
        scheduler.queue.clear();
        scheduler.queue.push(Reverse((late, 0)));
        scheduler.queue.push(Reverse((early, 1)));

        assert_eq!(scheduler.next_due(), Some(early));
        assert_eq!(scheduler.next_due(), Some(early));
    }

    #[test]
    fn next_due_is_none_without_jobs() {
        let scheduler = Scheduler::new(vec![], Instant::now());

        assert_eq!(scheduler.next_due(), None);
    }

    #[test]
    fn run_next_runs_a_due_job_and_schedules_it_again() {
        let now = Instant::now();
        let mut scheduler = Scheduler::new(vec![entry("a")], now);

        let change = scheduler.run_next(now).unwrap();

        assert_eq!(change.name, "a");
        assert!(change.result.is_err());
        assert_eq!(scheduler.next_due(), Some(now + Duration::from_secs(60)));
    }

    #[test]
    fn run_next_does_nothing_before_a_job_is_due() {
        let now = Instant::now();
        let mut scheduler = Scheduler::new(vec![entry("a")], now);
        scheduler.run_next(now);

        let too_early = now + Duration::from_secs(59);

        assert!(scheduler.run_next(too_early).is_none());
        assert_eq!(scheduler.next_due(), Some(now + Duration::from_secs(60)));
    }

    #[test]
    fn run_next_does_not_drift_when_a_job_starts_late() {
        let now = Instant::now();
        let mut scheduler = Scheduler::new(vec![entry("a")], now);

        scheduler.run_next(now + Duration::from_secs(5));

        assert_eq!(scheduler.next_due(), Some(now + Duration::from_secs(60)));
    }

    #[test]
    fn run_next_skips_missed_runs() {
        let now = Instant::now();
        let mut scheduler = Scheduler::new(vec![entry("a")], now);

        let much_later = now + Duration::from_secs(600);
        scheduler.run_next(much_later);

        assert_eq!(
            scheduler.next_due(),
            Some(much_later + Duration::from_secs(60))
        );
    }

    #[test]
    fn run_next_reports_nothing_when_the_result_stays_the_same() {
        let now = Instant::now();
        let mut scheduler = Scheduler::new(vec![entry("a")], now);

        let first = scheduler.run_next(now);
        let second = scheduler.run_next(now + Duration::from_secs(60));

        assert!(first.is_some());
        assert!(second.is_none());
    }

    #[test]
    fn run_next_reports_when_the_result_changes() {
        let now = Instant::now();
        let mut scheduler = Scheduler::new(vec![entry("a")], now);
        scheduler.slots[0].last_ok = Some(true);

        let change = scheduler.run_next(now).unwrap();

        assert!(change.result.is_err());
        assert_eq!(scheduler.slots[0].last_ok, Some(false));
    }

    struct PanicJob;

    impl Job for PanicJob {
        fn run(&self, _ctx: &Context) -> Result<(), Error> {
            panic!("bug in job");
        }
    }

    #[test]
    fn run_next_survives_a_panicking_job() {
        let now = Instant::now();
        let mut broken = entry("broken");
        broken.job = Box::new(PanicJob);
        let mut scheduler = Scheduler::new(vec![broken, entry("a")], now);

        let first = scheduler.run_next(now).unwrap();
        let second = scheduler.run_next(now).unwrap();

        assert_eq!(first.name, "broken");
        assert_eq!(first.result.unwrap_err().to_string(), "job panicked");
        assert_eq!(second.name, "a");
    }
}
