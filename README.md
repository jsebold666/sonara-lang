# 🎵 Sonara

A music composition language that compiles to audio.

Write songs as code. Sonara parses a human-readable DSL and renders it directly to `.wav` or `.mp3`.

```
.son  →  Lexer  →  Parser  →  AST  →  Transpiler  →  Audio Engine  →  WAV  →  MP3
```

---

## Install

### Linux / macOS

```bash
./install.sh
```

### Windows

```bat
install.bat
```

The installer sets up all required audio dependencies and adds `sonara` to your `PATH`.

---

## Usage

```bash
sonara build <file.son> [--to=mp3|wav]
```

| Flag | Output | Description |
|------|--------|-------------|
| `--to=mp3` | `output/<name>.mp3` | Render to MP3 (default) |
| `--to=wav` | `output/<name>.wav` | Render to WAV |

**Example:**

```bash
sonara build examples/jingle_bells/jingle_bells.son
# → output/jingle_bells.mp3

sonara build examples/jingle_bells/jingle_bells.son --to=wav
# → output/jingle_bells.wav
```

---

## The DSL

Sonara files use the `.son` extension.

```son
// tempo and scale are global
tempo 120
scale C_major

section verse {
  chords {
    C | Am | F | G
  }

  bass {
    C2 C2 G2 G2
  }

  melody {
    E4 G4 A4 G4
  }

  drums {
    kick snare kick snare
  }
}

section chorus {
  chords {
    F | G | Em | Am
  }

  melody {
    C5 B4 A4 G4
  }
}
```

### Notes

Format: `<pitch>[#|b][d][w|h|e|s|t]<octave>[.stc|.acc|.ten][:<velocity>]`

```
C4          C, octave 4, quarter note (default)
F#3         F sharp, octave 3
Bb4         B flat, octave 4
Cw4         C, octave 4, whole note
Ch4         C, octave 4, half note
Ce4         C, octave 4, eighth note
Cs4         C, octave 4, sixteenth note
Cd4         C, octave 4, dotted quarter (1.5× duration)
Cdh4        C, octave 4, dotted half
R           quarter rest
Re          eighth rest
```

| Duration suffix | Beats |
|-----------------|-------|
| *(none)* | 1.0 — quarter |
| `w` | 4.0 — whole |
| `h` | 2.0 — half |
| `e` | 0.5 — eighth |
| `s` | 0.25 — sixteenth |
| `t` | 0.333 — triplet eighth |
| `d` prefix | 1.5× the base duration |

**Articulations** (suffix after octave):

```
C4.stc      staccato  — sounds 50% of the note's duration
C4.acc      accent    — velocity +20 (capped at 127)
C4.ten      tenuto    — sounds 100% of the note's duration
C4.acc:80   accent with explicit velocity 80
```

**Velocity:**

```
C4:80       quarter C4, velocity 80 (0–127)
```

### Chords

Chords are written by name and separated by `|` (visual only — not a time operator).

```
C       C major
Am      A minor
F#m     F# minor
G7      G dominant 7th
Cmaj7   C major 7th
Dm7     D minor 7th
```

### Drums

```
kick          bass drum (default velocity)
kick:90       bass drum, velocity 90
snare:65      snare, velocity 65
hihat+5ms     hi-hat with 5 ms humanization offset
kick:80+3ms   velocity + timing offset combined
_             rest
```

### Sections

Sections play sequentially. Within a section, all tracks (`chords`, `bass`, `melody`, `drums`) play simultaneously. All blocks are optional.

---

## Example — Jingle Bells

`examples/jingle_bells/jingle_bells.son`:

```son
tempo 120
scale C_major

section verse {
  chords {
    C | C | C | C
    F | F | G | G
  }

  bass {
    C2 C2 C2 C2
    F2 F2 G2 G2
  }

  melody {
    E4 E4 E4
    E4 E4 E4
    E4 G4 C4 D4
    E4
  }

  drums {
    kick snare kick snare
    kick snare kick snare
  }
}
```

```bash
sonara build examples/jingle_bells/jingle_bells.son
# → output/jingle_bells.mp3
```

---

## Architecture

```
src/
  ast.rs            Song, Section, Chord, Note, DrumHit types
  lexer.rs          Tokenizer
  parser.rs         Recursive descent parser
  transpiler.rs     Audio script generator
  transpiler_nrt.rs Audio score generator
  runner.rs         Audio engine and converter process execution
  main.rs           CLI

examples/
  jingle_bells/     Jingle Bells

bin/
  sonara            Pre-compiled binary (Linux/macOS)
  sonara.exe        Pre-compiled binary (Windows)

output/             Generated files (gitignored)
```

---

## Desenvolvimento Local (rodar a partir do código-fonte)

**Setup completo em um comando:**

```bash
./dev-setup.sh
```

O script instala automaticamente Rust, SuperCollider e FFmpeg, compila o projeto e valida os exemplos. Funciona em macOS (Homebrew) e Linux (apt / dnf / pacman).

**Após o setup, fluxo de trabalho:**

```bash
# Após editar qualquer arquivo .rs:
cargo build --release

# Rodar todos os testes unitários:
cargo test

# Validar sintaxe de um .son (sem renderizar):
sonara test examples/asa_branca/asa_branca.son

# Renderizar diretamente com cargo (sem instalar):
cargo run -- build examples/asa_branca/asa_branca.son
cargo run -- play  examples/asa_branca/asa_branca.son
cargo run -- test  examples/asa_branca/asa_branca.son
```

## Building from Source (manual)

Requires [Rust](https://rustup.rs).

```bash
cargo build --release

# Copy to bin/ for distribution
cp target/release/sonara bin/sonara
```

---

## Dependencies

| Tool | Purpose |
|------|---------|
| Audio engine | Synthesis and rendering |
| ffmpeg | WAV → MP3 conversion |

---

## License

Apache 2.0
