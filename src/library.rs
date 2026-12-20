use std::path::{Path, PathBuf};

// globaset + walkdir is much better. Glob is extremely simplistic and has rough edges
pub fn collect_media(root: &Path) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let mut builder = globset::GlobSetBuilder::new();
    for pat in ["*.mp3", "*.flac", "*.ogg", "*.m4a", "*.opus"] {
        builder.add(globset::Glob::new(pat)?);
    }
    let set = builder.build()?;

    let mut matches = Vec::new();

    let walker = walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| {
            let is_ignored = matches!(
                entry.file_name().to_str(),
                Some(".git" | "node_modules" | "target" | ".cache")
            );

            return !is_ignored;
        });

    for entry in walker {
        let entry = entry?;
        if entry.file_type().is_file() && set.is_match(entry.path()) {
            matches.push(entry.into_path());
        }
    }

    matches.sort();
    Ok(matches)
}
