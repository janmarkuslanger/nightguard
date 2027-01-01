use crate::scheduler::{Context, Error, Job};
use serde::Deserialize;

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct UptimeCheck {
    pub url: String,
    #[serde(default = "default_status")]
    pub status: u16,
}

impl Job for UptimeCheck {
    fn run(&self, ctx: &Context) -> Result<(), Error> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(ctx.timeout))
            .max_redirects(0)
            .http_status_as_error(false)
            .build()
            .into();

        let response = agent.get(&self.url).call()?;
        let status = response.status().as_u16();

        if status != self.status {
            return Err(format!("expected status {}, got {status}", self.status).into());
        }

        Ok(())
    }
}

fn parse(with: toml::Table) -> Result<UptimeCheck, Error> {
    let check: UptimeCheck = with.try_into()?;

    let url = &check.url;
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("url must start with http:// or https://".into());
    }

    if !(100..=599).contains(&check.status) {
        return Err("status must be between 100 and 599".into());
    }

    Ok(check)
}

pub fn build(with: toml::Table) -> Result<Box<dyn Job>, Error> {
    Ok(Box::new(parse(with)?))
}

fn default_status() -> u16 {
    200
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
        time::{Duration, Instant},
    };

    fn parse_text(text: &str) -> Result<UptimeCheck, Error> {
        parse(toml::from_str(text)?)
    }

    /// Starts a server that answers one request and returns its address.
    fn serve(answer: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 1024];
            let _ = stream.read(&mut request);
            stream.write_all(answer.as_bytes()).unwrap();
        });

        format!("http://{address}")
    }

    fn check(url: String, status: u16) -> Result<(), Error> {
        let ctx = Context {
            timeout: Duration::from_secs(1),
        };
        UptimeCheck { url, status }.run(&ctx)
    }

    #[test]
    fn status_defaults_to_200() {
        let check = parse_text(r#"url = "https://acme.example""#).unwrap();

        assert_eq!(check.url, "https://acme.example");
        assert_eq!(check.status, 200);
    }

    #[test]
    fn status_can_be_set() {
        let check = parse_text("url = \"http://acme.example\"\nstatus = 301").unwrap();

        assert_eq!(check.status, 301);
    }

    #[test]
    fn status_must_be_a_valid_http_status() {
        let error = parse_text("url = \"http://acme.example\"\nstatus = 20").unwrap_err();

        assert_eq!(error.to_string(), "status must be between 100 and 599");
    }

    #[test]
    fn url_needs_http_or_https() {
        let error = parse_text(r#"url = "acme.example""#).unwrap_err();

        assert_eq!(error.to_string(), "url must start with http:// or https://");
    }

    #[test]
    fn run_accepts_the_expected_status() {
        let url = serve("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");

        assert!(check(url, 200).is_ok());
    }

    #[test]
    fn run_rejects_another_status() {
        let url = serve("HTTP/1.1 500 Oops\r\nContent-Length: 0\r\n\r\n");

        let error = check(url, 200).unwrap_err();

        assert_eq!(error.to_string(), "expected status 200, got 500");
    }

    #[test]
    fn run_does_not_follow_redirects() {
        let url = serve("HTTP/1.1 301 Moved\r\nLocation: /new\r\nContent-Length: 0\r\n\r\n");

        assert!(check(url, 301).is_ok());
    }

    #[test]
    fn run_stops_at_the_timeout() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let start = Instant::now();

        assert!(check(url, 200).is_err());
        assert!(start.elapsed() < Duration::from_secs(3));
    }
}
