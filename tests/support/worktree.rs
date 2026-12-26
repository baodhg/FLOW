use std::fs;
use std::path::Path;

pub const QUOTE: &str = "fn renew() { alpha() }";

pub fn populate(root: &Path, tree: &Path) -> std::io::Result<()> {
    fs::write(root.join("loan.rs"), "fn renew() { primary() }")?;
    fs::write(tree.join("loan.rs"), QUOTE)?;
    fs::write(tree.join(".env"), "renew=forbidden")
}
