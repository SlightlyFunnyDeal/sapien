//! The line through `ssh`, with a script in its place, and the real one's reading of it.

use std::os::unix::fs::PermissionsExt;
use std::time::Instant;

use super::*;
use crate::host::pack;

/// A folder that only this test uses, and that goes with it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        // Both are hard on `ssh`'s own way to read a path.
        let name = format!("sapien ssh 100% {}-{name}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    /// A line through a program that isn't `ssh`: it does what `script` says, in this
    /// folder, where what the server says is in the file `says`.
    fn line(&self, script: &str, says: &[u8]) -> Ssh {
        let program = self.0.join("ssh");
        let here = format!("#!/bin/sh\ncd \"$(dirname \"$0\")\"\n{script}\n");
        std::fs::write(&program, here).unwrap();
        std::fs::write(self.0.join("says"), says).unwrap();
        std::fs::set_permissions(&program, PermissionsExt::from_mode(0o700)).unwrap();
        Ssh::through(program.into(), place("there"), Some(self.0.clone()))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn place(text: &str) -> Place {
    text.parse().unwrap()
}

/// The next `count` things that come out of a line.
fn news(line: &mut dyn Line, count: usize) -> Vec<News> {
    let by = Instant::now() + Duration::from_secs(20);
    let mut all = Vec::new();
    while all.len() < count && Instant::now() < by {
        all.extend(line.poll());
        thread::sleep(Duration::from_millis(5));
    }
    all
}

fn denied(why: Denial) -> ServerMsg {
    ServerMsg::Denied(why)
}

#[test]
fn a_place_is_a_name_and_never_an_option() {
    for (text, host, port) in [
        ("den", "den", 2222),
        ("play.example.org:22", "play.example.org", 22),
        ("192.0.2.7", "192.0.2.7", 2222),
        ("::1", "::1", 2222),
        ("2001:db8::7:22", "2001:db8::7:22", 2222),
        ("[2001:db8::7]", "2001:db8::7", 2222),
        ("[2001:DB8:0:0:0:0:0:7]:22", "2001:db8::7", 22),
    ] {
        let expected = Place {
            host: host.into(),
            port,
        };
        assert_eq!(place(text), expected);
    }
    for text in [
        "",
        ":2222",
        "-oProxyCommand=id",
        "a b",
        "a;id",
        "me@den",
        "den:",
        "den:x",
        "den:70000",
        "2001:db8:7",
        "2001:db8::7::22",
        "2001:db8::7:22222",
        "fe80::1%eth0",
        "[fe80::1%eth0]:22",
        "[-oProxyCommand=id]",
        "[den]:22",
        "[]",
        "[::1",
        "::1]:22",
        "[::1]22",
        "[::1]:",
        "[[::1]]:22",
    ] {
        assert!(text.parse::<Place>().is_err(), "{text}");
        assert!(Keyed(None).open(text).is_err(), "{text}");
    }
}

#[test]
fn a_lost_line_is_tried_again_and_a_no_is_final() {
    let folder = Folder::new("again");
    let hello = pack(&Greeting::new()).unwrap();
    let no = pack(&denied(Denial::Full)).unwrap();
    // It breaks the first time, and the second time the server says no.
    let script = "echo x >> times\n\
                  [ $(wc -l < times) = 1 ] && { echo first >&2; echo ' that broke ' >&2; exit 255; }\n\
                  cat says";
    let mut line = folder.line(script, &[hello, no].concat());
    let lost = News::Lost("that broke".into());
    let said = News::Said(denied(Denial::Full));
    assert_eq!(news(&mut line, 3), [lost, News::Open, said]);
    thread::sleep(AGAIN + Duration::from_millis(300));
    assert_eq!(line.poll(), None);
    let times = std::fs::read_to_string(folder.0.join("times")).unwrap();
    assert_eq!(times.lines().count(), 2);
}

#[test]
fn what_is_said_arrives_and_leaving_ends_it() {
    let folder = Folder::new("said");
    let hello = pack(&Greeting::new()).unwrap();
    let script = "echo $$ > pid; cat says; exec cat > heard";
    let mut line = folder.line(script, &hello);
    assert_eq!(news(&mut line, 1), [News::Open]);
    line.send(ClientMsg::At(5));
    let expected = [hello, pack(&ClientMsg::At(5)).unwrap()].concat();
    let by = Instant::now() + Duration::from_secs(20);
    while std::fs::read(folder.0.join("heard")).unwrap_or_default() != expected {
        assert!(Instant::now() < by, "it never came");
        thread::sleep(Duration::from_millis(5));
    }
    let pid = std::fs::read_to_string(folder.0.join("pid")).unwrap();
    drop(line);
    let runs = || {
        let kill = Command::new("kill")
            .args(["-0", pid.trim()])
            .stderr(Stdio::null())
            .status();
        kill.unwrap().success()
    };
    while runs() {
        assert!(Instant::now() < by, "it still runs");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn another_version_is_a_no_with_its_name() {
    let folder = Folder::new("version");
    let other = Greeting {
        version: "9.9.9".into(),
        game: 0,
    };
    let mut line = folder.line("cat says; exec sleep 60", &pack(&other).unwrap());
    let no = denied(Denial::Version("9.9.9".into()));
    assert_eq!(news(&mut line, 1), [News::Said(no)]);
}

#[test]
fn another_version_that_plays_the_same_lets_one_in() {
    let folder = Folder::new("patch");
    let patched = Greeting {
        version: "9.9.9".into(),
        ..Greeting::new()
    };
    let mut line = folder.line("cat says; exec sleep 60", &pack(&patched).unwrap());
    assert_eq!(news(&mut line, 1), [News::Open]);
}

#[test]
fn the_reason_is_one_a_person_can_do_something_about() {
    let changed = "@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @\nand more\n";
    assert!(last_words(changed.as_bytes()).contains("another key than last time"));
    let refused = "one\nssh: connect to host den port 2222: Connection refused\r\n\n";
    assert_eq!(last_words(refused.as_bytes()), "Connection refused");

    let folder = Folder::new("missing");
    let nowhere = folder.0.join("nothing").into();
    let mut line = Ssh::through(nowhere, place("there"), Some(folder.0.clone()));
    let [News::Lost(why)] = &news(&mut line, 1)[..] else {
        panic!("it found something");
    };
    assert!(why.contains("has no ssh"), "{why}");
    let mut line = Keyed(None).open("there").unwrap();
    assert!(matches!(&news(&mut *line, 1)[..], [News::Lost(why)] if why.contains("no place here")));
}

#[test]
fn the_real_ssh_reads_every_option_and_the_key_is_made_once() {
    let folder = Folder::new("real");
    make_key(&folder.0).unwrap();
    let key = std::fs::read(folder.0.join(KEY)).unwrap();
    make_key(&folder.0).unwrap();
    assert_eq!(std::fs::read(folder.0.join(KEY)).unwrap(), key);
    let mode = std::fs::metadata(folder.0.join(KEY)).unwrap().permissions();
    assert_eq!(mode.mode() & 0o077, 0);

    let caller = Caller {
        program: "ssh".into(),
        place: place("[2001:db8::7]:7"),
        folder: Some(folder.0.clone()),
        shared: Arc::default(),
        says: channel().0,
    };
    let ssh = caller.command(&folder.0);
    let args: Vec<_> = ssh.get_args().collect();
    assert_eq!(args[..2], ["-F", "none"], "nothing of this machine's own");
    // It says what it would go by, and goes nowhere.
    let output = Command::new("ssh").arg("-G").args(ssh.get_args()).output();
    let output = output.unwrap();
    assert!(output.status.success(), "{output:?}");
    let settings = String::from_utf8(output.stdout).unwrap();
    let path = |name| folder.0.join(name).display().to_string();
    for line in [
        // It is only read when it is needed.
        format!("identityfile {}", path(KEY).replace('%', "%%")),
        format!("userknownhostsfile {}", path(MET)),
        "user sapien".into(),
        "port 7".into(),
        "hostname 2001:db8::7".into(),
        "batchmode yes".into(),
        "forwardagent no".into(),
        "identityagent none".into(),
    ] {
        assert!(settings.lines().any(|it| it == line), "{line}: {settings}");
    }
}
