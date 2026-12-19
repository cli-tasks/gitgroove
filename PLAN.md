# GitGroove — PLAN.md

- **Estado:** v0.1.0 — Fase 0-1 completadas ✅ (2026-12-13)
- **Base:** derivado de `codetune` (misma filosofía y stack)
- **Carpeta:** `/home/victor/muis/gitgroove/`

## 1. Resumen

GitGroove convierte el **historial de git** en una pieza musical: cada commit es un evento rítmico/melódico, el tamaño del diff define la dinámica, el autor define el timbre, y los tags marcan "estribillos". Determinista, offline, sobre repos locales (sin API de GitHub). La banda sonora de cómo se construyó un proyecto.

## 2. Estado actual (2026-12-19, verificado)

| Componente | Estado |
|---|---|
| PLAN.md | ✅ Mejorado |
| Workspace Cargo (4 crates) | ✅ Completo |
| `gitgroove-scan` (git2 revwalk + diff stats + tags) | ✅ Completo |
| `gitgroove-map` (8 instrumentos, release→acorde, merge→drum) | ✅ Completo |
| `gitgroove-compose` (WAV síntesis propia + MIDI + timeline JSON) | ✅ Completo |
| CLI `sonify/timeline/authors` | ✅ Completo |
| Tests (18 pasando, incl. determinismo WAV) | ✅ Completo |
| README.md | ✅ Completo |
| Poster SVG | ⏳ Fase 2 |
| Web (timeline interactiva) | ⏳ Fase 3 |

## 3. Problema / oportunidad

Los repos cuentan su historia en logs secos. Visualizarla (git log --graph) es útil pero frío; nadie ofrece una escucha narrativa del proceso creativo. Casos: charlas, onboarding, retrospectivas, arte generativo.

## 4. Objetivos

- Leer historia con `git2` (libgit2): revwalk, diff por commit, stats, autor, timestamp, tags.
- Mapear: commit → evento; líneas añadidas → pitch ascendente; borradas → descendente; autor → instrumento; tag → acorde; merge → redoble.
- Salida: WAV (síntesis codetune), MIDI, timeline interactivo en web.
- Rangos: `--since`, `--until`, `--branch`, `--path`.

### No objetivos
- No análisis de calidad de código.
- No requiere red (nada de GitHub API en v1).
- No reescribe historia (solo lectura).

## 5. Principios

1. Solo lectura del repo (`Repository::open`, nunca escribe refs).
2. Determinista: mismo HEAD + mismas reglas ⇒ mismo audio.
3. Sin red: todo desde `.git` local.

## 6. Arquitectura

```
repo/.git ──▶ gitgroove-scan (git2: revwalk + diff stats)
                 │  Vec<CommitEvent { hash, author, ts, add, del, files, tags }>
                 ▼
          gitgroove-map (reglas TOML: autor→timbre, tamaño→dinámica, tag→forma)
                 │
                 ▼
          gitgroove-compose (línea temporal → eventos musicales)
                 │
        ┌────────┼──────────┬─────────────┐
        ▼        ▼          ▼             ▼
     WAV      MIDI    timeline.json   SVG poster
```

Crates: `scan`, `map`, `compose`, `cli`, `server`. Reutiliza `codetune-synth`/`codetune-theory` por path dep.

## 7. Roadmap detallado

### ✅ Fase 0 — Scan (completada)
- [x] **T001** Workspace + `git2` vendored-libgit2
- [x] **T002** `gitgroove-scan`: revwalk + diff stats + tags → `Vec<CommitEvent>`
- [x] **T003** Timeline JSON
- [x] **T004** Tests con repo fixture temporal

### ✅ Fase 1 — Compose + CLI (completada)
- [x] **T005** `gitgroove-map`: autor→instrumento (hash email), tag→acorde, merge→drum
- [x] **T006** `gitgroove-compose`: cuantización a beats, WAV síntesis propia
- [x] **T007** MIDI vía `midly` + timeline JSON
- [x] **T008** CLI: `sonify`, `timeline`, `authors`
- [x] **T009** Test determinismo WAV (byte-idéntico)

### 📋 Fase 2 — Poster
- [ ] **T010** SVG poster: árbol de commits + arco de dinámica
- [ ] **T011** Export PNG vía resvg

### 📋 Fase 3 — Web
- [ ] **T012** Servidor Axum: `POST /api/analyze`, `GET /api/render`, `GET /api/timeline`
- [ ] **T013** Web: timeline canvas zoomable, hover/click en commits, reproductor
- [ ] **T014** Virtualización para ≥ 5 000 commits sin jank

### 📋 Fase 4 — Polish
- [x] **T015** README, docs
- [ ] Docker opcional (no implementado)

## 8. Stack

| Pieza | Elección |
|---|---|
| Acceso a git | `git2` (bindings libgit2, feature `vendored-libgit2`) |
| Síntesis | `codetune-synth` + `codetune-theory` (path dep) |
| MIDI | `midly` 0.5 |
| Reglas | TOML (`toml` 0.8) |
| Poster SVG | generación propia + `resvg` → PNG |
| CLI | `clap` 4 |
| Web | React 19 + Vite + Tailwind 4 + wavesurfer.js |
| Servidor | `axum` 0.8 + `tokio` 1 |

## 9. Estructura de archivos objetivo

```
gitgroove/
├── Cargo.toml
├── crates/
│   ├── scan/       # git2 revwalk + stats
│   ├── map/        # reglas TOML
│   ├── compose/    # línea temporal → música
│   ├── cli/
│   └── server/
├── rules/
│   └── default.toml
├── examples/
├── web/
└── PLAN.md
```

## 10. Dependencias con otros proyectos muis

| Proyecto | Relación |
|---|---|
| `codetune` | **Path-dep**: `codetune-synth` + `codetune-theory` |
| `readme-ring` | Ambos usan `git2` para leer el repo; readme-ring para métricas visuales, gitgroove para historia sonora |
| `reporadio` | Futuro: `--order=history` en reporadio usa gitgroove-scan |

## 11. Definition of Done (v0.1.0)

- [x] `gitgroove sonify` sobre codetune produce WAV reproducible (hash idéntico)
- [ ] Timeline web navegable con ≥ 5 000 commits sin jank
- [ ] Póster SVG legible a 300 DPI en A3
- [x] `cargo test` ≥ 6 tests (incluye repo fixture temporal)

## 12. Riesgos

- Repos enormes (100k commits) → muestreo determinista `--max-events`.
- Diffs binarios → percusión neutra.
- Merge commits ruidosos → `--no-merges`.
- libgit2 en Docker → feature `vendored-libgit2`.

## 13. Referencias

- git2-rs: https://docs.rs/git2
- Pro Git: https://git-scm.com/book
- Base: `/home/victor/muis/codetune`
