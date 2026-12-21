use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::application::{GitRepository, GitUnavailable, HooksDirectory, Trailers};
use crate::domain::SessionTrailer;

const PROGRAM: &str = "git";
const LONGEST_RUN: Duration = Duration::from_secs(5);
const PAUSE: Duration = Duration::from_millis(5);

pub struct Git {
    program: OsString,
    directory: Option<PathBuf>,
    longest_run: Duration,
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

    fn run(&self, arguments: &[&str], input: &str) -> Result<String, GitUnavailable> {
        let shown = format!("git {}", arguments.join(" "));
        let mut command = Command::new(&self.program);
        if let Some(directory) = &self.directory {
            command.arg("-C").arg(directory);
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
        let feeding = child.stdin.take().map(|mut stdin| {
            let input = input.to_string();
            thread::spawn(move || {
                let _ = stdin.write_all(input.as_bytes());
            })
        });
        let stdout = collected(child.stdout.take());
        let stderr = collected(child.stderr.take());
        let status = waited(&mut child, self.longest_run)
            .map_err(|error| GitUnavailable(format!("`{shown}` did not finish: {error}")))?;
        if let Some(feeding) = feeding {
            let _ = feeding.join();
        }
        let stdout = stdout.join().unwrap_or_default();
        let stderr = stderr.join().unwrap_or_default();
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

fn collected(stream: Option<impl Read + Send + 'static>) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut stream) = stream {
            let _ = stream.read_to_end(&mut bytes);
        }
        bytes
    })
}

fn waited(child: &mut Child, longest_run: Duration) -> io::Result<ExitStatus> {
    let deadline = Instant::now() + longest_run;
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
    fn holds_text(&self, message: &str) -> Result<bool, GitUnavailable> {
        let stripped = self.run(&["stripspace", "--strip-comments"], message)?;
        Ok(!stripped.trim().is_empty())
    }

    fn with_trailer(
        &self,
        message: &str,
        trailer: &SessionTrailer,
    ) -> Result<String, GitUnavailable> {
        let trailer = trailer.to_string();
        self.run(
            &[
                "interpret-trailers",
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
            &["rev-parse", "--path-format=absolute", "--git-path", "hooks"],
            "",
        )?;
        let path = PathBuf::from(hooks.trim_end_matches(['\n', '\r']));
        let inside_working_tree = self
            .run(&["rev-parse", "--show-toplevel"], "")
            .ok()
            .map(|top| PathBuf::from(top.trim_end_matches(['\n', '\r'])))
            .is_some_and(|top| is_inside(&path, &top));
        Ok(HooksDirectory {
            path,
            inside_working_tree,
        })
    }
}

fn is_inside(path: &Path, top: &Path) -> bool {
    let canonical = |path: &Path| {
        let mut existing = path.to_path_buf();
        let mut rest = Vec::new();
        loop {
            if let Ok(found) = existing.canonicalize() {
                return rest
                    .into_iter()
                    .rev()
                    .fold(found, |path, part| path.join(part));
            }
            match (existing.file_name().map(OsString::from), existing.parent()) {
                (Some(name), Some(parent)) => {
                    rest.push(name);
                    existing = parent.to_path_buf();
                }
                _ => return path.to_path_buf(),
            }
        }
    };
    let path = canonical(path);
    let top = canonical(top);
    path.starts_with(&top) && !path.starts_with(top.join(".git"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_is_not_there_is_reported_as_such() {
        let git = Git {
            program: OsString::from("soroe-no-such-git-program"),
            directory: None,
            longest_run: LONGEST_RUN,
        };
        let GitUnavailable(error) = git.holds_text("x").unwrap_err();
        assert_eq!(
            error,
            "cannot run `git stripspace --strip-comments`: git is not on the PATH"
        );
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
