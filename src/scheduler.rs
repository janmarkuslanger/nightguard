use std::{
    cmp::Reverse,
    collections::BinaryHeap,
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
}
