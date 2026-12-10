#[path = "support/root.rs"]
mod support;
use std::{fs, path::Path};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn inspect(file: &Path) -> Result<()> {
    let content = fs::read_to_string(file)?;
    for (start, end) in [("](", ")"), ("src=\"", "\""), ("href=\"", "\"")] {
        for tail in content.split(start).skip(1) {
            let Some(link) = tail.split(end).next() else {
                continue;
            };
            if link.starts_with("http")
                || link.starts_with('#')
                || link.contains('$')
                || link.contains('<')
            {
                continue;
            }
            let path = link.split('#').next().unwrap_or_default();
            assert!(
                file.parent().unwrap().join(path).exists(),
                "{} -> {link}",
                file.display()
            );
        }
    }
    Ok(())
}
fn walk(dir: &Path) -> Result<()> {
    for item in fs::read_dir(dir)? {
        let path = item?.path();
        if path.is_dir() {
            walk(&path)?;
        } else if path.extension().is_some_and(|s| s == "md") {
            inspect(&path)?;
        }
    }
    Ok(())
}
#[test]
fn all_skill_readme_and_reference_links_exist() -> Result<()> {
    let root = support::root();
    inspect(&root.join("README.md"))?;
    inspect(&root.join("SKILL.md"))?;
    walk(&root.join("references"))?;
    Ok(())
}
