# ARCHITECTURE.md

## Overview

`rounds` runs jobs at fixed intervals and reports when a job's result changes. The scheduler decides when a job runs; the job decides what it does.

```text
            main
         ┌───┼──────────┐
         ▼   ▼          ▼
    config  job ───▶ scheduler
             │          ▲
        http, disk ─────┘  (implement Job)
```

## Modules

| Module | Knows | Does not know |
| --- | --- | --- |
| `scheduler` | `Job` trait, queue, intervals, last state | job types, config, I/O |
| `job` | `Registry`: type name to build function | intervals, config file |
| `job/<type>` | its own settings and dependencies | other job types |
| `config` | file format, general fields | job types |
| `main` | wires everything, sleeps, reports | no own logic |

Dependencies point towards `scheduler`, never away from it.

## Rules

1. `scheduler`, including the job interface, uses only `std`.
2. Each job type owns its dependencies, behind a Cargo feature of the same name.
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
| Trait location | `Job` in `scheduler` | Stable core; job types change often |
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
| New job type | `job/<type>.rs` | register it in `main`, add its Cargo feature |
| Runtime plugins | a loader that adds job types to the registry | call the loader in `main` |
| Second output target | `report` becomes a trait | `main` only |
| Worker threads | scheduler runs jobs on threads | `scheduler` only |