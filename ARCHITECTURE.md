# ARCHITECTURE.md

## Overview

nightguard runs jobs at fixed intervals and reports when a job's result changes. The scheduler decides when a job runs; the job decides what it does.

The project is a Cargo workspace with two crates:

| Crate | Path | Content |
| --- | --- | --- |
| `nightguard-scheduler` | `crates/scheduler` | library: scheduler and job interface |
| `nightguard` | `crates/nightguard` | binary: config, registry, job types, main loop |

`nightguard` imports the library under the name `scheduler`.

```text
nightguard                      nightguard-scheduler

main ──▶ config
     ──▶ registry ───┐
     ──▶ job types ──┼────────▶ scheduler
     ────────────────┘
```

## Modules

| Crate | Module | Knows | Does not know |
| --- | --- | --- | --- |
| `nightguard-scheduler` | `scheduler` (`lib.rs`) | `Job` trait, queue, intervals, last state | job types, config, I/O |
| `nightguard` | `registry` | type names and their build functions | concrete job types, intervals, config file |
| `nightguard` | `job/<type>` | its own settings and dependencies | other job types |
| `nightguard` | `config` | file format, general fields | job types |
| `nightguard` | `main` | wires everything, sleeps, reports | no own logic |

Dependencies point towards `nightguard-scheduler`, never away from it.

## Rules

1. `nightguard-scheduler`, including the job interface, uses only `std` and has no dependencies.
2. Each job type owns its dependencies, behind a Cargo feature of the same name in `nightguard`.
3. Only `main` lists the built-in job types.

## Responsibilities

| Entity | Does | Must not |
| --- | --- | --- |
| **Job** | Performs one task per run, side effects included; keeps to its timeout; returns OK or an error with a readable text; can be moved to and run on another thread, and so can its error | Keep state between runs; know its name, interval or last result; react to its own result |
| **Job type** | Builds a job from its settings; checks them at startup; converts library errors | Expose its libraries to the outside; use other job types |
| **Registry** | Maps type names to build functions; accepts new types at startup; build functions may carry their own data, such as a plugin path; rejects unknown types | Know what a job does or when it runs |
| **Scheduler** | Picks the due job and runs it; catches panics; remembers the last result; returns a change | Sleep, read the clock, print, know job types |
| **Change** | Carries the job name and the new result; can be sent to another thread | Decide what happens with it |

## Runtime flow

1. `main` registers the built-in job types.
2. `config` parses the TOML and checks the general fields.
3. The registry builds each job; the job type checks its own settings.
4. `main` loops: wait until the next job is due, let the scheduler run it, report a change if there is one.

## Decisions

| Topic | Decision | Reason |
| --- | --- | --- |
| Trait location | `Job` in `nightguard-scheduler` | Stable core; job types change often |
| Job dependencies | One Cargo feature per job type | Core builds without any job dependency |
| Job result | OK or error with text | Simplest contract for any job |
| Time | Passed in; `main` sleeps | Scheduler is pure logic, tests need no waiting |
| Config errors | Stop at the first error, name the job | A handful of jobs, quick to fix |
| Panic in a job | Caught, counts as failed | One faulty job type must not stop the others |
| Output | `report` function, one line per change on stdout | Only one target; becomes a trait with the second |
| Build functions | Registry of build functions that may carry data | Runtime plugins can register later without changes |
| Concurrency | One thread, jobs run in turn | Enough for iteration 1; jobs can move to other threads later |

## Testing

Built bottom up. Unit tests cover nearly everything; integration tests where useful; the higher the level, the fewer tests. No test uses the internet.

## Extension points

| Extension | Where | Change to existing code |
| --- | --- | --- |
| New job type | `crates/nightguard/src/job/<type>.rs` | list it in `job.rs`, register it in `main.rs`, add its Cargo feature in `crates/nightguard/Cargo.toml` |
| Runtime plugins | a loader in `nightguard` that adds job types to the registry | call the loader in `main` |
| Second output target | `report` in `nightguard` becomes a trait | `main` only |
| Worker threads | scheduler runs jobs on threads | `nightguard-scheduler` only |
