use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

use soroe_core::application::{
    AmendmentReview, Created, Finding, GitHookInstalled, GitHookNotChanged, GitHookRemoved, KeptBy,
    Marked, NoAnswer, Report, SourceUnavailable, StatusRecorded, TicketNotWritten,
};
use soroe_core::domain::{
    Context, GIT_HOOK_WITHOUT_SOROE, HOOK_SCRIPT, HookPlan, HookRefusal, RemovalPlan, Shortfall,
    Ticket, TicketStatus,
};

pub struct Outcome {
    pub text: String,
    pub ok: bool,
}

pub fn served() -> Outcome {
    Outcome {
        text: String::new(),
        ok: true,
    }
}

pub fn hook_installed(report: String) -> Outcome {
    Outcome {
        text: report,
        ok: true,
    }
}

pub fn git_hook_installed(
    installed: Result<GitHookInstalled, GitHookNotChanged>,
) -> Result<Outcome, SourceUnavailable> {
    let GitHookInstalled {
        directory,
        plan,
        kept_by,
    } = installed.map_err(git_hook_not_changed)?;
    let hook = directory.hook_shown();
    let set_aside = directory.set_aside_shown();
    let mut text = match plan {
        HookPlan::Unchanged => {
            format!("soroe: {hook} already holds the git hook of soroe. Nothing was written.\n")
        }
        HookPlan::Create => format!("soroe: wrote the git hook {hook}, executable.\n"),
        HookPlan::ReplaceEarlierVersion => format!(
            "soroe: replaced the git hook of an earlier version of soroe at {hook}, executable.\n"
        ),
        HookPlan::SetAsideThenCreate => format!(
            "soroe: kept the hook that was at {hook} under the name {set_aside}, {}, and wrote the git hook of soroe in its place, executable. It runs {set_aside} first, with the same arguments, and stops the commit with its exit code when it fails, as it did before.\n",
            match kept_by {
                Some(KeptBy::Renaming) => "by renaming it, with its mode",
                Some(KeptBy::SecondName) | None =>
                    "as a second name of the same file, with its mode",
            }
        ),
        HookPlan::FinishInterrupted => format!(
            "soroe: {set_aside} holds the hook that was there, and {hook} is missing or is a second name of that same hook, as an install that stopped half-way leaves them. soroe finished that install: it wrote the git hook of soroe at {hook}, executable. It runs {set_aside} first, with the same arguments, and stops the commit with its exit code when it fails.\n"
        ),
    };
    let _ = writeln!(
        text,
        "\nGit runs it before each commit message is edited, also with `--no-verify`. When SOROE_SESSION is set and well formed, and the message was written before the hook, as with `-m`, `-F`, `--amend`, a merge or a cherry-pick, it asks git to add `Soroe-Session: <SOROE_SESSION>` once to the message. Otherwise it does nothing and the commit goes ahead. {GIT_HOOK_WITHOUT_SOROE}\n\n{}",
        indented(HOOK_SCRIPT)
    );
    if directory.inside_working_tree && plan != HookPlan::Unchanged {
        let _ = writeln!(
            text,
            "{} is inside the working tree, as `core.hooksPath` sets it: the files written or moved there are now part of the repository. Commit them, so that everyone who clones it gets the hook.\n",
            directory.shown()
        );
    }
    text.push_str(
        "To remove the hook and put back the one it kept, run `soroe hook uninstall git`.\n",
    );
    Ok(Outcome { text, ok: true })
}

pub fn git_hook_removed(
    removed: Result<GitHookRemoved, GitHookNotChanged>,
) -> Result<Outcome, SourceUnavailable> {
    let GitHookRemoved { directory, plan } = removed.map_err(git_hook_not_changed)?;
    let hook = directory.hook_shown();
    let set_aside = directory.set_aside_shown();
    let mut text = match plan {
        RemovalPlan::NothingInstalled => format!(
            "soroe: {hook} does not exist, so there is no git hook of soroe to remove. Nothing was changed.\n"
        ),
        RemovalPlan::NotSoroes => format!(
            "soroe: {hook} is not the git hook of soroe, so it was left as it is. Nothing was changed.\n"
        ),
        RemovalPlan::Remove => format!("soroe: removed the git hook of soroe, {hook}.\n"),
        RemovalPlan::RemoveAndRestore => {
            format!("soroe: moved {set_aside} back to {hook}, in place of the git hook of soroe.\n")
        }
        RemovalPlan::RestoreSetAside => format!(
            "soroe: {hook} did not exist and {set_aside} did, as an install that stopped half-way leaves them. soroe moved {set_aside} back to {hook}.\n"
        ),
        RemovalPlan::ForgetSecondName => format!(
            "soroe: {set_aside} was a second name of {hook}, as an install that stopped half-way leaves it. soroe removed that second name, and {hook} is as it was.\n"
        ),
    };
    if directory.inside_working_tree
        && matches!(
            plan,
            RemovalPlan::Remove
                | RemovalPlan::RemoveAndRestore
                | RemovalPlan::RestoreSetAside
                | RemovalPlan::ForgetSecondName
        )
    {
        let _ = writeln!(
            text,
            "{} is inside the working tree: commit the change, so that everyone who clones the repository gets it.",
            directory.shown()
        );
    }
    Ok(Outcome { text, ok: true })
}

fn git_hook_not_changed(not_changed: GitHookNotChanged) -> SourceUnavailable {
    SourceUnavailable(match not_changed {
        GitHookNotChanged::Git(error) => format!(
            "cannot find where git keeps the hooks of this repository: {error}. Nothing was written"
        ),
        GitHookNotChanged::Refused {
            directory,
            refusal: HookRefusal::SetAsideNameTaken,
        } => {
            let hook = directory.hook_shown();
            let set_aside = directory.set_aside_shown();
            format!(
                "{set_aside} already exists and {hook} is not the git hook of soroe, so soroe has nowhere to keep the hook that it would replace. Nothing was written. Look at {set_aside}: if it is a hook to keep, merge it into {hook} or move it out of the directory, otherwise delete it, then run the command again"
            )
        }
        GitHookNotChanged::Refused {
            directory,
            refusal: HookRefusal::HookIsNotAFile,
        } => format!(
            "{} is not a file that soroe can read, such as a directory or a symbolic link that leads nowhere, so soroe leaves it. Nothing was written. Move it out of the directory and run the command again",
            directory.hook_shown()
        ),
        GitHookNotChanged::Refused {
            directory,
            refusal: HookRefusal::EditedSoroeHook,
        } => {
            let hook = directory.hook_shown();
            format!(
                "{hook} carries the line `soroe_managed_hook=prepare-commit-msg` of the git hook of soroe, but it is not a script that soroe wrote: someone edited it. soroe leaves it as it is, so that the edit is not lost. Nothing was changed. Compare it with the script that `soroe hook install git` prints, keep what was added somewhere else if it is needed, then delete {hook} and run the command again"
            )
        }
        GitHookNotChanged::Files { error, .. } => error,
    })
}

pub fn git_hook_diagnostic(marked: &Marked) -> Option<String> {
    match marked {
        Marked::Added(_) | Marked::AlreadyThere(_) | Marked::NoSession => None,
        Marked::NotASession(refusal) => Some(format!("no trailer was added: {refusal}")),
        Marked::WrittenAfterTheHook(source) => Some(format!(
            "no trailer was added, since the message comes from {source} and is written after this hook runs"
        )),
        Marked::EmptyMessage => Some(
            "no trailer was added to an empty message, so that git can still refuse it".to_string(),
        ),
        Marked::MoreThanTheTrailer(trailer) => Some(format!(
            "no trailer was added: git was asked to add `{trailer}` and changed more than that line, for instance because a `trailer.<token>.command`, `trailer.<token>.cmd` or `trailer.<token>.key` in the configuration of git adds or renames a trailer, or because git writes the trailers already there in its own form. soroe changes a message by that one line or not at all, so the message was left as it was"
        )),
        Marked::Failed(error) => Some(format!("no trailer was added: {error}")),
    }
}

fn indented(text: &str) -> String {
    text.lines().map(|line| format!("    {line}\n")).collect()
}

pub fn check(report: &Report) -> Outcome {
    if let Some(outcome) = problems(report) {
        return outcome;
    }
    let knowledge = &report.knowledge;
    let mut text = format!(
        "soroe check: {}, {}, {}, {}: no problem\n",
        count(knowledge.decisions().count(), "decision"),
        count(knowledge.scopes().count(), "scope"),
        count(knowledge.gates().count(), "gate"),
        count(knowledge.tickets().count(), "ticket"),
    );
    let without_gate: Vec<&str> = knowledge
        .decisions_without_gate()
        .iter()
        .map(|decision| decision.id.as_str())
        .collect();
    let _ = writeln!(
        text,
        "  decisions in force with no gate: {}{}",
        without_gate.len(),
        listed(&without_gate)
    );
    let never_seen_failing: Vec<&str> = knowledge
        .gates_never_seen_failing()
        .iter()
        .map(|gate| gate.id.as_str())
        .collect();
    let _ = writeln!(
        text,
        "  gates never proven: {}{}",
        never_seen_failing.len(),
        listed(&never_seen_failing)
    );
    Outcome { text, ok: true }
}

pub fn gates(report: &Report) -> Outcome {
    if let Some(outcome) = problems(report) {
        return outcome;
    }
    let knowledge = &report.knowledge;
    let rows: Vec<[String; 3]> = knowledge
        .gates()
        .map(|gate| {
            let enforced: Vec<&str> = gate
                .enforces
                .as_slice()
                .iter()
                .map(|id| id.as_str())
                .collect();
            [
                gate.id.to_string(),
                enforced.join(", "),
                gate.proven.to_string(),
            ]
        })
        .collect();
    let header = ["gate", "enforces", "last seen failing"].map(String::from);
    let mut text = table(&header, &rows);
    let never_seen_failing = knowledge.gates_never_seen_failing().len();
    let _ = match never_seen_failing {
        0 => writeln!(
            text,
            "\nEvery gate has failed at least once on a known violation."
        ),
        _ => writeln!(
            text,
            "\n{} never failed: nothing shows that {} anything.",
            count(never_seen_failing, "gate"),
            if never_seen_failing == 1 {
                "it checks"
            } else {
                "they check"
            },
        ),
    };
    Outcome { text, ok: true }
}

pub fn intent(shortfalls: &[Shortfall]) -> Outcome {
    if shortfalls.is_empty() {
        return Outcome {
            text: "soroe intent: the intent record is complete\n".to_string(),
            ok: true,
        };
    }
    let mut text = String::new();
    for shortfall in shortfalls {
        let _ = writeln!(text, "soroe intent: {}", describe(*shortfall));
    }
    Outcome { text, ok: false }
}

pub fn amendments(review: Result<AmendmentReview, NoAnswer>) -> Result<Outcome, SourceUnavailable> {
    let review = match review {
        Ok(review) => review,
        Err(NoAnswer::KnowledgeHasProblems(findings)) => return Ok(problems_in(&findings)),
        Err(NoAnswer::Unavailable(error)) => return Err(error),
    };
    let not_compared: String = review
        .not_compared
        .iter()
        .map(|file| format!("  not compared: {file}\n"))
        .collect();
    if !review.is_accepted() {
        let mut outcome = problems_in(&review.refused);
        outcome.text.push_str(&not_compared);
        return Ok(outcome);
    }
    let amended: Vec<&str> = review.amended.iter().map(|id| id.as_str()).collect();
    let text = match amended.as_slice() {
        [] => "soroe amendments: this change amends no decision of the main branch\n".to_string(),
        [one] => format!(
            "soroe amendments: {one} is amended, dated and named, and its gates are proven again\n"
        ),
        many => format!(
            "soroe amendments: {} are amended, dated and named, and their gates are proven again\n",
            many.join(", ")
        ),
    };
    Ok(Outcome {
        text: text + &not_compared,
        ok: true,
    })
}

fn describe(shortfall: Shortfall) -> String {
    let state = match shortfall {
        Shortfall::Missing(_) => "missing",
        Shortfall::Empty(_) => "empty",
    };
    format!("section `{}` is {state}", shortfall.section())
}

pub fn board(report: &Report) -> Outcome {
    if let Some(outcome) = problems(report) {
        return outcome;
    }
    let columns: Vec<String> = TicketStatus::IN_BOARD_ORDER
        .into_iter()
        .map(|status| column(status, &report.knowledge.tickets_that_are(status)))
        .collect();
    Outcome {
        text: columns.join("\n"),
        ok: true,
    }
}

fn column(status: TicketStatus, tickets: &[&Ticket]) -> String {
    let mut text = format!("{} ({})\n", status.heading(), tickets.len());
    for ticket in tickets {
        let _ = writeln!(text, "  {}  {}", ticket.id, ticket.title);
    }
    text
}

pub fn contexts(answer: Result<Vec<Context>, NoAnswer>) -> Result<Outcome, SourceUnavailable> {
    match answer {
        Ok(contexts) => {
            let blocks: Vec<String> = contexts.iter().map(context).collect();
            Ok(Outcome {
                text: blocks.join("\n"),
                ok: true,
            })
        }
        Err(NoAnswer::KnowledgeHasProblems(findings)) => Ok(problems_in(&findings)),
        Err(NoAnswer::Unavailable(error)) => Err(error),
    }
}

fn context(context: &Context) -> String {
    let mut text = format!("{}\n", context.path);
    if context.belongs_to_no_scope() {
        let _ = writeln!(text, "  belongs to no scope");
        return text;
    }
    for in_context in &context.scopes {
        let scope = &in_context.scope;
        let _ = writeln!(text, "  {}  {}", scope.id, scope.title);
        if in_context.decisions.is_empty() {
            let _ = writeln!(text, "    no decision in force");
        }
        for decision in &in_context.decisions {
            let _ = writeln!(
                text,
                "    {}  {:<8}  {}",
                decision.id, decision.status, decision.title
            );
        }
    }
    text
}

pub fn ticket_created(
    root: &Path,
    created: Result<Created, TicketNotWritten>,
) -> Result<Outcome, SourceUnavailable> {
    match created {
        Ok(Created { id, path }) => Ok(Outcome {
            text: format!(
                "soroe ticket: {id} created in {}\n",
                root.join(path).display()
            ),
            ok: true,
        }),
        Err(not_written) => not_written_because(not_written),
    }
}

pub fn ticket_status(
    root: &Path,
    recorded: Result<StatusRecorded, TicketNotWritten>,
) -> Result<Outcome, SourceUnavailable> {
    match recorded {
        Ok(StatusRecorded::Written { id, status, path }) => Ok(Outcome {
            text: format!(
                "soroe ticket: {id} is now {status} in {}\n",
                root.join(path).display()
            ),
            ok: true,
        }),
        Ok(StatusRecorded::AlreadySet { id, status }) => Ok(Outcome {
            text: format!("soroe ticket: {id} is already {status}, nothing was written\n"),
            ok: true,
        }),
        Err(not_written) => not_written_because(not_written),
    }
}

fn not_written_because(not_written: TicketNotWritten) -> Result<Outcome, SourceUnavailable> {
    match &not_written {
        TicketNotWritten::KnowledgeHasProblems(findings) => {
            let mut outcome = problems_in(findings);
            outcome
                .text
                .push_str(&format!("soroe ticket: {not_written}\n"));
            Ok(outcome)
        }
        TicketNotWritten::Unavailable(reason) => Err(SourceUnavailable(reason.clone())),
        TicketNotWritten::Refused(_) | TicketNotWritten::NotStorable(_) => Ok(Outcome {
            text: format!("soroe ticket: refused, nothing was written: {not_written}\n"),
            ok: false,
        }),
    }
}

fn problems(report: &Report) -> Option<Outcome> {
    (!report.is_clean()).then(|| problems_in(&report.findings))
}

pub fn problems_in(findings: &[Finding]) -> Outcome {
    let mut text = String::new();
    for finding in findings {
        let _ = writeln!(text, "{finding}");
    }
    let files: BTreeSet<&Path> = findings
        .iter()
        .map(|finding| finding.path.as_path())
        .collect();
    let _ = writeln!(
        text,
        "\nsoroe: {} in {}",
        count(findings.len(), "problem"),
        count(files.len(), "file"),
    );
    Outcome { text, ok: false }
}

fn count(n: usize, noun: &str) -> String {
    match n {
        1 => format!("1 {noun}"),
        _ => format!("{n} {noun}s"),
    }
}

fn listed(ids: &[&str]) -> String {
    match ids {
        [] => String::new(),
        _ => format!(" ({})", ids.join(", ")),
    }
}

fn table(header: &[String; 3], rows: &[[String; 3]]) -> String {
    let mut widths = header.each_ref().map(|cell| cell.chars().count());
    for row in rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.chars().count());
        }
    }
    let mut text = String::new();
    for row in std::iter::once(header).chain(rows) {
        let cells: Vec<String> = row
            .iter()
            .zip(widths)
            .map(|(cell, width)| format!("{cell:<width$}"))
            .collect();
        let _ = writeln!(text, "{}", cells.join("  ").trim_end());
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroe_core::domain::{
        AtLeastOne, ContextScope, Day, Decision, DecisionId, DecisionText, IntentSection, Origin,
        PathPattern, RepositoryPath, Scope, ScopeId, Status, TicketId, TicketText,
    };

    fn ticket(id: &str, title: &str) -> Ticket {
        Ticket {
            id: TicketId::parse(id).unwrap(),
            title: title.to_string(),
            status: TicketStatus::NeedsHuman,
            scope: ScopeId::parse("cross-cutting").unwrap(),
            date: Day::parse("2026-12-21").unwrap(),
            decisions: Vec::new(),
            after: Vec::new(),
            abandoned_for: Vec::new(),
            text: TicketText::default(),
        }
    }

    #[test]
    fn a_column_lists_its_tickets_under_a_counted_heading() {
        let licence = ticket("T-0002", "Choose a licence");
        assert_eq!(
            column(TicketStatus::NeedsHuman, &[&licence]),
            "Needs a human (1)\n  T-0002  Choose a licence\n"
        );
        assert_eq!(column(TicketStatus::Done, &[]), "Done (0)\n");
    }

    #[test]
    fn a_shortfall_names_its_section_and_says_what_is_wrong() {
        assert_eq!(
            describe(Shortfall::Missing(IntentSection::Gates)),
            "section `Gates` is missing"
        );
        assert_eq!(
            describe(Shortfall::Empty(IntentSection::DecisionsApplied)),
            "section `Decisions applied` is empty"
        );
    }

    fn scope(id: &str, title: &str) -> Scope {
        Scope {
            id: ScopeId::parse(id).unwrap(),
            title: title.to_string(),
            owners: AtLeastOne::from_vec(vec![soroe_core::domain::Owner::parse("ana").unwrap()])
                .unwrap(),
            paths: AtLeastOne::from_vec(vec![PathPattern::parse("**").unwrap()]).unwrap(),
            inherits: None,
        }
    }

    #[test]
    fn a_context_lists_each_scope_with_its_decisions_in_force() {
        let decision = Decision {
            id: DecisionId::parse("D-0007").unwrap(),
            title: "Amounts in cents".to_string(),
            status: Status::Proposed,
            scope: ScopeId::parse("billing").unwrap(),
            origin: Origin::Inferred,
            date: Day::parse("2026-12-21").unwrap(),
            amended: None,
            replaces: Vec::new(),
            text: DecisionText::default(),
        };
        let answer = Context {
            path: RepositoryPath::parse("billing/refund.rs").unwrap(),
            scopes: vec![
                ContextScope {
                    scope: scope("billing", "Billing"),
                    decisions: vec![decision],
                },
                ContextScope {
                    scope: scope("cross-cutting", "Cross-cutting"),
                    decisions: Vec::new(),
                },
            ],
        };
        assert_eq!(
            context(&answer),
            "billing/refund.rs\n  billing  Billing\n    D-0007  proposed  Amounts in cents\n  cross-cutting  Cross-cutting\n    no decision in force\n"
        );
    }

    #[test]
    fn a_path_outside_every_scope_says_so() {
        let answer = Context {
            path: RepositoryPath::parse("Cargo.toml").unwrap(),
            scopes: Vec::new(),
        };
        assert_eq!(context(&answer), "Cargo.toml\n  belongs to no scope\n");
    }

    #[test]
    fn pads_a_table_to_its_widest_cells() {
        let header = ["gate", "enforces", "last seen failing"].map(String::from);
        let rows = [["rust-fmt", "D-0019", "never"].map(String::from)];
        assert_eq!(
            table(&header, &rows),
            "gate      enforces  last seen failing\nrust-fmt  D-0019    never\n"
        );
    }
}
