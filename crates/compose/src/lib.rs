//! `gitgroove-compose`: eventos musicales → WAV / MIDI / timeline JSON.
//!
//! Síntesis propia ligera (igual que changelogchime): seno + parciales,
//! envolvente ADSR simple. Determinista byte a byte.

use gitgroove_map::MusicEvent;
use gitgroove_scan::CommitEvent;
use serde::Serialize;

const SR: u32 = 44_100;
const TEMPO_BPM: f64 = 120.0;

/// Timeline JSON para la web.
#[derive(Debug, Serialize)]
pub struct Timeline {
    pub tempo_bpm: f64,
    pub total_beats: f64,
    pub events: Vec<TimelineEntry>,
    pub commits: Vec<CommitSummary>,
}

#[derive(Debug, Serialize)]
pub struct TimelineEntry {
    pub start_beat: f64,
    pub dur_beats: f64,
    pub midi: u8,
    pub velocity: u8,
    pub instrument: String,
    pub commit_hash: String,
}

#[derive(Debug, Serialize)]
pub struct CommitSummary {
    pub hash: String,
    pub message: String,
    pub author: String,
    pub added: usize,
    pub deleted: usize,
    pub tags: Vec<String>,
}

pub fn build_timeline(music: &[MusicEvent], commits: &[CommitEvent]) -> Timeline {
    let instruments = gitgroove_map::INSTRUMENTS;
    let total = music
        .iter()
        .map(|m| m.start_beat + m.dur_beats)
        .fold(0.0, f64::max);
    Timeline {
        tempo_bpm: TEMPO_BPM,
        total_beats: total,
        events: music
            .iter()
            .map(|m| TimelineEntry {
                start_beat: m.start_beat,
                dur_beats: m.dur_beats,
                midi: m.midi,
                velocity: m.velocity,
                instrument: instruments
                    .get(m.instrument)
                    .unwrap_or(&"piano")
                    .to_string(),
                commit_hash: m.commit_hash.clone(),
            })
            .collect(),
        commits: commits
            .iter()
            .map(|c| CommitSummary {
                hash: c.hash.clone(),
                message: c.message.clone(),
                author: c.author.clone(),
                added: c.added,
                deleted: c.deleted,
                tags: c.tags.clone(),
            })
            .collect(),
    }
}

/// Renderiza a PCM 16-bit mono.
pub fn render_wav(music: &[MusicEvent]) -> Vec<i16> {
    let sec_per_beat = 60.0 / TEMPO_BPM;
    let total_beats = music
        .iter()
        .map(|m| m.start_beat + m.dur_beats)
        .fold(0.0, f64::max);
    let total_sec = total_beats * sec_per_beat + 0.5;
    let n = (total_sec * SR as f64) as usize;
    let mut buf = vec![0f32; n];

    for m in music {
        if m.is_merge {
            // redoble: ruido blanco filtrado simple
            let start = (m.start_beat * sec_per_beat * SR as f64) as usize;
            let dur = (m.dur_beats * sec_per_beat + 0.1) * SR as f64;
            let end = ((start as f64 + dur) as usize).min(n);
            let mut seed = m
                .commit_hash
                .bytes()
                .fold(0u32, |a, b| a.wrapping_add(b as u32));
            for (n, sample) in buf[start..end].iter_mut().enumerate() {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = ((seed >> 16) as f32 / 32768.0) - 1.0;
                let t = n as f32 / SR as f32;
                let env = (-t * 8.0).exp();
                *sample += noise * env * 0.3 * (m.velocity as f32 / 127.0);
            }
            continue;
        }
        let freq = midi_to_freq(m.midi);
        let start = (m.start_beat * sec_per_beat * SR as f64) as usize;
        let dur = m.dur_beats * sec_per_beat + 0.15;
        let end = ((start as f64 + dur * SR as f64) as usize).min(n);
        let vel = m.velocity as f32 / 127.0;
        for (n, sample) in buf[start..end].iter_mut().enumerate() {
            let t = n as f32 / SR as f32;
            let env = envelope(t, dur as f32);
            // timbre según instrumento
            let wave = match m.instrument {
                0 | 4 => (2.0 * std::f32::consts::PI * freq * t).sin(), // piano/lead: seno
                1 => {
                    // pluck: seno con decaimiento rápido
                    let w = 2.0 * std::f32::consts::PI * freq * t;
                    w.sin() * (-t * 4.0).exp()
                }
                2 => {
                    // bass: seno grave
                    (2.0 * std::f32::consts::PI * freq * t).sin() * 0.8
                }
                3 => {
                    // pad: suma de senos
                    let w = 2.0 * std::f32::consts::PI * freq * t;
                    w.sin() * 0.5 + (2.0 * w).sin() * 0.2
                }
                5 => {
                    // bell
                    let w = 2.0 * std::f32::consts::PI * freq * t;
                    (w.sin() * 0.6 + (2.7 * w).sin() * 0.25) * (-t * 2.0).exp()
                }
                7 => {
                    // arp
                    let w = 2.0 * std::f32::consts::PI * freq * t;
                    (w.sin() + (3.0 * w).sin() * 0.3) * 0.5
                }
                _ => (2.0 * std::f32::consts::PI * freq * t).sin(),
            };
            *sample += wave * env * vel * 0.4;
        }
    }

    // soft-clip + fade out
    let fade = (0.3 * SR as f32) as usize;
    buf.iter()
        .enumerate()
        .map(|(i, s)| {
            let tail = if i + fade > n {
                (n - i) as f32 / fade as f32
            } else {
                1.0
            };
            (s.tanh() * tail * i16::MAX as f32) as i16
        })
        .collect()
}

pub fn write_wav(path: &std::path::Path, samples: &[i16]) -> Result<(), hound::Error> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: SR,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec)?;
    for &s in samples {
        w.write_sample(s)?;
    }
    w.finalize()
}

/// Escribe MIDI estándar.
pub fn write_midi(path: &std::path::Path, music: &[MusicEvent]) -> Result<(), std::io::Error> {
    use midly::num::{u15, u24, u28, u4, u7};
    use midly::{
        Format, Header, MetaMessage, MidiMessage, Smf, Timing, Track, TrackEvent, TrackEventKind,
    };

    const PPQ: u16 = 480;
    let mut track: Track = Vec::new();
    let micros = (60_000_000.0 / TEMPO_BPM) as u32;
    track.push(TrackEvent {
        delta: u28::from(0u32),
        kind: TrackEventKind::Meta(MetaMessage::Tempo(u24::from(micros))),
    });

    let mut events: Vec<(u32, u8, bool)> = Vec::new();
    for m in music {
        if m.is_merge {
            // nota de percusión (38 = snare)
            let start = (m.start_beat * PPQ as f64) as u32;
            events.push((start, 38, true));
            events.push((start + PPQ as u32 / 4, 38, false));
            continue;
        }
        let start = (m.start_beat * PPQ as f64) as u32;
        let end = start + (m.dur_beats * PPQ as f64) as u32;
        events.push((start, m.midi, true));
        events.push((end, m.midi, false));
    }
    events.sort_by_key(|e| (e.0, e.2));

    let mut last = 0u32;
    for (tick, midi, on) in events {
        let delta = tick.saturating_sub(last);
        last = tick;
        track.push(TrackEvent {
            delta: u28::from(delta),
            kind: TrackEventKind::Midi {
                channel: u4::from(0),
                message: if on {
                    MidiMessage::NoteOn {
                        key: u7::from(midi),
                        vel: u7::from(if on { 100 } else { 0 }),
                    }
                } else {
                    MidiMessage::NoteOff {
                        key: u7::from(midi),
                        vel: u7::from(0),
                    }
                },
            },
        });
    }
    track.push(TrackEvent {
        delta: u28::from(0u32),
        kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
    });

    let header = Header {
        format: Format::SingleTrack,
        timing: Timing::Metrical(u15::from(PPQ)),
    };
    Smf {
        header,
        tracks: vec![track],
    }
    .save(path)
}

fn midi_to_freq(m: u8) -> f32 {
    440.0 * 2f32.powf((m as f32 - 69.0) / 12.0)
}

fn envelope(t: f32, dur: f32) -> f32 {
    let attack = 0.01;
    let release = 0.1;
    if t < attack {
        t / attack
    } else if t > dur - release {
        ((dur - t) / release).max(0.0)
    } else {
        0.8
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitgroove_map::map_events;

    fn ev(msg: &str) -> CommitEvent {
        CommitEvent {
            hash: "deadbeef".into(),
            author: "A".into(),
            email: "a@b.co".into(),
            ts: 1000,
            message: msg.into(),
            added: 10,
            deleted: 2,
            files: 3,
            is_merge: false,
            tags: vec![],
        }
    }

    #[test]
    fn wav_is_deterministic() {
        let events = vec![ev("feat: x"), ev("fix: y")];
        let music = map_events(&events, 0.5);
        let a = render_wav(&music);
        let b = render_wav(&music);
        assert_eq!(a, b);
    }

    #[test]
    fn wav_has_samples() {
        let events = vec![ev("feat: x")];
        let music = map_events(&events, 0.5);
        let wav = render_wav(&music);
        assert!(wav.len() > 1000);
        assert!(wav.iter().any(|&s| s != 0));
    }

    #[test]
    fn timeline_json_serializable() {
        let events = vec![ev("feat: x")];
        let music = map_events(&events, 0.5);
        let tl = build_timeline(&music, &events);
        let json = serde_json::to_string(&tl).unwrap();
        assert!(json.contains("deadbeef"));
        assert!(json.contains("tempo_bpm"));
    }
}
