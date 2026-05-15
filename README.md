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

**Tuplets (melody / bass):** `num:den[ … ]` — **num** **slots** spanning **den** quarter-note beats (integer or decimal, e.g. `5:2.5`). Each slot is either a note (or chord of durations via `*` repeat, e.g. `Ce4*2` for two eighths in one slot) or a **nested** tuplet `nsub:dsub[ … ]` that fills one slot. Time is split across slots in proportion to their **notated** durations (quarter = 1, whole = 4, etc.); within a slot, time splits across inner notes the same way. Example: `3:2[ C4 D4 E4 ]` is a triplet in two beats (equal slots → each 2/3 beat). Example: `3:2[ Cw4 Ce4 Ce4 ]` uses proportional weights (whole vs eighths). **Shorthand** when the tuplet is only repeated identical notes: `3:2[ C4*3 ]` matches `3:2[ C4 C4 C4 ]`. Nested: `3:2[ 5:4[ C4 D4 E4 F4 G4 ] C4 C4 ]`.

**Ties:** suffix **`^`** after the note (before `+Nms` if both), or a standalone **`=`** between notes: `C4^ C4` or `C4 = C4` → one attack, duration of both (same pitch and octave). `C4^+10ms` is valid; `C4+10ms^` is not. Rests cannot tie.

### Notes

Format: `<pitch>[#|b][d][w|h|e|s|t|tq|ts]<octave>[.stc|.acc|.ten][:<velocity>][^][+Nms]`

The `+Nms` suffix (if used) comes after an optional `^` tie marker: write `C4^+12ms`, not `C4+12ms^`. It shifts onset in milliseconds; grid spacing still follows the written duration (or tuplet slot).

```
C4          C, octave 4, quarter note (default)
F#3         F sharp, octave 3
Bb4         B flat, octave 4
Cw4         C, octave 4, whole note
Ch4         C, octave 4, half note
Ce4         C, octave 4, eighth note
Cs4         C, octave 4, sixteenth note
Ct4         C, octave 4, triplet eighth (⅓ beat)
Ctq4        C, octave 4, triplet quarter (⅔ beat)
Cts4        C, octave 4, triplet sixteenth (⅙ beat)
Cd4         C, octave 4, dotted quarter (1.5× duration)
Cdh4        C, octave 4, dotted half
C4^         C4 tied into the next note if same pitch (see Ties above)
C4 = C4     same tie using `=` between notes
C4+12ms     C4, onset 12 ms late (melody/bass, no tie)
C4^+12ms    same with tie into the next note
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
| `t` | 0.333… — triplet eighth |
| `tq` | 0.666… — triplet quarter |
| `ts` | 0.166… — triplet sixteenth |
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

Chords are written by name and separated by `|` (visual only — not a time operator). By default each chord lasts **4 beats** (one notated whole note in 4/4). Override with **`@beats`** (integer or decimal), e.g. `C@2` (half note), `F@1.5`, `G7@0.5`. Works with arpeggio suffixes: `Am:arp_up@1`.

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
  jingle_bells/         Jingle Bells
  nested_tuplet_demo/   tuplas aninhadas (3:2 + 5:4)
  ode_to_joy/           Beethoven — tema da 9ª Sinfonia (Ode à Alegria)
  brazil_inspired/      progressive house original (vibe deadmau5-era, não cover)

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
