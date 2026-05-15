#[derive(Debug, Clone)]
pub struct Song {
    pub tempo: u32,
    pub scale: String,
    pub transpose: i8,
    pub swing: u8,   // 50 = reto (default), 65 = jazz médio, 75 = pesado
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone)]
pub struct Section {
    pub name: String,
    pub repeat: usize,                      // quantas vezes renderizar (default 1)
    pub chords: Vec<Chord>,
    pub chords_config: Option<TrackConfig>,
    pub bass: Vec<Note>,
    pub bass_config: Option<TrackConfig>,
    pub melody: Vec<Note>,
    pub melody_config: Option<TrackConfig>,
    pub drums: Vec<DrumHit>,               // track sequencial principal
    pub drums_config: Option<TrackConfig>,
    pub drum_tracks: Vec<Vec<DrumHit>>,    // tracks paralelas (euclidianos + múltiplos drums{})
}

// ── Fase 2: configuração inline de track ─────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct TrackConfig {
    pub adsr: Option<Adsr>,
    pub volume: Option<u8>,        // 0–127
    pub pan: Option<i8>,           // -64 (esquerda) a +63 (direita)
    pub reverb: Option<f32>,       // 0.0–1.0 wetness
    pub delay: Option<DelayConfig>,
    pub distortion: Option<f32>,   // 0.0–1.0 drive (Fase 4)
    pub vibrato: Option<LfoConfig>, // vibrato: rate depth (Fase 4)
    pub tremolo: Option<LfoConfig>, // tremolo: rate depth (Fase 4)
    pub portamento: Option<f32>,   // glide time em segundos (Fase 4)
    pub synth: SynthType,
}

#[derive(Debug, Clone)]
pub struct Adsr {
    pub attack:  f32,
    pub decay:   f32,
    pub sustain: f32,
    pub release: f32,
}

#[derive(Debug, Clone)]
pub struct DelayConfig {
    pub time_ms:  u32,
    pub feedback: f32,
    pub wet: f32,   // 0.0–1.0 mix
}

// ── Fase 4: novos tipos ───────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct LfoConfig {
    pub rate:  f32,  // Hz (velocidade da oscilação)
    pub depth: f32,  // 0.0–1.0 (intensidade do efeito)
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum SynthType {
    #[default]
    Default,  // senos harmônicos (comportamento atual)
    Pluck,    // Karplus-Strong (corda pinçada)
    Pad,      // cluster de senos, ataque lento
    Lead,     // sawtooth detunado + filtro
    Bell,     // FM síntese
}

#[derive(Debug, Clone)]
pub struct Chord {
    pub root: char,
    pub accidental: Accidental,
    pub quality: ChordQuality,
    pub arp: ArpMode,
    pub beats: f32,
    pub inversion: u8,  // 0=root, 1=primeira inversão, 2=segunda, 3=terceira (Fase 4)
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum ArpMode {
    #[default]
    None,
    Up,        // notas de baixo para cima
    Down,      // de cima para baixo
    UpDown,    // sobe e desce
}

#[derive(Debug, Clone, PartialEq)]
pub enum Accidental {
    Natural,
    Sharp,
    Flat,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChordQuality {
    Major,
    Minor,
    Dominant7,
    Major7,
    Minor7,
}

#[derive(Debug, Clone)]
pub struct Note {
    pub pitch: char,
    pub accidental: Accidental,
    pub octave: u8,
    pub duration: NoteDuration,
    pub dotted: bool,
    pub velocity: Option<u8>,
    pub velocity_variance: u8,   // variação aleatória ±variance (0 = sem variação)
    pub pan: Option<i8>,         // panorama por nota (-64..+63); None = usa config do track
    pub articulation: Articulation,
    pub offset_ms: f32,
    pub tied_forward: bool,
    pub rhythm_override_beats: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Articulation {
    Normal,
    Staccato,
    Accent,
    Tenuto,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NoteDuration {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    TripletEighth,
    TripletQuarter,
    TripletSixteenth,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrumHit {
    pub kind: DrumKind,
    pub velocity: Option<u8>,
    pub offset_ms: f32,
    pub beat_position: Option<f32>,  // Some(b) = posição absoluta em beats (tracks paralelas)
    pub velocity_variance: u8,        // variação aleatória ±variance na velocity
}

#[derive(Debug, Clone, PartialEq)]
pub enum DrumKind {
    Kick,
    Snare,
    HiHat,
    Rest,
}

impl Note {
    pub fn effective_beats(&self) -> f32 {
        if let Some(b) = self.rhythm_override_beats {
            return b;
        }
        let b = self.duration.beats();
        if self.dotted { b * 1.5 } else { b }
    }

    pub fn sound_duration_factor(&self) -> f32 {
        match self.articulation {
            Articulation::Staccato => 0.50,
            _ => 1.0,
        }
    }

    pub fn effective_velocity(&self, default: u8) -> u8 {
        let v = self.velocity.unwrap_or(default);
        match self.articulation {
            Articulation::Accent => (v as u16 + 20).min(127) as u8,
            _ => v,
        }
    }

    pub fn to_midi(&self) -> u8 {
        let base: i32 = match self.pitch {
            'C' => 0,
            'D' => 2,
            'E' => 4,
            'F' => 5,
            'G' => 7,
            'A' => 9,
            'B' => 11,
            _ => 0,
        };
        let acc: i32 = match self.accidental {
            Accidental::Sharp => 1,
            Accidental::Flat => -1,
            Accidental::Natural => 0,
        };
        (12 * (self.octave as i32 + 1) + base + acc) as u8
    }
}

pub fn flatten_tied_notes(notes: &[Note]) -> Result<Vec<Note>, String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < notes.len() {
        let n = &notes[i];
        if n.pitch == 'R' {
            if n.tied_forward {
                return Err("rest cannot tie forward".to_string());
            }
            out.push(n.clone());
            i += 1;
            continue;
        }
        let mut j = i;
        let mut beats = n.effective_beats();
        let mut cur = n;
        while cur.tied_forward {
            if j + 1 >= notes.len() {
                return Err("tie at end: missing note after tie".to_string());
            }
            let next = &notes[j + 1];
            if next.pitch == 'R' {
                return Err("tie cannot connect to a rest".to_string());
            }
            if cur.to_midi() != next.to_midi() {
                return Err("tie: pitches must match".to_string());
            }
            beats += next.effective_beats();
            j += 1;
            cur = next;
        }
        let mut merged = notes[i].clone();
        merged.tied_forward = false;
        merged.rhythm_override_beats = Some(beats);
        out.push(merged);
        i = j + 1;
    }
    Ok(out)
}

impl Chord {
    pub fn to_midi_notes(&self) -> Vec<u8> {
        let root: i32 = match self.root {
            'C' => 0,
            'D' => 2,
            'E' => 4,
            'F' => 5,
            'G' => 7,
            'A' => 9,
            'B' => 11,
            _ => 0,
        };
        let acc: i32 = match self.accidental {
            Accidental::Sharp => 1,
            Accidental::Flat => -1,
            Accidental::Natural => 0,
        };
        let root_midi = 48 + root + acc; // octave 3
        let mut notes = match self.quality {
            ChordQuality::Major    => vec![root_midi as u8, (root_midi + 4) as u8, (root_midi + 7) as u8],
            ChordQuality::Minor    => vec![root_midi as u8, (root_midi + 3) as u8, (root_midi + 7) as u8],
            ChordQuality::Dominant7 => vec![root_midi as u8, (root_midi + 4) as u8, (root_midi + 7) as u8, (root_midi + 10) as u8],
            ChordQuality::Major7   => vec![root_midi as u8, (root_midi + 4) as u8, (root_midi + 7) as u8, (root_midi + 11) as u8],
            ChordQuality::Minor7   => vec![root_midi as u8, (root_midi + 3) as u8, (root_midi + 7) as u8, (root_midi + 10) as u8],
        };
        // aplica inversão: move a nota mais baixa uma oitava acima, N vezes
        for _ in 0..self.inversion.min(notes.len() as u8 - 1) {
            let bottom = notes.remove(0);
            notes.push(bottom + 12);
        }
        notes
    }
}

impl NoteDuration {
    pub fn beats(&self) -> f32 {
        match self {
            NoteDuration::Whole => 4.0,
            NoteDuration::Half => 2.0,
            NoteDuration::Quarter => 1.0,
            NoteDuration::Eighth => 0.5,
            NoteDuration::Sixteenth => 0.25,
            NoteDuration::TripletEighth => 1.0 / 3.0,
            NoteDuration::TripletQuarter => 2.0 / 3.0,
            NoteDuration::TripletSixteenth => 1.0 / 6.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(pitch: char, octave: u8) -> Note {
        Note { pitch, accidental: Accidental::Natural, octave, duration: NoteDuration::Quarter, dotted: false, velocity: None, velocity_variance: 0, pan: None, articulation: Articulation::Normal, offset_ms: 0.0, tied_forward: false, rhythm_override_beats: None }
    }

    fn chord(root: char, quality: ChordQuality) -> Chord {
        Chord { root, accidental: Accidental::Natural, quality, arp: ArpMode::None, beats: 4.0, inversion: 0 }
    }

    // ── Note::to_midi ─────────────────────────────────────────────────────────

    #[test]
    fn midi_c4_is_60() {
        assert_eq!(note('C', 4).to_midi(), 60);
    }

    #[test]
    fn midi_a4_is_69() {
        assert_eq!(note('A', 4).to_midi(), 69);
    }

    #[test]
    fn midi_c0_is_12() {
        assert_eq!(note('C', 0).to_midi(), 12);
    }

    #[test]
    fn midi_sharp_raises_by_one() {
        let n = Note { pitch: 'C', accidental: Accidental::Sharp, octave: 4, duration: NoteDuration::Quarter, dotted: false, velocity: None, velocity_variance: 0, pan: None, articulation: Articulation::Normal, offset_ms: 0.0, tied_forward: false, rhythm_override_beats: None };
        assert_eq!(n.to_midi(), 61);
    }

    #[test]
    fn midi_flat_lowers_by_one() {
        let n = Note { pitch: 'B', accidental: Accidental::Flat, octave: 4, duration: NoteDuration::Quarter, dotted: false, velocity: None, velocity_variance: 0, pan: None, articulation: Articulation::Normal, offset_ms: 0.0, tied_forward: false, rhythm_override_beats: None };
        assert_eq!(n.to_midi(), 70);
    }

    #[test]
    fn midi_c2_bass_note() {
        assert_eq!(note('C', 2).to_midi(), 36);
    }

    // ── Chord::to_midi_notes ──────────────────────────────────────────────────

    #[test]
    fn c_major_intervals() {
        let notes = chord('C', ChordQuality::Major).to_midi_notes();
        assert_eq!(notes.len(), 3);
        assert_eq!(notes[1] - notes[0], 4); // major third
        assert_eq!(notes[2] - notes[0], 7); // perfect fifth
    }

    #[test]
    fn a_minor_intervals() {
        let notes = chord('A', ChordQuality::Minor).to_midi_notes();
        assert_eq!(notes.len(), 3);
        assert_eq!(notes[1] - notes[0], 3); // minor third
        assert_eq!(notes[2] - notes[0], 7); // perfect fifth
    }

    #[test]
    fn g_dominant7_has_four_notes() {
        let notes = chord('G', ChordQuality::Dominant7).to_midi_notes();
        assert_eq!(notes.len(), 4);
        assert_eq!(notes[3] - notes[0], 10); // minor seventh
    }

    #[test]
    fn c_major7_has_four_notes() {
        let notes = chord('C', ChordQuality::Major7).to_midi_notes();
        assert_eq!(notes.len(), 4);
        assert_eq!(notes[3] - notes[0], 11); // major seventh
    }

    #[test]
    fn d_minor7_has_four_notes() {
        let notes = chord('D', ChordQuality::Minor7).to_midi_notes();
        assert_eq!(notes.len(), 4);
        assert_eq!(notes[1] - notes[0], 3);  // minor third
        assert_eq!(notes[3] - notes[0], 10); // minor seventh
    }

    // ── NoteDuration::beats ───────────────────────────────────────────────────

    #[test]
    fn duration_beats() {
        assert_eq!(NoteDuration::Whole.beats(),         4.0);
        assert_eq!(NoteDuration::Half.beats(),          2.0);
        assert_eq!(NoteDuration::Quarter.beats(),       1.0);
        assert_eq!(NoteDuration::Eighth.beats(),        0.5);
        assert_eq!(NoteDuration::Sixteenth.beats(),     0.25);
        assert!((NoteDuration::TripletEighth.beats() - 1.0 / 3.0).abs() < 1e-6);
        assert!((NoteDuration::TripletQuarter.beats() - 2.0 / 3.0).abs() < 1e-6);
        assert!((NoteDuration::TripletSixteenth.beats() - 1.0 / 6.0).abs() < 1e-6);
    }

    #[test]
    fn dotted_note_effective_beats() {
        let n = Note { pitch: 'C', accidental: Accidental::Natural, octave: 4, duration: NoteDuration::Quarter, dotted: true, velocity: None, velocity_variance: 0, pan: None, articulation: Articulation::Normal, offset_ms: 0.0, tied_forward: false, rhythm_override_beats: None };
        assert_eq!(n.effective_beats(), 1.5);
    }

    #[test]
    fn staccato_sound_duration_factor() {
        let n = Note { pitch: 'C', accidental: Accidental::Natural, octave: 4, duration: NoteDuration::Quarter, dotted: false, velocity: None, velocity_variance: 0, pan: None, articulation: Articulation::Staccato, offset_ms: 0.0, tied_forward: false, rhythm_override_beats: None };
        assert_eq!(n.sound_duration_factor(), 0.5);
    }

    #[test]
    fn accent_boosts_velocity() {
        let n = Note { pitch: 'C', accidental: Accidental::Natural, octave: 4, duration: NoteDuration::Quarter, dotted: false, velocity: Some(100), velocity_variance: 0, pan: None, articulation: Articulation::Accent, offset_ms: 0.0, tied_forward: false, rhythm_override_beats: None };
        assert_eq!(n.effective_velocity(80), 120);
    }

    #[test]
    fn accent_clamps_velocity_to_127() {
        let n = Note { pitch: 'C', accidental: Accidental::Natural, octave: 4, duration: NoteDuration::Quarter, dotted: false, velocity: Some(120), velocity_variance: 0, pan: None, articulation: Articulation::Accent, offset_ms: 0.0, tied_forward: false, rhythm_override_beats: None };
        assert_eq!(n.effective_velocity(80), 127);
    }
}
