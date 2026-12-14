use clap::Subcommand;

use crate::util::{self, DynError, capture, on_path, repo_root};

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

pub fn run(cmd: ActionsCmd) -> Result<(), DynError> {
    let root = repo_root();
    if !on_path("gh") {
        return Err("`gh` is required".into());
    }
    if !capture("gh", &["extension", "list"], &root)?.contains("gh-actions-lock") {
        return Err(
            "`gh actions-lock` is required: gh extension install github/gh-actions-lock".into(),
        );
    }
    match cmd {
        ActionsCmd::Lint => util::run(
            "gh",
            &["actions-lock", "--verify", "--no-interactive"],
            &root,
        ),
        ActionsCmd::Lock { relock } => {
            let mut args = vec!["actions-lock", "--no-interactive"];
            if relock {
                args.push("--relock");
            }
            util::run("gh", &args, &root)
        }
    }
}
