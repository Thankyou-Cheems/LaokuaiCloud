use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    io::Write,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    time::Duration,
};

const URL: &str = "https://voice.ruikang.wang/friends/v1";

pub fn digest(key: &str) -> String {
    format!("{:x}", Sha256::digest(key.as_bytes()))
}
pub struct Client(Option<ureq::Agent>);
impl Client {
    pub fn new() -> Result<Self, ()> {
        let config = ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(6)))
            .build();
        let mut client = Self(Some(config.into()));
        let probe = serde_json::json!({});
        if client.post(&probe).is_ok_and(|v| v["error"] == "denied") {
            return Ok(client);
        }
        client.0 = None;
        if client.post(&probe)?["error"] != "denied" {
            return Err(());
        }
        Ok(client)
    }
    pub fn post(&self, body: &Value) -> Result<Value, ()> {
        let bytes = serde_json::to_vec(body).map_err(|_| ())?;
        let Some(agent) = self.0.as_ref() else {
            return system_http(&bytes);
        };
        let mut response = agent
            .post(URL)
            .header("Content-Type", "application/json")
            .send(bytes.as_slice())
            .map_err(|_e| {
                #[cfg(test)]
                eprintln!("control transport: {_e}");
            })?;
        if response.status() != 200 {
            return Err(());
        }
        let data = response
            .body_mut()
            .with_config()
            .limit(131072)
            .read_to_vec()
            .map_err(|_| ())?;
        serde_json::from_slice(&data).map_err(|_| ())
    }
}
fn system_http(bytes: &[u8]) -> Result<Value, ()> {
    let dir = PathBuf::from(std::env::var_os("SystemRoot").ok_or(())?).join("System32");
    let mut child = Command::new(dir.join("curl.exe"))
        .current_dir(dir)
        .creation_flags(0x08000000)
        .args([
            "-q",
            "--proto",
            "=https",
            "--fail",
            "--silent",
            "--max-time",
            "7",
            "--max-filesize",
            "131072",
            "--header",
            "Content-Type: application/json",
            "--data-binary",
            "@-",
            "--write-out",
            "\n%{http_code}",
            URL,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| ())?;
    let sent = child.stdin.take().ok_or(())?.write_all(bytes);
    let output = child.wait_with_output().map_err(|_| ())?;
    if sent.is_err() || !output.status.success() {
        return Err(());
    }
    let data = output.stdout.strip_suffix(b"\n200").ok_or(())?;
    serde_json::from_slice(data).map_err(|_| ())
}
#[test]
fn auth_proofs_are_separate() {
    assert_ne!(digest("lk-owner-v1:test"), digest("lk-group-v1:test"));
}
#[test]
#[ignore = "contacts the configured HTTPS control endpoint without credentials"]
fn unauthenticated_transport() {
    let v = Client::new().unwrap().post(&serde_json::json!({})).unwrap();
    assert_eq!(v["error"], "denied");
}
