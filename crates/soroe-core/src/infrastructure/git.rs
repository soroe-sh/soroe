use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use super::existing_path::resolved;
use crate::application::{
    GitRepository, GitUnavailable, HooksDirectory, Remotes, SparseCheckout, Trailers,
};
use crate::domain::SessionTrailer;

const PROGRAM: &str = "git";
const LONGEST_RUN: Duration = Duration::from_secs(5);
const PAUSE: Duration = Duration::from_millis(5);
const VARIABLES_THAT_NAME_A_REPOSITORY: [&str; 4] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
];

pub struct Git {
    program: OsString,
    directory: Option<PathBuf>,
    longest_run: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stream {
    Output,
    Errors,
}

impl Git {
    pub fn from_the_path() -> Self {
        Self {
            program: OsString::from(PROGRAM),
            directory: None,
            longest_run: LONGEST_RUN,
        }
    }

    pub fn in_directory(directory: &Path) -> Self {
        Self {
            directory: Some(directory.to_path_buf()),
            ..Self::from_the_path()
        }
    }

    pub(crate) fn run(&self, arguments: &[&str], input: &str) -> Result<String, GitUnavailable> {
        let deadline = Instant::now() + self.longest_run;
        let shown = format!("git {}", arguments.join(" "));
        let mut command = Command::new(&self.program);
        if let Some(directory) = &self.directory {
            command.arg("-C").arg(directory);
            for variable in VARIABLES_THAT_NAME_A_REPOSITORY {
                command.env_remove(variable);
            }
        }
        command
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|error| {
            GitUnavailable(if error.kind() == io::ErrorKind::NotFound {
                format!("cannot run `{shown}`: git is not on the PATH")
            } else {
                format!("cannot run `{shown}`: {error}")
            })
        })?;
        if let Some(mut stdin) = child.stdin.take() {
            let input = input.to_string();
            thread::spawn(move || {
                let _ = stdin.write_all(input.as_bytes());
            });
        }
        let (sender, received) = mpsc::channel();
        collected(Stream::Output, child.stdout.take(), sender.clone());
        collected(Stream::Errors, child.stderr.take(), sender);
        let status = waited(&mut child, deadline, self.longest_run)
            .map_err(|error| GitUnavailable(format!("`{shown}` did not finish: {error}")))?;
        let (stdout, stderr) = gathered(&received, deadline).ok_or_else(|| {
            GitUnavailable(format!(
                "`{shown}` ended, but a process it started still held its output after {} seconds, so soroe stopped waiting",
                self.longest_run.as_secs_f32()
            ))
        })?;
        if !status.success() {
            let said = String::from_utf8_lossy(&stderr);
            return Err(GitUnavailable(format!(
                "`{shown}` failed with {status}: {}",
                said.trim()
            )));
        }
        String::from_utf8(stdout)
            .map_err(|_| GitUnavailable(format!("`{shown}` answered with text that is not UTF-8")))
    }
}

fn collected(
    stream: Stream,
    source: Option<impl Read + Send + 'static>,
    sender: Sender<(Stream, Vec<u8>)>,
) {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut source) = source {
            let _ = source.read_to_end(&mut bytes);
        }
        let _ = sender.send((stream, bytes));
    });
}

fn gathered(
    received: &Receiver<(Stream, Vec<u8>)>,
    deadline: Instant,
) -> Option<(Vec<u8>, Vec<u8>)> {
    let mut output = None;
    let mut errors = None;
    while output.is_none() || errors.is_none() {
        let left = deadline.saturating_duration_since(Instant::now());
        match received.recv_timeout(left) {
            Ok((Stream::Output, bytes)) => output = Some(bytes),
            Ok((Stream::Errors, bytes)) => errors = Some(bytes),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return None,
        }
    }
    output.zip(errors)
}

fn waited(child: &mut Child, deadline: Instant, longest_run: Duration) -> io::Result<ExitStatus> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!("it was stopped after {} seconds", longest_run.as_secs_f32()),
            ));
        }
        thread::sleep(PAUSE);
    }
}

impl Trailers for Git {
    fn with_trailer(
        &self,
        message: &str,
        trailer: &SessionTrailer,
    ) -> Result<String, GitUnavailable> {
        let trailer = trailer.to_string();
        self.run(
            &[
                "interpret-trailers",
                "--no-divider",
                "--where",
                "end",
                "--if-exists",
                "addIfDifferent",
                "--if-missing",
                "add",
                "--trailer",
                &trailer,
            ],
            message,
        )
    }
}

impl GitRepository for Git {
    fn hooks_directory(&self) -> Result<HooksDirectory, GitUnavailable> {
        let hooks = self.run(
            &["rev-parse", "--path-format=absolute", "--git-path", HOOKS],
            "",
        )?;
        let path = PathBuf::from(hooks.trim_end_matches(['\n', '\r']));
        let inside_working_tree = self
            .run(&["rev-parse", "--show-toplevel"], "")
            .ok()
            .map(|top| PathBuf::from(top.trim_end_matches(['\n', '\r'])))
            .is_some_and(|top| is_inside(&path, &top));
        let own = self
            .run(
                &["rev-parse", "--path-format=absolute", "--git-common-dir"],
                "",
            )
            .map(|common| PathBuf::from(common.trim_end_matches(['\n', '\r'])).join(HOOKS))?;
        let directory = HooksDirectory::at(path.clone(), inside_working_tree);
        Ok(if resolved(&own) == resolved(&path) {
            directory
        } else {
            directory.set_by_the_configuration()
        })
    }
}

const ORIGIN: &str = "origin";
const HOOKS: &str = "hooks";
const FETCH: &str = " (fetch)";
const LEFT_OUT_OF_THE_CHECKOUT: &str = "S ";

impl Remotes for Git {
    fn origin_url(&self) -> Result<Option<String>, GitUnavailable> {
        let listed = self.run(&["remote", "--verbose"], "")?;
        Ok(origin_in(&listed))
    }
}

impl SparseCheckout for Git {
    fn files_not_checked_out(&self) -> Result<Vec<String>, GitUnavailable> {
        let listed = self.run(&["ls-files", "-t", "-z"], "")?;
        Ok(listed
            .split('\0')
            .filter_map(|entry| entry.strip_prefix(LEFT_OUT_OF_THE_CHECKOUT))
            .map(str::to_string)
            .collect())
    }
}

fn origin_in(listed: &str) -> Option<String> {
    listed.lines().find_map(|line| {
        let (name, rest) = line.split_once('\t')?;
        let (url, _filter) = rest.rsplit_once(FETCH)?;
        (name == ORIGIN).then(|| url.to_string())
    })
}

fn is_inside(path: &Path, top: &Path) -> bool {
    let path = resolved(path);
    let top = resolved(top);
    path.starts_with(&top) && !path.starts_with(top.join(".git"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_url_of_origin_is_read_from_the_list_of_remotes() {
        let listed = "github\thttps://github.com/acme/other.git (fetch)\ngithub\thttps://github.com/acme/other.git (push)\norigin\tgit@github.com:acme/shop.git (fetch)\norigin\tgit@github.com:acme/push.git (push)\n";
        assert_eq!(
            origin_in(listed),
            Some("git@github.com:acme/shop.git".to_string())
        );
        assert_eq!(origin_in("upstream\t/srv/shop (fetch)\n"), None);
        assert_eq!(
            origin_in("origin\t/srv/my shop (fetch)\n"),
            Some("/srv/my shop".to_string())
        );
        assert_eq!(
            origin_in("origin\t/srv/shop (fetch) [blob:none]\norigin\t/srv/shop (push)\n"),
            Some("/srv/shop".to_string())
        );
        assert_eq!(origin_in(""), None);
    }

    #[test]
    fn a_program_that_is_not_there_is_reported_as_such() {
        let git = Git {
            program: OsString::from("soroe-no-such-git-program"),
            directory: None,
            longest_run: LONGEST_RUN,
        };
        let GitUnavailable(error) = git
            .run(&["stripspace", "--strip-comments"], "x")
            .unwrap_err();
        assert_eq!(
            error,
            "cannot run `git stripspace --strip-comments`: git is not on the PATH"
        );
    }

    #[cfg(unix)]
    struct Background(PathBuf);

    #[cfg(unix)]
    impl Background {
        fn new(name: &str) -> Self {
            let directory = std::env::temp_dir().join(format!(
                "soroe-git-background-{}-{name}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&directory);
            std::fs::create_dir_all(&directory).unwrap();
            Self(directory)
        }

        fn script(&self, then: &str) -> String {
            format!(
                "sleep 30 & echo $! > {}; {then}",
                self.0.join("pid").display()
            )
        }
    }

    #[cfg(unix)]
    impl Drop for Background {
        fn drop(&mut self) {
            if let Ok(pid) = std::fs::read_to_string(self.0.join("pid")) {
                let _ = Command::new("kill").arg(pid.trim()).status();
            }
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[cfg(unix)]
    fn shell(longest_run: Duration) -> Git {
        Git {
            program: OsString::from("sh"),
            directory: None,
            longest_run,
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_process_left_behind_that_holds_the_output_does_not_hold_the_call() {
        let background = Background::new("ended");
        let started = Instant::now();
        let GitUnavailable(error) = shell(Duration::from_millis(300))
            .run(&["-c", &background.script("echo answered")], "")
            .unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(3), "{error}");
        assert!(
            error.contains("a process it started still held its output"),
            "{error}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_program_stopped_at_the_deadline_is_not_waited_for_through_its_pipes() {
        let background = Background::new("stopped");
        let started = Instant::now();
        let GitUnavailable(error) = shell(Duration::from_millis(300))
            .run(&["-c", &background.script("exec sleep 20")], "")
            .unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(3), "{error}");
        assert!(
            error.contains("it was stopped after 0.3 seconds"),
            "{error}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_large_input_that_the_program_never_reads_does_not_hold_the_call() {
        let started = Instant::now();
        let answer = shell(Duration::from_secs(5))
            .run(&["-c", "exec 0<&-; echo done"], &"x".repeat(1_000_000))
            .unwrap();
        assert_eq!(answer, "done\n");
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_runs_too_long_is_stopped() {
        let git = Git {
            program: OsString::from("sleep"),
            directory: None,
            longest_run: Duration::from_millis(100),
        };
        let started = Instant::now();
        let GitUnavailable(error) = git.run(&["10"], "").unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(5), "{error}");
        assert!(
            error.contains("it was stopped after 0.1 seconds"),
            "{error}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn standard_input_reaches_the_program_and_its_answer_comes_back() {
        let git = Git {
            program: OsString::from("cat"),
            directory: None,
            longest_run: LONGEST_RUN,
        };
        let long = "line\n".repeat(100_000);
        assert_eq!(git.run(&[], &long).unwrap(), long);
    }
}
