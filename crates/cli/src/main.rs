use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "gitgroove",
    version,
    about = "Historial de git → música. Cada commit es una nota. Determinista y offline."
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Genera WAV/MIDI desde el historial del repo
    Sonify {
        /// Ruta al repo (default: .)
        #[arg(default_value = ".")]
        repo: PathBuf,
        /// Formato de salida
        #[arg(long, default_value = "wav")]
        format: String,
        /// Archivo de salida
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// nº máximo de commits
        #[arg(long)]
        max_commits: Option<usize>,
        /// excluir merges
        #[arg(long)]
        no_merges: bool,
    },
    /// Dump JSON de la timeline (commits + eventos musicales)
    Timeline {
        #[arg(default_value = ".")]
        repo: PathBuf,
        #[arg(short, long)]
        out: Option<PathBuf>,
        #[arg(long)]
        max_commits: Option<usize>,
    },
    /// Lista autores y su instrumento asignado
    Authors {
        #[arg(default_value = ".")]
        repo: PathBuf,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Sonify {
            repo,
            format,
            out,
            max_commits,
            no_merges,
        } => {
            let opts = gitgroove_scan::ScanOptions {
                max_commits,
                no_merges,
                ..Default::default()
            };
            let events = gitgroove_scan::scan(&repo, &opts)
                .with_context(|| format!("escaneando {}", repo.display()))?;
            if events.is_empty() {
                anyhow::bail!("no se encontraron commits en {}", repo.display());
            }
            let music =
                gitgroove_map::map_events(&events, gitgroove_map::default_beats_per_commit());
            let out_path = out.unwrap_or_else(|| PathBuf::from(format!("gitgroove.{format}")));
            match format.as_str() {
                "wav" => {
                    let samples = gitgroove_compose::render_wav(&music);
                    gitgroove_compose::write_wav(&out_path, &samples)
                        .with_context(|| format!("escribiendo {}", out_path.display()))?;
                }
                "midi" | "mid" => {
                    gitgroove_compose::write_midi(&out_path, &music)
                        .with_context(|| format!("escribiendo {}", out_path.display()))?;
                }
                other => anyhow::bail!("formato no soportado: {other} (usa wav o midi)"),
            }
            eprintln!(
                "✔ {} · {} commits → {} eventos musicales · {:.1}s @ 120 BPM",
                out_path.display(),
                events.len(),
                music.len(),
                music
                    .iter()
                    .map(|m| m.start_beat + m.dur_beats)
                    .fold(0.0, f64::max)
                    * 0.5,
            );
        }
        Cmd::Timeline {
            repo,
            out,
            max_commits,
        } => {
            let opts = gitgroove_scan::ScanOptions {
                max_commits,
                ..Default::default()
            };
            let events = gitgroove_scan::scan(&repo, &opts)?;
            let music =
                gitgroove_map::map_events(&events, gitgroove_map::default_beats_per_commit());
            let timeline = gitgroove_compose::build_timeline(&music, &events);
            let json = serde_json::to_string_pretty(&timeline)?;
            let wrote_file = out.is_some();
            match &out {
                Some(p) => std::fs::write(p, &json)?,
                None => println!("{json}"),
            }
            if wrote_file {
                eprintln!(
                    "✔ timeline: {} commits, {} eventos",
                    events.len(),
                    music.len()
                );
            }
        }
        Cmd::Authors { repo } => {
            let events = gitgroove_scan::scan(&repo, &gitgroove_scan::ScanOptions::default())?;
            let mut authors: std::collections::HashMap<String, (String, usize)> =
                std::collections::HashMap::new();
            for e in &events {
                let entry = authors
                    .entry(e.email.clone())
                    .or_insert((e.author.clone(), 0));
                entry.1 += 1;
            }
            let mut list: Vec<_> = authors.into_iter().collect();
            list.sort_by(|a, b| b.1 .1.cmp(&a.1 .1));
            println!("Autores en {}:", repo.display());
            for (email, (name, count)) in list {
                let idx = gitgroove_scan::author_instrument_index(
                    &email,
                    gitgroove_map::INSTRUMENTS.len(),
                );
                println!(
                    "  {name} <{email}> — {} commits → {}",
                    count,
                    gitgroove_map::INSTRUMENTS[idx]
                );
            }
        }
    }
    Ok(())
}
