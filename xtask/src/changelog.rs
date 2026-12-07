use crate::util::{DynError, repo_root, run, succeeds, workspace_version};

pub fn run_changelog() -> Result<(), DynError> {
    let root = repo_root();
    let tag = format!("v{}", workspace_version()?);
    let tag_ref = format!("refs/tags/{tag}");
    let mut args = vec!["--output", "CHANGELOG.md"];
    if !succeeds("git", &["rev-parse", "-q", "--verify", &tag_ref], &root)? {
        args.extend(["--tag", &tag]);
    }
    run("git-cliff", &args, &root)
}
