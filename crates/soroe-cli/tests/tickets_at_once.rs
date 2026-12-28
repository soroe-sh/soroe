#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const WRITERS: usize = 6;
const READERS: usize = 2;
const ROUNDS: usize = 5;
const PATIENCE: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(5);

struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("soroe-at-once-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let scratch = Self { root };
        scratch.write(
            "docs/scopes/cross-cutting.md",
            "---\nid: cross-cutting\ntitle: Cross-cutting\nowners: [ana]\npaths: [\"**\"]\n---\n",
        );
        fs::create_dir_all(scratch.root.join("docs/decisions")).unwrap();
        fs::create_dir_all(scratch.root.join("docs/gates")).unwrap();
        scratch.write(
            "docs/tickets/T-0001-first.md",
            "---\nid: T-0001\ntitle: First\nstatus: todo\nscope: cross-cutting\ndate: 2026-12-20\n---\n\n## Goal\n\nText.\n\n## Done when\n\n- Text.\n",
        );
        scratch
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn start(&self, arguments: &[&str]) -> Child {
        Command::new(env!("CARGO_BIN_EXE_soroe"))
            .args(arguments)
            .args(["--root", self.root.to_str().unwrap()])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    }

    fn entries_in_tickets(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.root.join("docs/tickets"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn finished(mut child: Child, deadline: Instant) -> Output {
    loop {
        if child.try_wait().unwrap().is_some() {
            return child.wait_with_output().unwrap();
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let output = child.wait_with_output().unwrap();
            panic!(
                "a process did not finish in time: {}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
        thread::sleep(POLL);
    }
}

fn said(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn created_id(output: &Output) -> u32 {
    let text = String::from_utf8_lossy(&output.stdout);
    let id = text
        .strip_prefix("soroe ticket: T-")
        .and_then(|rest| rest.get(..4))
        .unwrap_or_else(|| panic!("not a creation: {text}"));
    id.parse().unwrap()
}

#[test]
fn tickets_opened_at_once_each_take_their_own_number() {
    for round in 0..ROUNDS {
        let scratch = Scratch::new(&format!("round-{round}"));
        let titles: Vec<String> = (0..WRITERS)
            .map(|writer| format!("Work of writer {writer}"))
            .collect();
        let mut writers = Vec::new();
        let mut readers = Vec::new();
        for (index, title) in titles.iter().enumerate() {
            writers.push(scratch.start(&[
                "ticket",
                "new",
                "--title",
                title,
                "--scope",
                "cross-cutting",
                "--goal",
                "Take a number.",
                "--done-when",
                "It has one.",
            ]));
            if index < READERS {
                readers.push(scratch.start(&["check"]));
            }
        }
        let deadline = Instant::now() + PATIENCE;
        let mut numbers = BTreeSet::new();
        for writer in writers {
            let output = finished(writer, deadline);
            assert_eq!(output.status.code(), Some(0), "{}", said(&output));
            assert!(
                numbers.insert(created_id(&output)),
                "a number was taken twice: {}",
                said(&output)
            );
        }
        for reader in readers {
            let output = finished(reader, deadline);
            assert_eq!(output.status.code(), Some(0), "{}", said(&output));
        }

        let expected: BTreeSet<u32> = (2..=u32::try_from(WRITERS).unwrap() + 1).collect();
        assert_eq!(numbers, expected, "round {round}");
        let entries = scratch.entries_in_tickets();
        assert_eq!(entries.len(), WRITERS + 1, "{entries:?}");
        for number in 1..=WRITERS + 1 {
            let prefix = format!("T-{number:04}-");
            let holding = entries
                .iter()
                .filter(|name| name.starts_with(&prefix))
                .count();
            assert_eq!(holding, 1, "{prefix} in {entries:?}");
        }
        for title in &titles {
            let held = entries
                .iter()
                .filter(|name| {
                    fs::read_to_string(scratch.root.join("docs/tickets").join(name))
                        .unwrap()
                        .contains(&format!("title: {title}\n"))
                })
                .count();
            assert_eq!(held, 1, "{title}");
        }
        let check = finished(scratch.start(&["check"]), Instant::now() + PATIENCE);
        assert_eq!(check.status.code(), Some(0), "{}", said(&check));
    }
}

#[test]
fn status_changes_at_once_leave_a_ticket_that_holds_together() {
    let scratch = Scratch::new("statuses");
    let statuses = ["in-progress", "needs-human", "done", "todo"];
    let mut children = Vec::new();
    for status in statuses.iter().cycle().take(WRITERS) {
        children.push(scratch.start(&["ticket", "status", "T-0001", status]));
        children.push(scratch.start(&["check"]));
    }
    let deadline = Instant::now() + PATIENCE;
    for child in children {
        let output = finished(child, deadline);
        assert_eq!(output.status.code(), Some(0), "{}", said(&output));
    }
    assert_eq!(scratch.entries_in_tickets(), ["T-0001-first.md"]);
    let text = fs::read_to_string(scratch.root.join("docs/tickets/T-0001-first.md")).unwrap();
    assert_eq!(text.matches("\nstatus: ").count(), 1, "{text}");
}

const STATUS_ROUNDS: usize = 25;
const REASON: &str = "Superseded.";

fn status_of(text: &str) -> &str {
    text.lines()
        .find_map(|line| line.strip_prefix("status: "))
        .unwrap_or_default()
}

#[test]
fn an_abandoned_ticket_stays_abandoned_whatever_runs_beside_it() {
    for round in 0..STATUS_ROUNDS {
        let scratch = Scratch::new(&format!("abandon-{round}"));
        let calls: [&[&str]; 4] = [
            &[
                "ticket",
                "status",
                "T-0001",
                "abandoned",
                "--reason",
                REASON,
            ],
            &[
                "ticket",
                "status",
                "T-0001",
                "abandoned",
                "--reason",
                REASON,
            ],
            &["ticket", "status", "T-0001", "done"],
            &["ticket", "status", "T-0001", "in-progress"],
        ];
        let children: Vec<Child> = calls.iter().map(|call| scratch.start(call)).collect();
        let deadline = Instant::now() + PATIENCE;
        let mut abandoned = false;
        for (call, child) in calls.iter().zip(children) {
            let output = finished(child, deadline);
            let code = output.status.code();
            assert!(
                code == Some(0) || code == Some(1),
                "{call:?}: {}",
                said(&output)
            );
            if call.contains(&"abandoned") && code == Some(0) {
                abandoned = true;
            }
        }

        let text = fs::read_to_string(scratch.root.join("docs/tickets/T-0001-first.md")).unwrap();
        if abandoned {
            assert_eq!(status_of(&text), "abandoned", "round {round}: {text}");
        }
        assert!(text.matches(REASON).count() <= 1, "round {round}: {text}");
        let check = finished(scratch.start(&["check"]), Instant::now() + PATIENCE);
        assert_eq!(check.status.code(), Some(0), "{}", said(&check));
    }
}

struct StopsReading<'a>(&'a AtomicBool);

impl Drop for StopsReading<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

#[test]
fn a_reader_beside_writers_never_sees_a_problem() {
    let scratch = Scratch::new("reader-beside-writers");
    let writing = AtomicBool::new(true);
    let (outputs, checks) = thread::scope(|scope| {
        let _stops = StopsReading(&writing);
        let reader = scope.spawn(|| {
            let mut outputs = Vec::new();
            while writing.load(Ordering::SeqCst) {
                outputs.push(finished(
                    scratch.start(&["check"]),
                    Instant::now() + PATIENCE,
                ));
            }
            outputs
        });
        let statuses = ["in-progress", "needs-human", "done", "todo"];
        let mut writers = Vec::new();
        for writer in 0..WRITERS {
            let title = format!("Work of writer {writer}");
            writers.push(scratch.start(&[
                "ticket",
                "new",
                "--title",
                &title,
                "--scope",
                "cross-cutting",
                "--goal",
                "Take a number.",
                "--done-when",
                "It has one.",
            ]));
            writers.push(scratch.start(&[
                "ticket",
                "status",
                "T-0001",
                statuses[writer % statuses.len()],
            ]));
        }
        let deadline = Instant::now() + PATIENCE;
        let outputs: Vec<Output> = writers
            .into_iter()
            .map(|writer| finished(writer, deadline))
            .collect();
        writing.store(false, Ordering::SeqCst);
        (outputs, reader.join().unwrap())
    });

    for output in &outputs {
        assert_eq!(output.status.code(), Some(0), "{}", said(output));
    }
    assert!(!checks.is_empty());
    for output in &checks {
        assert_eq!(output.status.code(), Some(0), "{}", said(output));
    }
    assert_eq!(scratch.entries_in_tickets().len(), WRITERS + 1);
}

#[cfg(unix)]
#[test]
fn a_writer_and_a_reader_give_up_after_a_bounded_wait_and_succeed_once_the_lock_is_free() {
    let scratch = Scratch::new("bounded-wait");
    let held = fs::File::open(scratch.root.join("docs/tickets")).unwrap();
    held.lock().unwrap();

    let started = Instant::now();
    let writer = scratch.start(&["ticket", "status", "T-0001", "done"]);
    let reader = scratch.start(&["check"]);
    let deadline = started + PATIENCE;
    let writer = finished(writer, deadline);
    let reader = finished(reader, deadline);
    let waited = started.elapsed();

    assert!(waited >= Duration::from_secs(4), "{waited:?}");
    assert!(waited < Duration::from_secs(20), "{waited:?}");
    for output in [&writer, &reader] {
        assert_eq!(output.status.code(), Some(2), "{}", said(output));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("another soroe process has been writing"),
            "{stderr}"
        );
        assert!(stderr.ends_with("try again\n"), "{stderr}");
    }
    let text = fs::read_to_string(scratch.root.join("docs/tickets/T-0001-first.md")).unwrap();
    assert_eq!(status_of(&text), "todo");

    held.unlock().unwrap();
    drop(held);
    let deadline = Instant::now() + PATIENCE;
    let writer = finished(
        scratch.start(&["ticket", "status", "T-0001", "done"]),
        deadline,
    );
    assert_eq!(writer.status.code(), Some(0), "{}", said(&writer));
    let reader = finished(scratch.start(&["check"]), deadline);
    assert_eq!(reader.status.code(), Some(0), "{}", said(&reader));
}
