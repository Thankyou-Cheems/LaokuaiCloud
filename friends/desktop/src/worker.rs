use serde_json::Value;
use std::{
    env,
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
    time::{Duration, Instant},
};

pub struct Worker {
    process: Child,
    input: Option<SyncSender<Vec<u8>>>,
    output: Receiver<Value>,
}
impl Worker {
    pub fn spawn(kind: &str) -> std::io::Result<Self> {
        let exe = env::current_exe()?;
        let dir = exe.parent().unwrap().to_owned();
        #[cfg(test)]
        let exe = std::path::PathBuf::from(
            env::var_os("LK_TEST_BINARY").expect("set LK_TEST_BINARY to release executable"),
        );
        let mut child = Command::new(exe)
            .arg(kind)
            .current_dir(dir)
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (writer, rx) = mpsc::sync_channel::<Vec<u8>>(96);
        let (tx, reader) = mpsc::sync_channel(192);
        thread::spawn(move || {
            for data in rx {
                if stdin.write_all(&data).is_err() {
                    break;
                }
            }
        });
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Ok(event) = serde_json::from_str(&line) {
                    if tx.send(event).is_err() {
                        break;
                    }
                }
            }
        });
        Ok(Worker {
            process: child,
            input: Some(writer),
            output: reader,
        })
    }
    pub fn send(&self, v: Value) -> bool {
        let Ok(mut bytes) = serde_json::to_vec(&v) else {
            return false;
        };
        bytes.push(b'\n');
        self.input
            .as_ref()
            .is_some_and(|s| s.try_send(bytes).is_ok())
    }
    pub fn recv(&self) -> Option<Value> {
        self.output.try_recv().ok()
    }
    pub fn dead(&mut self) -> bool {
        !matches!(self.process.try_wait(), Ok(None))
    }
    pub fn close(&mut self) {
        self.input.take();
    }
    pub fn wait(&mut self, seconds: u64) {
        self.close();
        let until = Instant::now() + Duration::from_secs(seconds);
        while Instant::now() < until && !self.dead() {
            thread::sleep(Duration::from_millis(35))
        }
        if !self.dead() {
            let _ = self.process.kill();
        }
        let _ = self.process.wait();
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.close();
        if !self.dead() {
            let _ = self.process.kill();
            let _ = self.process.wait();
        }
    }
}
