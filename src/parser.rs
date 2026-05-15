use crate::ast::*;
use crate::lexer::Token;

struct TupletSlot {
    notes: Vec<Note>,
    weight: f32,
}

fn natural_beats_for_weight(n: &Note) -> f32 {
    let b = n.duration.beats();
    if n.dotted { b * 1.5 } else { b }
}

fn inner_slice_weight(n: &Note) -> f32 {
    if let Some(b) = n.rhythm_override_beats {
        return b;
    }
    natural_beats_for_weight(n)
}

fn distribute_tuplet_den(den: f32, slots: Vec<TupletSlot>) -> Result<Vec<Note>, String> {
    let sum_w: f32 = slots.iter().map(|s| s.weight).sum();
    if sum_w <= 0.0 {
        return Err("tuplet: total slot weight must be > 0".to_string());
    }
    let mut out = Vec::new();
    for slot in slots {
        let slot_span = den * (slot.weight / sum_w);
        let inners = slot.notes;
        if inners.is_empty() {
            continue;
        }
        let iw: Vec<f32> = inners.iter().map(|n| inner_slice_weight(n)).collect();
        let isum: f32 = iw.iter().sum();
        if isum <= 0.0 {
            return Err("tuplet: zero inner weight in a slot".to_string());
        }
        for (mut n, w) in inners.into_iter().zip(iw) {
            n.rhythm_override_beats = Some(slot_span * (w / isum));
            out.push(n);
        }
    }
    Ok(out)
}

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, pos: 0 }
    }

    fn peek(&self) -> &Token {
        self.tokens.get(self.pos).unwrap_or(&Token::Eof)
    }

    fn advance(&mut self) -> &Token {
        let t = self.tokens.get(self.pos).unwrap_or(&Token::Eof);
        self.pos += 1;
        t
    }

    fn skip_newlines(&mut self) {
        while self.peek() == &Token::Newline {
            self.advance();
        }
    }

    fn expect_ident(&mut self) -> Result<String, String> {
        match self.advance().clone() {
            Token::Ident(s) => Ok(s),
            other => Err(format!("expected identifier, got {:?}", other)),
        }
    }

    fn expect_number(&mut self) -> Result<u32, String> {
        match self.advance().clone() {
            Token::Number(n) => Ok(n),
            other => Err(format!("expected number, got {:?}", other)),
        }
    }

    fn expect(&mut self, expected: &Token) -> Result<(), String> {
        let tok = self.advance().clone();
        if &tok == expected {
            Ok(())
        } else {
            Err(format!("expected {:?}, got {:?}", expected, tok))
        }
    }

    pub fn parse_song(&mut self) -> Result<Song, String> {
        self.skip_newlines();
        let tempo = self.parse_tempo()?;
        self.skip_newlines();
        // scale é opcional — músicas só de drums não precisam de escala
        let scale = if self.peek() == &Token::Scale {
            self.parse_scale()?
        } else {
            String::new()
        };
        self.skip_newlines();

        // directives opcionais antes das sections (qualquer ordem)
        let mut transpose = 0i8;
        let mut swing = 50u8;
        loop {
            self.skip_newlines();
            match self.peek() {
                Token::Transpose => { transpose = self.parse_transpose()?; }
                Token::Swing     => { swing = self.parse_swing()?; }
                Token::Section | Token::Eof => break,
                Token::Import    => return Err("unresolved import".to_string()),
                _                => break,
            }
        }

        let mut sections = Vec::new();
        while self.peek() != &Token::Eof {
            self.skip_newlines();
            if self.peek() == &Token::Eof { break; }
            if self.peek() == &Token::Import {
                return Err("unresolved import — imports must appear at the top level and are handled before parsing".to_string());
            }
            sections.push(self.parse_section()?);
            self.skip_newlines();
        }

        Ok(Song { tempo, scale, transpose, swing, sections })
    }

    fn parse_swing(&mut self) -> Result<u8, String> {
        self.expect(&Token::Swing)?;
        // aceita "swing: 65" (colon absorvido no ident) ou "swing 65"
        // o lexer produz Token::Swing, seguido de Token::Number
        self.skip_newlines();
        let n = self.expect_number()? as u8;
        self.skip_newlines();
        Ok(n.clamp(50, 75))
    }

    fn parse_transpose(&mut self) -> Result<i8, String> {
        self.expect(&Token::Transpose)?;
        let negative = if self.peek() == &Token::Minus {
            self.advance();
            true
        } else {
            false
        };
        let n = self.expect_number()? as i8;
        self.skip_newlines();
        Ok(if negative { -n } else { n })
    }

    fn parse_tempo(&mut self) -> Result<u32, String> {
        self.expect(&Token::Tempo)?;
        let n = self.expect_number()?;
        self.skip_newlines();
        Ok(n)
    }

    fn parse_scale(&mut self) -> Result<String, String> {
        self.expect(&Token::Scale)?;
        let s = self.expect_ident()?;
        self.skip_newlines();
        Ok(s)
    }

    fn parse_section(&mut self) -> Result<Section, String> {
        self.expect(&Token::Section)?;
        let name = self.expect_ident()?;
        self.skip_newlines();
        self.expect(&Token::LBrace)?;
        self.skip_newlines();

        let mut repeat = 1usize;
        let mut chords = Vec::new();
        let mut chords_config = None;
        let mut bass = Vec::new();
        let mut bass_config = None;
        let mut melody = Vec::new();
        let mut melody_config = None;
        let mut drums = Vec::new();
        let mut drums_config = None;
        let mut drum_tracks: Vec<Vec<DrumHit>> = Vec::new();

        while self.peek() != &Token::RBrace && self.peek() != &Token::Eof {
            self.skip_newlines();
            match self.peek().clone() {
                Token::Chords => {
                    self.advance();
                    self.skip_newlines();
                    self.expect(&Token::LBrace)?;
                    self.skip_newlines();
                    if self.is_config_block() {
                        chords_config = Some(self.parse_track_config()?);
                    } else {
                        chords = self.parse_chord_list()?;
                    }
                    self.skip_newlines();
                    self.expect(&Token::RBrace)?;
                    self.skip_newlines();
                }
                Token::Bass => {
                    self.advance();
                    self.skip_newlines();
                    self.expect(&Token::LBrace)?;
                    self.skip_newlines();
                    if self.is_config_block() {
                        bass_config = Some(self.parse_track_config()?);
                    } else {
                        bass = self.parse_note_list()?;
                    }
                    self.skip_newlines();
                    self.expect(&Token::RBrace)?;
                    self.skip_newlines();
                }
                Token::Melody => {
                    self.advance();
                    self.skip_newlines();
                    self.expect(&Token::LBrace)?;
                    self.skip_newlines();
                    if self.is_config_block() {
                        melody_config = Some(self.parse_track_config()?);
                    } else {
                        melody = self.parse_note_list()?;
                    }
                    self.skip_newlines();
                    self.expect(&Token::RBrace)?;
                    self.skip_newlines();
                }
                Token::Drums => {
                    self.advance();
                    self.skip_newlines();
                    self.expect(&Token::LBrace)?;
                    self.skip_newlines();
                    if self.is_config_block() {
                        drums_config = Some(self.parse_track_config()?);
                    } else {
                        let hits = self.parse_drum_list()?;
                        if drums.is_empty() {
                            drums = hits;              // primeiro bloco = track principal
                        } else {
                            drum_tracks.push(hits);    // blocos adicionais = tracks paralelas
                        }
                    }
                    self.skip_newlines();
                    self.expect(&Token::RBrace)?;
                    self.skip_newlines();
                }
                Token::Repeat => {
                    self.advance();
                    self.skip_newlines();
                    repeat = self.expect_number()? as usize;
                    self.skip_newlines();
                }
                Token::RBrace => break,
                other => return Err(format!("unexpected token in section: {:?}", other)),
            }
        }

        self.expect(&Token::RBrace)?;
        Ok(Section { name, repeat, chords, chords_config, bass, bass_config, melody, melody_config, drums, drums_config, drum_tracks })
    }

    // Detecta se o bloco `{ ... }` contém config (adsr/volume/pan/reverb/delay/synth)
    // ou notas/drums. Olha o primeiro token real dentro das chaves.
    fn is_config_block(&self) -> bool {
        let mut i = self.pos;
        // pula newlines
        while i < self.tokens.len() {
            match &self.tokens[i] {
                Token::Newline => { i += 1; }
                Token::Adsr | Token::Volume | Token::Pan |
                Token::Reverb | Token::Delay | Token::Synth |
                Token::Distortion | Token::Vibrato | Token::Tremolo | Token::Portamento => return true,
                _ => return false,
            }
        }
        false
    }

    fn parse_track_config(&mut self) -> Result<crate::ast::TrackConfig, String> {
        use crate::ast::{TrackConfig, Adsr, DelayConfig, LfoConfig, SynthType};
        let mut cfg = TrackConfig::default();

        loop {
            self.skip_newlines();
            match self.peek().clone() {
                Token::Adsr => {
                    self.advance();
                    self.skip_newlines();
                    let a = self.expect_float()?;
                    let d = self.expect_float()?;
                    let s = self.expect_float()?;
                    let r = self.expect_float()?;
                    cfg.adsr = Some(Adsr { attack: a, decay: d, sustain: s, release: r });
                }
                Token::Volume => {
                    self.advance();
                    self.skip_newlines();
                    cfg.volume = Some(self.expect_number()? as u8);
                }
                Token::Pan => {
                    self.advance();
                    self.skip_newlines();
                    let neg = if self.peek() == &Token::Minus { self.advance(); true } else { false };
                    let n = self.expect_number()? as i8;
                    cfg.pan = Some(if neg { -n } else { n });
                }
                Token::Reverb => {
                    self.advance();
                    self.skip_newlines();
                    cfg.reverb = Some(self.expect_float()?);
                }
                Token::Delay => {
                    self.advance();
                    self.skip_newlines();
                    let time_ms = self.expect_number()?;
                    if let Token::Ident(s) = self.peek().clone() {
                        if s == "ms" { self.advance(); }
                    }
                    let feedback = self.expect_float()?;
                    // wet opcional (default 0.4)
                    let wet = match self.peek() {
                        Token::Float(_) | Token::Number(_) => self.expect_float()?,
                        _ => 0.4,
                    };
                    cfg.delay = Some(DelayConfig { time_ms, feedback, wet });
                }
                Token::Distortion => {
                    self.advance();
                    self.skip_newlines();
                    cfg.distortion = Some(self.expect_float()?.clamp(0.0, 1.0));
                }
                Token::Vibrato => {
                    self.advance();
                    self.skip_newlines();
                    let rate  = self.expect_float()?;
                    let depth = self.expect_float()?;
                    cfg.vibrato = Some(LfoConfig { rate, depth });
                }
                Token::Tremolo => {
                    self.advance();
                    self.skip_newlines();
                    let rate  = self.expect_float()?;
                    let depth = self.expect_float()?;
                    cfg.tremolo = Some(LfoConfig { rate, depth });
                }
                Token::Portamento => {
                    self.advance();
                    self.skip_newlines();
                    cfg.portamento = Some(self.expect_float()?);
                }
                Token::Synth => {
                    self.advance();
                    self.skip_newlines();
                    let name = self.expect_ident()?;
                    cfg.synth = match name.to_lowercase().as_str() {
                        "pluck" => SynthType::Pluck,
                        "pad"   => SynthType::Pad,
                        "lead"  => SynthType::Lead,
                        "bell"  => SynthType::Bell,
                        _       => SynthType::Default,
                    };
                }
                Token::RBrace | Token::Eof => break,
                _ => break,
            }
        }
        Ok(cfg)
    }

    fn expect_float(&mut self) -> Result<f32, String> {
        match self.advance().clone() {
            Token::Float(f)  => Ok(f),
            Token::Number(n) => Ok(n as f32),
            other => Err(format!("expected float, got {:?}", other)),
        }
    }

    fn parse_chord_list(&mut self) -> Result<Vec<Chord>, String> {
        let mut chords = Vec::new();
        loop {
            self.skip_newlines();
            match self.peek().clone() {
                Token::Ident(s) => {
                    self.advance();
                    chords.push(parse_chord_spec(&s)?);
                }
                Token::Pipe => {
                    self.advance(); // separators are visual only
                }
                Token::RBrace | Token::Eof => break,
                Token::Newline => { self.advance(); }
                other => return Err(format!("unexpected token in chords: {:?}", other)),
            }
        }
        Ok(chords)
    }

    fn parse_note_list(&mut self) -> Result<Vec<Note>, String> {
        let mut notes = Vec::new();
        loop {
            self.skip_newlines();
            match self.peek().clone() {
                Token::Number(num_top) => {
                    if num_top == 0 {
                        return Err("tuplet: numerator must be > 0".to_string());
                    }
                    self.advance();
                    self.expect(&Token::Colon)?;
                    let den = self.parse_tuplet_den()?;
                    if den <= 0.0 {
                        return Err("tuplet: denominator must be > 0".to_string());
                    }
                    self.expect(&Token::LBracket)?;
                    let slots = self.parse_tuplet_slots(num_top as usize)?;
                    notes.extend(distribute_tuplet_den(den, slots)?);
                }
                Token::Eq => {
                    self.advance();
                    if notes.is_empty() {
                        return Err("'=': need a note before tie".to_string());
                    }
                    let last = notes.last_mut().unwrap();
                    if last.pitch == 'R' {
                        return Err("cannot tie from a rest with '='".to_string());
                    }
                    last.tied_forward = true;
                }
                Token::Ident(s) => {
                    self.advance();
                    if s.to_lowercase() == "rest" || s == "_" {
                    } else {
                        let (note, repeat) = parse_note_name_with_repeat(&s)?;
                        for _ in 0..repeat { notes.push(note.clone()); }
                    }
                }
                Token::RBrace | Token::Eof => break,
                Token::Newline => { self.advance(); }
                other => return Err(format!("unexpected token in notes: {:?}", other)),
            }
        }
        Ok(notes)
    }

    fn tuplet_next_is_only_rbracket_after_ident(&self) -> bool {
        let mut pos = self.pos + 1;
        while pos < self.tokens.len() && self.tokens[pos] == Token::Newline {
            pos += 1;
        }
        self.tokens.get(pos) == Some(&Token::RBracket)
    }

    fn try_tuplet_shorthand(&mut self, num: usize) -> Result<Option<Vec<TupletSlot>>, String> {
        self.skip_newlines();
        let s = match self.peek().clone() {
            Token::Ident(s) => s,
            _ => return Ok(None),
        };
        let (note, rep) = parse_note_name_with_repeat(&s)?;
        if rep != num || !self.tuplet_next_is_only_rbracket_after_ident() {
            return Ok(None);
        }
        self.advance();
        let w = natural_beats_for_weight(&note);
        Ok(Some(
            (0..num)
                .map(|_| TupletSlot {
                    notes: vec![note.clone()],
                    weight: w,
                })
                .collect(),
        ))
    }

    fn parse_tuplet_slots(&mut self, num: usize) -> Result<Vec<TupletSlot>, String> {
        self.skip_newlines();
        if let Some(slots) = self.try_tuplet_shorthand(num)? {
            self.skip_newlines();
            self.expect(&Token::RBracket)?;
            return Ok(slots);
        }
        let mut slots = Vec::with_capacity(num);
        for slot_i in 0..num {
            self.skip_newlines();
            match self.peek().clone() {
                Token::Number(nsub) => {
                    if nsub == 0 {
                        return Err("nested tuplet: numerator must be > 0".to_string());
                    }
                    self.advance();
                    self.expect(&Token::Colon)?;
                    let dsub = self.parse_tuplet_den()?;
                    if dsub <= 0.0 {
                        return Err("nested tuplet: denominator must be > 0".to_string());
                    }
                    self.expect(&Token::LBracket)?;
                    let inner_slots = self.parse_tuplet_slots(nsub as usize)?;
                    let flat = distribute_tuplet_den(dsub, inner_slots)?;
                    slots.push(TupletSlot {
                        weight: dsub,
                        notes: flat,
                    });
                }
                Token::Ident(s) => {
                    self.advance();
                    if s.to_lowercase() == "rest" || s == "_" {
                        return Err(format!(
                            "tuplet: slot {} needs a note or nested tuplet (use R, Rh, ...)",
                            slot_i + 1
                        ));
                    }
                    let (note, rep) = parse_note_name_with_repeat(&s)?;
                    let mut ns = Vec::new();
                    for _ in 0..rep {
                        ns.push(note.clone());
                    }
                    let w: f32 = ns.iter().map(|n| natural_beats_for_weight(n)).sum();
                    if w <= 0.0 {
                        return Err("tuplet: slot has zero notated duration".to_string());
                    }
                    slots.push(TupletSlot { notes: ns, weight: w });
                }
                Token::RBracket => {
                    return Err(format!(
                        "tuplet: expected {} slots, ended after {}",
                        num,
                        slot_i
                    ));
                }
                other => {
                    return Err(format!("tuplet: unexpected token in slot: {:?}", other));
                }
            }
        }
        self.skip_newlines();
        self.expect(&Token::RBracket)?;
        Ok(slots)
    }

    fn parse_tuplet_den(&mut self) -> Result<f32, String> {
        self.skip_newlines();
        match self.advance().clone() {
            Token::Number(n) => Ok(n as f32),
            Token::Float(f) => Ok(f),
            other => Err(format!("tuplet: expected denominator, got {:?}", other)),
        }
    }

    fn parse_drum_list(&mut self) -> Result<Vec<DrumHit>, String> {
        let mut hits = Vec::new();
        loop {
            self.skip_newlines();
            match self.peek().clone() {
                Token::Ident(s) => {
                    self.advance();
                    // Euclidianos: kick(3,8), kick(3,8,2), kick:90(3,8), kick:90~5(3,8,1)
                    if let Some(paren_pos) = s.find('(') {
                        let name_vel = &s[..paren_pos];
                        let params_str = s[paren_pos+1..].trim_end_matches(')');
                        let params: Vec<usize> = params_str.split(',')
                            .filter_map(|p| p.trim().parse().ok())
                            .collect();
                        let n   = params.get(0).copied().unwrap_or(1);
                        let m   = params.get(1).copied().unwrap_or(8);
                        let rot = params.get(2).copied().unwrap_or(0);

                        // separa nome de velocity: "kick:90~5" → name="kick", vel=90, var=5
                        let (name, euc_vel, euc_var) = if let Some(colon) = name_vel.find(':') {
                            let vel_str = &name_vel[colon+1..];
                            let (v, var) = parse_velocity_with_variance(vel_str, &s)
                                .unwrap_or((64, 0));
                            (&name_vel[..colon], Some(v), var)
                        } else {
                            (name_vel, None, 0)
                        };

                        let pattern = euclidean_rhythm(n, m, rot);
                        let kind = parse_drum_kind(name)?;
                        for (i, &active) in pattern.iter().enumerate() {
                            let beat_pos = i as f32 * 4.0 / m as f32;
                            hits.push(DrumHit {
                                kind: if active { kind.clone() } else { DrumKind::Rest },
                                velocity: if active { euc_vel } else { None },
                                offset_ms: 0.0,
                                beat_position: Some(beat_pos),
                                velocity_variance: if active { euc_var } else { 0 },
                            });
                        }
                    } else {
                        // hit normal (com possível *N repeat)
                        let (hit, repeat) = parse_drum_hit_with_repeat(&s)?;
                        for _ in 0..repeat { hits.push(hit.clone()); }
                    }
                }
                Token::RBrace | Token::Eof => break,
                Token::Newline => { self.advance(); }
                other => return Err(format!("unexpected token in drums: {:?}", other)),
            }
        }
        Ok(hits)
    }
}

// Retorna (DrumHit, repeat_count)
fn parse_drum_hit_with_repeat(s: &str) -> Result<(DrumHit, usize), String> {
    // separa repeat: kick*3 → ("kick", 3)
    let (base_str, repeat) = if let Some(star) = s.rfind('*') {
        let n: usize = s[star+1..].parse().unwrap_or(1);
        (&s[..star], n)
    } else {
        (s, 1)
    };

    // format: <name>[:<velocity>[~variance]][+<offset_ms>ms]
    let (base, offset_ms) = if let Some(pos) = base_str.find('+') {
        let offset_str = base_str[pos + 1..].trim_end_matches("ms");
        let ms: f32 = offset_str.parse()
            .map_err(|_| format!("invalid drum offset in: {}", s))?;
        (&base_str[..pos], ms)
    } else {
        (base_str, 0.0)
    };

    let (name_part, velocity, velocity_variance) = if let Some(colon_pos) = base.find(':') {
        let vel_str = &base[colon_pos + 1..];
        let (vel_base, variance) = if let Some(tilde) = vel_str.find('~') {
            let v: u8 = vel_str[..tilde].parse().map_err(|_| format!("invalid velocity in: {}", s))?;
            let var: u8 = vel_str[tilde+1..].parse().unwrap_or(0);
            (v, var)
        } else {
            let v: u8 = vel_str.parse().map_err(|_| format!("invalid drum velocity in: {}", s))?;
            (v, 0)
        };
        (&base[..colon_pos], Some(vel_base), variance)
    } else {
        (base, None, 0)
    };

    let kind = parse_drum_kind(name_part)?;
    Ok((DrumHit { kind, velocity, offset_ms, beat_position: None, velocity_variance }, repeat))
}

fn parse_drum_kind(s: &str) -> Result<DrumKind, String> {
    match s.to_lowercase().as_str() {
        "kick" | "k"          => Ok(DrumKind::Kick),
        "snare" | "s"         => Ok(DrumKind::Snare),
        "hihat" | "hh" | "h"  => Ok(DrumKind::HiHat),
        "_" | "rest"          => Ok(DrumKind::Rest),
        other => Err(format!("unknown drum hit: {}", other)),
    }
}

// Distribui n hits em m slots: posição i ativa se (i*n) % m < n
// Depois rotaciona o padrão (offset)
fn euclidean_rhythm(n: usize, m: usize, rotation: usize) -> Vec<bool> {
    if m == 0 { return vec![]; }
    let mut pattern: Vec<bool> = (0..m).map(|i| (i * n) % m < n).collect();
    if rotation > 0 {
        pattern.rotate_left(rotation % m);
    }
    pattern
}

// Retorna (Note, repeat_count) — suporta C4*3 para repetir inline
fn parse_note_name_with_repeat(s: &str) -> Result<(Note, usize), String> {
    // separa *N do final: "C4*3" → ("C4", 3), "C4.acc:80*2" → ("C4.acc:80", 2)
    let (note_str, repeat) = if let Some(star) = s.rfind('*') {
        // verifica se o que vem depois de * é um número
        let after = &s[star+1..];
        if after.chars().all(|c| c.is_ascii_digit()) && !after.is_empty() {
            let n: usize = after.parse().unwrap_or(1);
            (&s[..star], n)
        } else {
            (s, 1)
        }
    } else {
        (s, 1)
    };
    let note = parse_note_name(note_str)?;
    Ok((note, repeat))
}

fn parse_note_duration(chars: &mut std::iter::Peekable<std::str::Chars>) -> NoteDuration {
    match chars.peek() {
        Some('w') => { chars.next(); NoteDuration::Whole }
        Some('h') => { chars.next(); NoteDuration::Half }
        Some('e') => { chars.next(); NoteDuration::Eighth }
        Some('s') => { chars.next(); NoteDuration::Sixteenth }
        Some('t') => {
            chars.next();
            match chars.peek() {
                Some('q') => { chars.next(); NoteDuration::TripletQuarter }
                Some('s') => { chars.next(); NoteDuration::TripletSixteenth }
                _ => NoteDuration::TripletEighth,
            }
        }
        _ => NoteDuration::Quarter,
    }
}

fn split_trailing_ms_offset(s: &str) -> Result<(&str, f32), String> {
    if let Some(pos) = s.rfind('+') {
        let tail = s[pos + 1..].trim();
        if let Some(num) = tail.strip_suffix("ms") {
            let ms: f32 = num.trim().parse().map_err(|_| format!("invalid note offset in: {}", s))?;
            return Ok((s[..pos].trim_end(), ms));
        }
    }
    Ok((s, 0.0))
}

fn parse_chord_spec(s: &str) -> Result<Chord, String> {
    let (core, beats) = if let Some(at) = s.rfind('@') {
        let rest = s[at + 1..].trim();
        let b: f32 = rest
            .parse()
            .map_err(|_| format!("invalid chord beats: {}", s))?;
        if b <= 0.0 {
            return Err(format!("chord beats must be > 0: {}", s));
        }
        (s[..at].trim_end(), b)
    } else {
        (s, 4.0)
    };
    parse_chord_name(core, beats)
}

fn parse_chord_name(s: &str, beats: f32) -> Result<Chord, String> {
    let mut chars = s.chars().peekable();

    let root = chars.next().ok_or("empty chord name")?;
    if !matches!(root, 'A'..='G') {
        return Err(format!("invalid chord root: {}", root));
    }

    let accidental = match chars.peek() {
        Some('#') => { chars.next(); Accidental::Sharp }
        Some('b') => {
            // 'b' é bemol quando seguido de: nada, '7', ':' (arp), '@' (beats), ou espaço
            let mut tmp = chars.clone();
            tmp.next(); // consume 'b'
            match tmp.peek() {
                None | Some('7') | Some(':') | Some('@') => { chars.next(); Accidental::Flat }
                _ => Accidental::Natural,
            }
        }
        _ => Accidental::Natural,
    };

    let rest: String = chars.collect();

    // separa sufixo de arpejo: "m:arp_up" → quality="m", arp=Up
    let (quality_str, arp) = if let Some(colon) = rest.find(':') {
        let arp_mode = match &rest[colon+1..] {
            "arp_up"     => ArpMode::Up,
            "arp_down"   => ArpMode::Down,
            "arp_updown" => ArpMode::UpDown,
            _ => ArpMode::None,
        };
        (&rest[..colon], arp_mode)
    } else {
        (rest.as_str(), ArpMode::None)
    };

    // extrai inversão: "inv1" / "inv2" / "inv3" como sufixo da quality
    let (quality_clean, inversion) = if let Some(pos) = quality_str.find("inv") {
        let inv: u8 = quality_str[pos + 3..].parse().unwrap_or(0);
        (&quality_str[..pos], inv)
    } else {
        (quality_str, 0)
    };

    let quality = match quality_clean {
        "" | "maj" => ChordQuality::Major,
        "m" | "min" => ChordQuality::Minor,
        "7" => ChordQuality::Dominant7,
        "maj7" | "M7" => ChordQuality::Major7,
        "m7" | "min7" => ChordQuality::Minor7,
        other => return Err(format!("unknown chord quality: {}", other)),
    };

    Ok(Chord { root, accidental, quality, arp, beats, inversion })
}

fn parse_note_name(s: &str) -> Result<Note, String> {
    let (s, offset_ms) = split_trailing_ms_offset(s)?;
    let (s, tied_forward) = match s.strip_suffix('^') {
        Some(rest) => (rest.trim_end(), true),
        None => (s, false),
    };
    let mut chars = s.chars().peekable();

    let pitch = chars.next().ok_or("empty note")?;

    if pitch == 'R' {
        if tied_forward {
            return Err("rest cannot be tied".to_string());
        }
        let dotted = if chars.peek() == Some(&'d') { chars.next(); true } else { false };
        let duration = parse_note_duration(&mut chars);
        return Ok(Note {
            pitch: 'R',
            accidental: Accidental::Natural,
            octave: 0,
            duration,
            dotted,
            velocity: None,
            velocity_variance: 0,
            pan: None,
            articulation: Articulation::Normal,
            offset_ms,
            tied_forward: false,
            rhythm_override_beats: None,
        });
    }

    if !matches!(pitch, 'A'..='G') {
        return Err(format!("invalid note pitch: {}", pitch));
    }

    let accidental = match chars.peek() {
        Some('#') => { chars.next(); Accidental::Sharp }
        Some('b') => { chars.next(); Accidental::Flat }
        _ => Accidental::Natural,
    };

    // optional dotted prefix before duration letter
    let dotted = if chars.peek() == Some(&'d') { chars.next(); true } else { false };

    let duration = parse_note_duration(&mut chars);

    let remaining: String = chars.collect();

    // parse: <octave>[.<articulation>][:<velocity>[~variance]][:<L|R><pan>]
    let (octave_str, articulation, velocity, velocity_variance, pan) =
    if let Some(dot_pos) = remaining.find('.') {
        let octave_s = &remaining[..dot_pos];
        let after_dot = &remaining[dot_pos + 1..];
        let (artic_s, vel_opt, var, note_pan) = if let Some(colon_pos) = after_dot.find(':') {
            let vel_pan_str = &after_dot[colon_pos + 1..];
            let (v, variance, p) = parse_velocity_pan(vel_pan_str, s)?;
            (&after_dot[..colon_pos], Some(v), variance, p)
        } else {
            (after_dot, None, 0, None)
        };
        let artic = match artic_s {
            "stc" => Articulation::Staccato,
            "acc" => Articulation::Accent,
            "ten" => Articulation::Tenuto,
            other => return Err(format!("unknown articulation '{}' in note: {}", other, s)),
        };
        (octave_s, artic, vel_opt, var, note_pan)
    } else if let Some(colon_pos) = remaining.find(':') {
        let vel_pan_str = &remaining[colon_pos + 1..];
        let (v, variance, p) = parse_velocity_pan(vel_pan_str, s)?;
        (&remaining[..colon_pos], Articulation::Normal, Some(v), variance, p)
    } else {
        (remaining.as_str(), Articulation::Normal, None, 0, None)
    };

    let octave: u8 = octave_str.parse().map_err(|_| format!("invalid octave in note: {}", s))?;

    Ok(Note {
        pitch,
        accidental,
        octave,
        duration,
        dotted,
        velocity,
        velocity_variance,
        pan,
        articulation,
        offset_ms,
        tied_forward,
        rhythm_override_beats: None,
    })
}

// Parseia velocity com variância e pan opcional:
//   "80"         → (80, 0, None)
//   "80~10"      → (80, 10, None)
//   "80:L30"     → (80, 0, Some(-30))   pan esquerda
//   "80~5:R20"   → (80, 5, Some(+20))  pan direita
//   "L30"        → (64, 0, Some(-30))   só pan, velocity default
fn parse_velocity_pan(s: &str, ctx: &str) -> Result<(u8, u8, Option<i8>), String> {
    // extrai :L ou :R no final
    let (vel_part, pan) = if let Some(last_colon) = s.rfind(':') {
        let pan_str = &s[last_colon+1..];
        let pan_val = if pan_str.starts_with('L') || pan_str.starts_with('l') {
            let n: i8 = pan_str[1..].parse().unwrap_or(0);
            Some(-n)
        } else if pan_str.starts_with('R') || pan_str.starts_with('r') {
            let n: i8 = pan_str[1..].parse().unwrap_or(0);
            Some(n)
        } else {
            None
        };
        if pan_val.is_some() { (&s[..last_colon], pan_val) } else { (s, None) }
    } else { (s, None) };

    // se começa com L/R, é só pan sem velocity
    if vel_part.starts_with('L') || vel_part.starts_with('l') {
        let n: i8 = vel_part[1..].parse().unwrap_or(0);
        return Ok((64, 0, Some(-n)));
    }
    if vel_part.starts_with('R') || vel_part.starts_with('r') {
        let n: i8 = vel_part[1..].parse().unwrap_or(0);
        return Ok((64, 0, Some(n)));
    }

    // velocity com variância opcional
    if let Some(tilde) = vel_part.find('~') {
        let vel: u8 = vel_part[..tilde].parse()
            .map_err(|_| format!("invalid velocity in note: {}", ctx))?;
        let var: u8 = vel_part[tilde+1..].parse().unwrap_or(0);
        Ok((vel, var, pan))
    } else {
        let vel: u8 = vel_part.parse()
            .map_err(|_| format!("invalid velocity in note: {}", ctx))?;
        Ok((vel, 0, pan))
    }
}

// Backward compat wrapper
fn parse_velocity_with_variance(s: &str, ctx: &str) -> Result<(u8, u8), String> {
    let (vel, var, _) = parse_velocity_pan(s, ctx)?;
    Ok((vel, var))
}
