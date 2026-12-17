# GitGroove 🥁

> El historial de tu git suena. Cada commit es una nota, cada autor un instrumento, cada release un acorde. Determinista, offline, solo lectura del repo.

[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)

## ¿Qué hace?

Lee el historial de git con `git2` y lo convierte en música:

```
$ gitgroove sonify . -o groove.wav
✔ groove.wav · 142 commits → 156 eventos · 71.0s @ 120 BPM
```

| Elemento git | Elemento musical |
|---|---|
| Commit | Nota (pitch según diff neto) |
| Tamaño del diff | Velocity (dinámica) |
| Autor | Instrumento (hash de email → piano/pluck/bass/pad/lead/bell/drum/arp) |
| Tag `v*` | Acorde de tónica (release) |
| Merge commit | Redoble (percusión) |

## Quickstart

```bash
cargo install --path crates/cli

# WAV desde el repo actual
gitgroove sonify . -o groove.wav

# MIDI
gitgroove sonify /ruta/al/repo --format midi -o groove.mid

# Timeline JSON (para web/visualización)
gitgroove timeline . -o timeline.json

# Ver autores e instrumentos asignados
gitgroove authors .
```

## CLI

```
gitgroove sonify [repo] [--format wav|midi] [-o out] [--max-commits N] [--no-merges]
gitgroove timeline [repo] [-o timeline.json] [--max-commits N]
gitgroove authors [repo]
```

## Principios

1. **Solo lectura** — nunca modifica el repo (`Repository::open`).
2. **Determinista** — mismo HEAD ⇒ mismo WAV (byte-idéntico).
3. **Sin red** — todo desde `.git` local, sin GitHub API.

## Desarrollo

```bash
cargo test          # 14 tests
cargo run -p gitgroove-cli -- sonify /ruta/al/repo -o /tmp/groove.wav
```

4 crates: `scan` (git2), `map` (reglas), `compose` (WAV/MIDI/timeline), `cli`.

Ver [PLAN.md](PLAN.md) para roadmap (poster SVG, web con timeline interactiva).

## Licencia

Dual MIT OR Apache-2.0.

---

*Usa `git2` como [readme-ring](../readme-ring). Futuro: `--order=history` en [reporadio](../reporadio) reutiliza este scan.*

### Layout de repos

Este repo depende de los crates de [`codetune`](https://github.com/muisdev/codetune) mediante rutas relativas (`../codetune/crates/...`). Para compilar, clona ambos repos lado a lado:

```bash
git clone https://github.com/muisdev/codetune.git
git clone https://github.com/muisdev/gitgroove.git
cd gitgroove && cargo test --workspace
```

La CI hace lo mismo (checkout de `muisdev/codetune` como directorio hermano).
