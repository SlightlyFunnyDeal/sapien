//! A server of the test's own, and people who call it with the machine's `ssh`.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Output, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use sapien::host::{Begin, ClientMsg, Denial, Greeting, Hello, ServerMsg, Waiting, read, write};
use sapien::sim::View;

/// Long enough for anything that is to come, on a busy machine too.
pub const SOON: Duration = Duration::from_secs(20);

/// A server, and the folder for it and the people who come.
pub struct Server {
    pub child: Child,
    port: String,
    pub folder: PathBuf,
    /// What it writes to its log.
    log: Receiver<String>,
}

impl Server {
    pub fn new(name: &str) -> Self {
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("server-{name}"));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self::start(folder)
    }

    /// One with what is in the folder already.
    pub fn start(folder: PathBuf) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_sapiend"))
            .arg("--data")
            .arg(folder.join("data"))
            .args(["--listen", "127.0.0.1:0"])
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let (says, log) = channel();
        let stderr = BufReader::new(child.stderr.take().unwrap());
        thread::spawn(move || {
            for line in stderr.lines().map_while(Result::ok) {
                let _ = says.send(line);
            }
        });
        let first = log.recv_timeout(SOON).unwrap();
        let port = first.rsplit(':').next().unwrap().to_owned();
        assert!(first.contains("answers on 127.0.0.1:"), "{first}");
        Self {
            child,
            port,
            folder,
            log,
        }
    }

    /// The key of somebody, made when they first come.
    fn key(&self, who: &str) -> PathBuf {
        let key = self.folder.join(who);
        if !key.exists() {
            let mut keygen = Command::new("ssh-keygen");
            keygen.args(["-q", "-t", "ed25519", "-N", "", "-f"]);
            assert!(keygen.arg(&key).status().unwrap().success());
        }
        key
    }

    /// What the machine's own tools call somebody's key.
    pub fn fingerprint(&self, who: &str) -> String {
        let mut keygen = Command::new("ssh-keygen");
        let output = keygen.arg("-lf").arg(self.key(who)).output();
        let output = String::from_utf8(output.unwrap().stdout).unwrap();
        output.split(' ').nth(1).unwrap().into()
    }

    /// An `ssh` that knows nobody's settings but these, up to the host's name.
    pub fn ssh(&self, who: &str, options: &[&str]) -> Command {
        let mut ssh = Command::new("ssh");
        ssh.args(["-F", "none", "-p", &self.port, "-i"]);
        // Of two options that differ the first one counts.
        ssh.arg(self.key(who)).args(options);
        for option in [
            "IdentitiesOnly=yes",
            "IdentityAgent=none",
            "BatchMode=yes",
            "StrictHostKeyChecking=no",
            "UserKnownHostsFile=/dev/null",
            "LogLevel=ERROR",
        ] {
            ssh.args(["-o", option]);
        }
        ssh.arg("127.0.0.1");
        ssh.stdin(Stdio::null());
        ssh.stdout(Stdio::piped()).stderr(Stdio::piped());
        ssh
    }

    /// Opens a line for somebody, and says nothing yet.
    pub fn line(&self, who: &str) -> Line {
        let mut ssh = self.ssh(who, &["-s"]);
        ssh.arg("sapien").stdin(Stdio::piped());
        let mut child = ssh.spawn().unwrap();
        let mut from = BufReader::new(child.stdout.take().unwrap());
        let (says, heard) = channel();
        let (greets, greeting) = channel();
        thread::spawn(move || {
            if let Ok(first) = read::<Greeting>(&mut from) {
                let _ = greets.send(first);
                while let Ok(message) = read(&mut from) {
                    let _ = says.send(message);
                }
            }
        });
        Line {
            to: child.stdin.take(),
            child,
            greeting,
            heard,
        }
    }

    /// Opens a line for somebody who wants this game.
    pub fn call(&self, who: &str, hello: Hello) -> Line {
        let mut line = self.line(who);
        line.say(&Greeting::new());
        assert_eq!(line.greeting.recv_timeout(SOON), Ok(Greeting::new()));
        line.say(&ClientMsg::Hello(hello));
        line
    }

    pub fn signal(&self, name: &str) {
        let pid = self.child.id().to_string();
        let killed = Command::new("kill").args(["-s", name, &pid]).status();
        assert!(killed.unwrap().success());
    }

    /// What the log has after the first line and all that was waited for, once the server
    /// has ended.
    pub fn log(&self) -> String {
        self.log.iter().map(|line| line + "\n").collect()
    }

    /// Waits until the log has a line with this in it.
    pub fn logs(&self, text: &str) {
        while !self.log.recv_timeout(SOON).unwrap().contains(text) {}
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// Somebody's end of a line.
pub struct Line {
    child: Child,
    to: Option<ChildStdin>,
    pub greeting: Receiver<Greeting>,
    pub heard: Receiver<ServerMsg>,
}

impl Line {
    pub fn say(&mut self, message: &impl serde::Serialize) {
        // A line that is closed already is what some tests are about.
        let _ = write(self.to.as_mut().unwrap(), message);
    }

    pub fn hear(&self) -> ServerMsg {
        self.heard.recv_timeout(SOON).expect("it says something")
    }

    pub fn waiting(&self) -> Waiting {
        match self.hear() {
            ServerMsg::Waiting(waiting) => waiting,
            other => panic!("{other:?}"),
        }
    }

    /// Hears on until they are turned away.
    pub fn denial(&self) -> Denial {
        loop {
            match self.hear() {
                ServerMsg::Denied(denial) => return denial,
                ServerMsg::Tick(..) => {}
                other => panic!("{other:?}"),
            }
        }
    }

    /// Hears on until the game begins for them.
    pub fn begin(&self) -> Begin {
        loop {
            match self.hear() {
                ServerMsg::Begin(begin) => return begin,
                ServerMsg::Waiting(_) => {}
                other => panic!("{other:?}"),
            }
        }
    }

    /// Hears on until a view is like this.
    pub fn until(&self, is_it: impl Fn(&View) -> bool) -> View {
        let by = Instant::now() + SOON;
        while Instant::now() < by {
            if let ServerMsg::Tick(tick) = self.hear()
                && is_it(&tick.update.view)
            {
                return tick.update.view;
            }
        }
        panic!("it never came");
    }

    /// How long it takes until the line is closed from the other end.
    pub fn closes(mut self) -> Duration {
        let start = Instant::now();
        finish(&mut self.child);
        start.elapsed()
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Waits for a program that has to end by itself.
pub fn finish(child: &mut Child) {
    let by = Instant::now() + SOON;
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > by {
            let _ = child.kill();
            panic!("it still runs");
        }
        thread::sleep(Duration::from_millis(20));
    }
}

/// Runs a program that has to end by itself, and little enough to say for a pipe.
pub fn run(command: &mut Command) -> Output {
    let mut child = command.spawn().unwrap();
    finish(&mut child);
    child.wait_with_output().unwrap()
}
