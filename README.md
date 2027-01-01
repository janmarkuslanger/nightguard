<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img src="assets/logo-light.svg" alt="nightguard" width="380">
</picture>

Looks after your server by running recurring jobs.

`nightguard` tells you when a result changes: once when a job starts failing, once when it recovers. Today it watches websites and disks. Other recurring jobs, such as backups, are planned.

## Quickstart

Requires [Rust](https://rustup.rs).

```sh
cargo install --git https://github.com/janmarkuslanger/nightguard nightguard
```

Create a `config.toml`:

```toml
[[job]]
name    = "website"
type    = "uptime-check"
every   = 60
timeout = 10
with    = { url = "https://example.com" }

[[job]]
name    = "disk-root"
type    = "disk-check"
every   = 600
timeout = 5
with    = { path = "/", max_percent = 85 }
```

```sh
nightguard config.toml
```

```text
website: OK
disk-root: OK
website: FAILED expected status 200, got 500
website: OK
```

## Configuration

Every job has the same five fields:

| Field | Description |
| --- | --- |
| `name` | unique name, shown in the output |
| `type` | job type, see below |
| `every` | interval in seconds |
| `timeout` | maximum run time in seconds, at most `every` |
| `with` | settings of the job type |

Mistakes in the config stop the start with an error message.

## Job types

| Type | Checks |
| --- | --- |
| [`uptime-check`](#uptime-check) | a URL answers with the expected status |
| [`disk-check`](#disk-check) | a file system has enough free space |

### uptime-check

Requests a URL and compares the HTTP status. Redirects are not followed.

| Setting | Required | Description |
| --- | --- | --- |
| `url` | yes | starts with `http://` or `https://` |
| `status` | no | expected status, default `200` |

### disk-check

Fails when a file system is fuller than allowed. The percentage is calculated like in `df`. Use it for local file systems only: the check has no timeout and can hang on a network mount.

| Setting | Required | Description |
| --- | --- | --- |
| `path` | yes | any path on the file system |
| `max_percent` | yes | highest allowed usage, 1 to 99 |

## Local development

```sh
git clone https://github.com/janmarkuslanger/nightguard
cd nightguard
cargo run -p nightguard -- demo.toml
```

`demo.toml` checks the root file system and `http://127.0.0.1:8080`. Without a server on that port, the job `local` fails. Start one in a second terminal to see it recover:

```sh
python3 -m http.server 8080 --bind 127.0.0.1
```

Run these checks before you commit:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Build with a single job type to check that its Cargo feature works alone:

```sh
cargo build -p nightguard --no-default-features --features uptime-check
```

The code is split into two crates:

| Path | Content |
| --- | --- |
| `crates/nightguard` | the program: config, registry, job types, main loop |
| [`crates/scheduler`](crates/scheduler/README.md) | the scheduler library, uses only `std` |

## Add a job type

Job types are compiled in. They live in the `nightguard` crate (`crates/nightguard`). Each one is a Cargo feature with its own dependencies.

**1.** Create `crates/nightguard/src/job/file_exists.rs`:

```rust
use scheduler::{Context, Error, Job};
use serde::Deserialize;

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

pub fn build(with: toml::Table) -> Result<Box<dyn Job>, Error> {
    let job: FileExists = with.try_into()?;
    Ok(Box::new(job))
}
```

**2.** List the module in `crates/nightguard/src/job.rs`:

```rust
#[cfg(feature = "file-exists")]
pub mod file_exists;
```

**3.** Register it in `crates/nightguard/src/main.rs`:

```rust
#[cfg(feature = "file-exists")]
registry.register("file-exists", Box::new(job::file_exists::build));
```

**4.** Add the feature in `crates/nightguard/Cargo.toml`, with its dependencies if it has any:

```toml
[features]
default = ["uptime-check", "disk-check", "file-exists"]
file-exists = []
```

A job must respect `ctx.timeout` and keep no state between runs. See [ARCHITECTURE.md](ARCHITECTURE.md) for the full rules.

## License

[Apache 2.0](LICENSE)
