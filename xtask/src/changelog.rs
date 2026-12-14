use crate::util::{self, DynError, repo_root, succeeds, workspace_version};

pub fn run() -> Result<(), DynError> {
    let root = repo_root();
    let tag = format!("v{}", workspace_version()?);
    let tag_ref = format!("refs/tags/{tag}");
    let mut args = vec!["--output", "CHANGELOG.md"];
    if !succeeds("git", &["rev-parse", "-q", "--verify", &tag_ref], &root)? {
        args.extend(["--tag", &tag]);
    }
    util::run("git-cliff", &args, &root)
}
