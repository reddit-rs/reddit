//! The `reddit` command: one archive run per target, progress on stderr and
//! the final summary on stdout.

mod cli;
mod logger;

use anyhow::{Result, bail};
use clap::Parser;
use cli::Cli;
use reddit::{Error, MediaReport, Summary};

#[tokio::main]
async fn main() -> Result<()> {
    logger::init();
    let configs = Cli::parse().configs()?;
    let count = configs.len();
    let mut summaries = Vec::with_capacity(count);
    let mut failures = Vec::new();

    for (i, config) in configs.iter().enumerate() {
        if count > 1 {
            eprintln!("\n=== {} ({}/{count}) ===", config.target, i + 1);
        }
        match reddit::run(config).await {
            Ok(summary) => summaries.push(summary),
            Err(e) => failures.push((&config.target, anyhow::Error::new(e))),
        }
    }

    println!("{}", describe(&summaries));
    for (target, error) in &failures {
        eprintln!("error: {target}: {error:#}");
        if let Some(Error::AccessDenied { .. }) = error.downcast_ref() {
            eprintln!("hint: pass --cookies from a signed-in browser (and its --user-agent)");
        }
    }
    if !failures.is_empty() {
        bail!("{} of {count} archive(s) failed", failures.len());
    }
    Ok(())
}

fn describe(summaries: &[Summary]) -> String {
    let posts: usize = summaries.iter().map(|s| s.posts).sum();
    let new: usize = summaries.iter().map(|s| s.posts_new).sum();
    let mut media = MediaReport::default();
    for summary in summaries {
        media += summary.media;
    }
    let notes: Vec<String> = [
        (media.converted, "converted"),
        (media.resized, "resized"),
        (media.skipped, "skipped as too small"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, label)| format!("{count} {label}"))
    .collect();
    let notes = if notes.is_empty() {
        String::new()
    } else {
        format!(" [{}]", notes.join(", "))
    };
    format!(
        "done: {posts} posts ({new} new) | media: {} downloaded, {} cached, {} failed{notes}",
        media.downloaded, media.cached, media.failed
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summaries_add_up_and_mention_only_relevant_counters() {
        let summary = Summary {
            posts: 3,
            posts_new: 1,
            media: MediaReport {
                downloaded: 2,
                resized: 1,
                ..MediaReport::default()
            },
        };
        assert_eq!(
            describe(&[summary, summary]),
            "done: 6 posts (2 new) | media: 4 downloaded, 0 cached, 0 failed [2 resized]"
        );
    }
}
