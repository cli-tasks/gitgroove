//! `gitgroove-map`: convierte `CommitEvent` en `MusicEvent` determinista.
//!
//! Reglas por capas (estilo codetune):
//! 1. Tag `v*` → acorde de resolución (tónica).
//! 2. Merge commit → redoble (ruido).
//! 3. Autor → instrumento (hash de email).
//! 4. Tamaño del diff → dinámica (velocity) y altura (pitch).

use gitgroove_scan::{author_instrument_index, CommitEvent};
use serde::{Deserialize, Serialize};

/// Instrumento asignado a un autor.
pub const INSTRUMENTS: [&str; 8] = [
    "piano", "pluck", "bass", "pad", "lead", "bell", "drum", "arp",
];

/// Evento musical derivado de un commit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MusicEvent {
    /// Tiempo en beats desde el inicio.
    pub start_beat: f64,
    /// Duración en beats.
    pub dur_beats: f64,
    /// Nota MIDI (0 = no aplica, ej: percusión).
    pub midi: u8,
    /// Velocity 0..127.
    pub velocity: u8,
    /// Instrumento (índice en INSTRUMENTS).
    pub instrument: usize,
    /// ¿Es un acorde de release (tag)?
    pub is_release: bool,
    /// ¿Es un merge (redoble)?
    pub is_merge: bool,
    /// Hash del commit (para trazabilidad).
    pub commit_hash: String,
}

/// Escala menor pentatónica sobre La3.
const SCALE: [u8; 10] = [57, 60, 62, 64, 67, 69, 72, 74, 76, 79];

/// Mapea una lista de commits a eventos musicales.
pub fn map_events(events: &[CommitEvent], beats_per_commit: f64) -> Vec<MusicEvent> {
    let mut out = Vec::with_capacity(events.len() * 2);
    let mut beat = 0.0;

    for ev in events {
        let instrument = author_instrument_index(&ev.email, INSTRUMENTS.len());

        // Tag v* → acorde de tónica
        let is_release = ev.tags.iter().any(|t| t.starts_with('v'));
        if is_release {
            for m in [57u8, 60, 64] {
                out.push(MusicEvent {
                    start_beat: beat,
                    dur_beats: 4.0,
                    midi: m,
                    velocity: 100,
                    instrument,
                    is_release: true,
                    is_merge: false,
                    commit_hash: ev.hash.clone(),
                });
            }
            beat += 4.0;
            continue;
        }

        // Merge → redoble (midi 0 = percusión)
        if ev.is_merge {
            out.push(MusicEvent {
                start_beat: beat,
                dur_beats: 0.5,
                midi: 0,
                velocity: 90,
                instrument: 6, // drum
                is_release: false,
                is_merge: true,
                commit_hash: ev.hash.clone(),
            });
            beat += 0.5;
            continue;
        }

        // Commit normal: pitch según diff neto, velocity según tamaño
        let net = ev.added as i64 - ev.deleted as i64;
        let total = (ev.added + ev.deleted).max(1);
        // índice en escala: más líneas añadidas → más agudo
        let scale_idx = ((net.max(0) as usize) + (total / 10)) % SCALE.len();
        let midi = SCALE[scale_idx];
        let velocity = (40 + (total.min(200) as f64 * 0.4) as u8).min(127);
        // duración: archivos tocados → más largo
        let dur = (beats_per_commit * (0.5 + ev.files.min(20) as f64 * 0.1)).max(0.25);

        out.push(MusicEvent {
            start_beat: beat,
            dur_beats: dur,
            midi,
            velocity,
            instrument,
            is_release: false,
            is_merge: false,
            commit_hash: ev.hash.clone(),
        });
        beat += beats_per_commit;
    }

    out
}

/// Reglas TOML opcional (para futuras versiones; v1 usa defaults embebidos).
#[derive(Debug, Deserialize)]
pub struct MapRules {
    pub beats_per_commit: Option<f64>,
}

pub fn default_beats_per_commit() -> f64 {
    0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(msg: &str, added: usize, deleted: usize, tags: Vec<&str>) -> CommitEvent {
        CommitEvent {
            hash: "abc12345".into(),
            author: "A".into(),
            email: "a@b.co".into(),
            ts: 0,
            message: msg.into(),
            added,
            deleted,
            files: 1,
            is_merge: false,
            tags: tags.into_iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn release_produces_chord() {
        let events = vec![ev("release", 0, 0, vec!["v1.0.0"])];
        let music = map_events(&events, 0.5);
        assert_eq!(music.len(), 3); // acorde de 3 notas
        assert!(music.iter().all(|m| m.is_release));
    }

    #[test]
    fn merge_produces_drum() {
        let mut e = ev("merge", 0, 0, vec![]);
        e.is_merge = true;
        let music = map_events(&[e], 0.5);
        assert_eq!(music.len(), 1);
        assert!(music[0].is_merge);
        assert_eq!(music[0].midi, 0);
    }

    #[test]
    fn deterministic() {
        let events = vec![ev("feat: x", 10, 2, vec![]), ev("fix: y", 1, 5, vec![])];
        let a = map_events(&events, 0.5);
        let b = map_events(&events, 0.5);
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(b.iter()) {
            assert_eq!(x.midi, y.midi);
            assert_eq!(x.velocity, y.velocity);
            assert_eq!(x.start_beat, y.start_beat);
        }
    }
}
