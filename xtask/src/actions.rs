use clap::Subcommand;

use crate::util::{DynError, capture, repo_root, run, succeeds};

#[derive(Subcommand)]
pub enum ActionsCmd {
    #[command(
        about = "Verify `.github/workflows/actions.lock` covers every workflow without writing anything"
    )]
    Lint,
    #[command(about = "Onboard new workflows and actions into `.github/workflows/actions.lock`")]
    Lock {
        #[arg(
            long,
            help = "Re-resolve every ref and advance moved ones to their current SHA"
        )]
        relock: bool,
    },
}

pub fn run_actions(cmd: ActionsCmd) -> Result<(), DynError> {
    let root = repo_root();
    if !succeeds("gh", &["--version"], &root).unwrap_or(false) {
        return Err("`gh` is required".into());
    }
    if !capture("gh", &["extension", "list"], &root)?.contains("gh-actions-lock") {
        return Err(
            "`gh actions-lock` is required: gh extension install github/gh-actions-lock".into(),
        );
    }
    match cmd {
        ActionsCmd::Lint => run(
            "gh",
            &["actions-lock", "--verify", "--no-interactive"],
            &root,
        ),
        ActionsCmd::Lock { relock } => {
            let mut args = vec!["actions-lock", "--no-interactive"];
            if relock {
                args.push("--relock");
            }
            run("gh", &args, &root)
        }
    }
}
