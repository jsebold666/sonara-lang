use crate::ast::*;

struct Event {
    time: f32,
    msg: String,
}

pub fn transpile_nrt(song: &Song, output_wav_path: &str) -> Result<String, String> {
    let beat_dur = 60.0 / song.tempo as f32;
    let mut events: Vec<Event> = Vec::new();
    let mut node_id = 1000u32;

    // SynthDefs base sempre presentes
    for def in synthdef_base() {
        events.push(Event { time: 0.0, msg: def });
    }
    // SynthDefs da Fase 2 só emitidos se alguma section os usa
    for def in synthdef_phase2_needed(song) {
        events.push(Event { time: 0.0, msg: def });
    }

    let mut section_offset = 0.0f32;
    for section in &song.sections {
        for _ in 0..section.repeat.max(1) {
            collect_section(
                &mut events,
                section,
                section_offset,
                beat_dur,
                &mut node_id,
                song.transpose,
                song.swing,
            )?;
            section_offset += section_duration(section, beat_dur);
        }
    }

    // Extra tail for release envelopes
    let total_dur = section_offset + 2.5;

    // End sentinel
    events.push(Event {
        time: total_dur,
        msg: "[ '/c_set', 0, 0 ]".to_string(),
    });

    events.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));

    Ok(render_sc(&events, total_dur, output_wav_path, song.tempo, &song.scale, song.transpose))
}

// SynthDefs sempre necessários (drums + instrumentos base)
fn synthdef_base() -> Vec<String> {
    vec![
        // Chord: ADSR + reverb + tremolo
        // tremolo_mod: SinOsc com depth=0 → saída constante 1 (sem efeito)
        "[ '/d_recv', SynthDef(\\sonaraChord, { |out=0, freq=440, amp=0.08, dur=2.0, atk=0.005, dec=0.04, sus=0.7, rel=0.55, rev=0.0, trem_rate=0.01, trem_depth=0.0|\n\
         \tvar sig = SinOsc.ar(freq,       0, 1.00)\n\
         \t        + SinOsc.ar(freq * 2,   0, 0.40)\n\
         \t        + SinOsc.ar(freq * 3,   0, 0.20)\n\
         \t        + SinOsc.ar(freq * 4,   0, 0.08);\n\
         \tvar st = (dur - atk - dec - rel).max(0.001);\n\
         \tvar env = EnvGen.kr(Env([0, 1, sus, sus, 0], [atk, dec, st, rel]), doneAction: 2);\n\
         \tvar trem_mod = SinOsc.ar(trem_rate.max(0.01), 0, trem_depth * 0.5, 1 - trem_depth * 0.5);\n\
         \tvar dry = sig * env * amp * trem_mod;\n\
         \tvar verb = CombL.ar(dry, 0.2, 0.13, rev * 3) + CombL.ar(dry, 0.2, 0.09, rev * 3);\n\
         \tOut.ar(out, (dry * (1 - rev * 0.5) + verb * rev * 0.5).dup);\n\
         }).asBytes ]".to_string(),

        // Melody: ADSR + reverb + delay + distortion + vibrato + tremolo + portamento
        // Sem if/condicionais — usa aritmética de UGen (SC não aceita if com UGens)
        // Portamento: use_glide = (glide>0.001) * (prev_freq>0), start_f = blend
        // Distortion: drive = 1 + dist*8, sig_d = tanh(sig*drive)/drive (≈ identity quando dist=0)
        "[ '/d_recv', SynthDef(\\sonaraMelody, { |out=0, freq=440, amp=0.30, dur=0.5, atk=0.006, dec=0.15, sus=0.5, rel=0.25, rev=0.0, del_t=0.0, del_fb=0.0, del_wet=0.0, dist=0.0, vib_rate=0.01, vib_depth=0.0, trem_rate=0.01, trem_depth=0.0, prev_freq=0.0, glide=0.0|\n\
         \tvar use_glide = (glide > 0.001) * (prev_freq > 0);\n\
         \tvar start_f = prev_freq * use_glide + freq * (1 - use_glide);\n\
         \tvar act_freq = Line.ar(start_f, freq, glide.max(0.001));\n\
         \tvar vib = SinOsc.ar(vib_rate.max(0.01), 0, act_freq * vib_depth * 0.02);\n\
         \tvar fq = act_freq + vib;\n\
         \tvar sig = SinOsc.ar(fq, 0, 1.00) + SinOsc.ar(fq*2, 0, 0.50) + SinOsc.ar(fq*3, 0, 0.25) + SinOsc.ar(fq*4, 0, 0.10);\n\
         \tvar drive = 1 + dist * 8;\n\
         \tvar sig_d = (sig * drive).tanh / drive;\n\
         \tvar st = (dur - atk - dec - rel).max(0.001);\n\
         \tvar env = EnvGen.kr(Env([0, 1, sus, sus, 0], [atk, dec, st, rel]), doneAction: 2);\n\
         \tvar trem_mod = SinOsc.ar(trem_rate.max(0.01), 0, trem_depth * 0.5, 1 - trem_depth * 0.5);\n\
         \tvar dry = sig_d * env * amp * trem_mod;\n\
         \tvar verb = CombL.ar(dry, 0.2, 0.13, rev * 3) + CombL.ar(dry, 0.2, 0.09, rev * 3);\n\
         \tvar echo = CombL.ar(dry, 2.0, del_t.max(0.001), del_t * del_fb * 12) * del_wet;\n\
         \tOut.ar(out, (dry * (1 - rev * 0.5) + verb * rev * 0.5 + echo).dup);\n\
         }).asBytes ]".to_string(),

        // Bass: ADSR + reverb + delay + distortion + portamento
        "[ '/d_recv', SynthDef(\\sonaraBass, { |out=0, freq=110, amp=0.25, dur=1.0, atk=0.008, dec=0.20, sus=0.6, rel=0.20, rev=0.0, del_t=0.0, del_fb=0.0, del_wet=0.0, dist=0.0, prev_freq=0.0, glide=0.0|\n\
         \tvar use_glide = (glide > 0.001) * (prev_freq > 0);\n\
         \tvar start_f = prev_freq * use_glide + freq * (1 - use_glide);\n\
         \tvar act_freq = Line.ar(start_f, freq, glide.max(0.001));\n\
         \tvar raw = SinOsc.ar(act_freq, 0, 1.00) + SinOsc.ar(act_freq*2, 0, 0.30) + SinOsc.ar(act_freq*3, 0, 0.10);\n\
         \tvar drive = 1 + dist * 6;\n\
         \tvar sig = (raw * drive).tanh / drive;\n\
         \tvar st = (dur - atk - dec - rel).max(0.001);\n\
         \tvar env = EnvGen.kr(Env([0, 1, sus, sus, 0], [atk, dec, st, rel]), doneAction: 2);\n\
         \tvar dry = sig * env * amp;\n\
         \tvar verb = CombL.ar(dry, 0.2, 0.13, rev * 3) + CombL.ar(dry, 0.2, 0.09, rev * 3);\n\
         \tvar echo = CombL.ar(dry, 2.0, del_t.max(0.001), del_t * del_fb * 12) * del_wet;\n\
         \tOut.ar(out, (dry * (1 - rev * 0.5) + verb * rev * 0.5 + echo).dup);\n\
         }).asBytes ]".to_string(),

        "[ '/d_recv', SynthDef(\\sonaraKick, { |out=0, amp=0.8|\n\
         \tvar freq = EnvGen.kr(Env([200, 60, 40], [0.01, 0.1]));\n\
         \tvar sig  = SinOsc.ar(freq, 0, amp);\n\
         \tvar env  = EnvGen.kr(Env.perc(0.005, 0.3), doneAction: 2);\n\
         \tOut.ar(out, (sig * env).dup);\n\
         }).asBytes ]".to_string(),

        "[ '/d_recv', SynthDef(\\sonaraSnare, { |out=0, amp=0.6|\n\
         \tvar sig = WhiteNoise.ar(amp) * 0.7 + SinOsc.ar(180, 0, amp * 0.3);\n\
         \tvar env = EnvGen.kr(Env.perc(0.005, 0.15), doneAction: 2);\n\
         \tOut.ar(out, (sig * env).dup);\n\
         }).asBytes ]".to_string(),

        "[ '/d_recv', SynthDef(\\sonaraHihat, { |out=0, amp=0.3|\n\
         \tvar sig = HPF.ar(WhiteNoise.ar(amp), 8000);\n\
         \tvar env = EnvGen.kr(Env.perc(0.001, 0.06), doneAction: 2);\n\
         \tOut.ar(out, (sig * env).dup);\n\
         }).asBytes ]".to_string(),

    ]
}

// SynthDefs da Fase 2 — só emitidos se a música realmente usa o timbre
fn synthdef_phase2_needed(song: &Song) -> Vec<String> {
    let mut needed = std::collections::HashSet::new();
    for sec in &song.sections {
        for cfg in [&sec.melody_config, &sec.bass_config, &sec.chords_config] {
            if let Some(c) = cfg { needed.insert(c.synth.clone()); }
        }
    }

    let mut defs = Vec::new();

    if needed.contains(&SynthType::Pluck) {
        defs.push(
            "[ '/d_recv', SynthDef(\\sonaraPluck, { |out=0, freq=440, amp=0.5, dur=1.0, pan=0|\n\
             \tvar exc = PinkNoise.ar(0.1) * EnvGen.kr(Env.perc(0.001, 0.02));\n\
             \tvar sig = CombL.ar(exc, 0.05, freq.reciprocal, dur * 0.8);\n\
             \tvar env = EnvGen.kr(Env([0, 1, 0], [0.001, dur * 0.9]), doneAction: 2);\n\
             \tOut.ar(out, (sig * env * amp).dup);\n\
             }).asBytes ]".to_string()
        );
    }
    if needed.contains(&SynthType::Pad) {
        defs.push(
            "[ '/d_recv', SynthDef(\\sonaraPad, { |out=0, freq=440, amp=0.15, dur=2.0, pan=0|\n\
             \tvar sig = SinOsc.ar(freq,         0, 0.25)\n\
             \t        + SinOsc.ar(freq * 1.003, 0, 0.25)\n\
             \t        + SinOsc.ar(freq * 0.997, 0, 0.25)\n\
             \t        + SinOsc.ar(freq * 1.006, 0, 0.25);\n\
             \tvar env = EnvGen.kr(Env([0, 1, 0.8, 0], [dur * 0.20, dur * 0.55, dur * 0.25]), doneAction: 2);\n\
             \tOut.ar(out, (sig * env * amp).dup);\n\
             }).asBytes ]".to_string()
        );
    }
    if needed.contains(&SynthType::Lead) {
        defs.push(
            "[ '/d_recv', SynthDef(\\sonaraLead, { |out=0, freq=440, amp=0.2, dur=0.5, pan=0, rev=0.0, dist=0.0, vib_rate=0.01, vib_depth=0.0, trem_rate=0.01, trem_depth=0.0, prev_freq=0.0, glide=0.0|\n\
             \tvar use_glide = (glide > 0.001) * (prev_freq > 0);\n\
             \tvar start_f = prev_freq * use_glide + freq * (1 - use_glide);\n\
             \tvar act_freq = Line.ar(start_f, freq, glide.max(0.001));\n\
             \tvar vib = SinOsc.ar(vib_rate.max(0.01), 0, act_freq * vib_depth * 0.02);\n\
             \tvar fq = act_freq + vib;\n\
             \tvar raw = (Saw.ar(fq) + Saw.ar(fq * 1.007) + Saw.ar(fq * 0.993)) / 3;\n\
             \tvar drive = 1 + dist * 8;\n\
             \tvar filt = LPF.ar((raw * drive).tanh / drive, fq * 4);\n\
             \tvar env = EnvGen.kr(Env([0, 1, 0.6, 0], [0.01, dur * 0.70, dur * 0.25]), doneAction: 2);\n\
             \tvar trem_mod = SinOsc.ar(trem_rate.max(0.01), 0, trem_depth * 0.5, 1 - trem_depth * 0.5);\n\
             \tvar dry = filt * env * amp * trem_mod;\n\
             \tvar verb = CombL.ar(dry, 0.2, 0.13, rev * 3) + CombL.ar(dry, 0.2, 0.09, rev * 3);\n\
             \tOut.ar(out, (dry * (1 - rev * 0.5) + verb * rev * 0.5).dup);\n\
             }).asBytes ]".to_string()
        );
    }
    if needed.contains(&SynthType::Bell) {
        defs.push(
            "[ '/d_recv', SynthDef(\\sonaraBell, { |out=0, freq=440, amp=0.3, dur=2.0, pan=0|\n\
             \tvar mod = SinOsc.ar(freq * 3.5, 0, freq * 5 * EnvGen.kr(Env([1, 0], [dur])));\n\
             \tvar sig = SinOsc.ar(freq + mod);\n\
             \tvar env = EnvGen.kr(Env([0, 1, 0], [0.005, dur * 0.9]), doneAction: 2);\n\
             \tOut.ar(out, (sig * env * amp).dup);\n\
             }).asBytes ]".to_string()
        );
    }
    defs
}

fn collect_section(
    events: &mut Vec<Event>,
    section: &Section,
    offset: f32,
    beat_dur: f32,
    node_id: &mut u32,
    transpose: i8,
    swing: u8,
) -> Result<(), String> {
    // Chords (com arpeggiator e ADSR)
    let mut t = offset;
    let chord_cfg = section.chords_config.as_ref();
    let chord_synth = chord_cfg.map(|c| synth_name(&c.synth, "sonaraChord")).unwrap_or("sonaraChord");
    let chord_amp  = chord_cfg.and_then(|c| c.volume).map(|v| v as f32 / 127.0).unwrap_or(0.08);
    let _chord_pan  = chord_cfg.and_then(|c| c.pan).map(|p| p as f32 / 63.0).unwrap_or(0.0);
    let chord_rev  = chord_cfg.and_then(|c| c.reverb).unwrap_or(0.0);
    let chord_adsr = adsr_args(chord_cfg);

    for chord in &section.chords {
        let dur = beat_dur * chord.beats;
        let mut midi_notes = chord.to_midi_notes();

        match chord.arp {
            ArpMode::None => {
                // acorde normal: todas as notas simultaneamente
                for midi in &midi_notes {
                    let freq = midi_to_freq(*midi as i16 + transpose as i16);
                    events.push(Event {
                        time: t,
                        msg: format!(
                            "[ '/s_new', '{}', {}, 0, 0, 'freq', {:.2}, 'amp', {:.3}, 'dur', {:.3}, 'rev', {:.2}{} ]",
                            chord_synth, node_id, freq, chord_amp, dur, chord_rev, chord_adsr
                        ),
                    });
                    *node_id += 1;
                }
            }
            ArpMode::Up | ArpMode::Down | ArpMode::UpDown => {
                // arpejo: notas escalonadas no tempo
                if chord.arp == ArpMode::Down { midi_notes.reverse(); }
                if chord.arp == ArpMode::UpDown {
                    let mut down = midi_notes.clone();
                    down.reverse();
                    down.drain(..1); // remove o topo para não repetir
                    midi_notes.extend(down);
                }
                let n = midi_notes.len();
                let step = dur / n as f32;
                let note_dur = step * 0.95; // leve staccato no arpejo
                for (i, midi) in midi_notes.iter().enumerate() {
                    let freq = midi_to_freq(*midi as i16 + transpose as i16);
                    events.push(Event {
                        time: t + i as f32 * step,
                        msg: format!(
                            "[ '/s_new', 'sonaraMelody', {}, 0, 0, 'freq', {:.2}, 'amp', {:.3}, 'dur', {:.3}, 'rev', {:.2}{} ]",
                            node_id, freq, chord_amp * 1.5, note_dur, chord_rev, chord_adsr
                        ),
                    });
                    *node_id += 1;
                }
            }
        }
        t += dur;
    }

    // Bass
    let bass_cfg   = section.bass_config.as_ref();
    let bass_synth = bass_cfg.map(|c| synth_name(&c.synth, "sonaraBass")).unwrap_or("sonaraBass");
    let bass_rev   = bass_cfg.and_then(|c| c.reverb).unwrap_or(0.0);
    let bass_adsr  = adsr_args(bass_cfg);
    let bass_seq = flatten_tied_notes(&section.bass)?;
    let mut t = offset;
    let mut prev_bass_freq = 0.0f32;
    for note in &bass_seq {
        let beat_count = note.effective_beats();
        let dur = beat_dur * beat_count;
        let t_swing = apply_swing(t, offset, beat_dur, swing);
        if note.pitch != 'R' {
            let freq = midi_to_freq(note.to_midi() as i16 + transpose as i16);
            let default_vel = bass_cfg.and_then(|c| c.volume).unwrap_or(32);
            let raw_vel = note.effective_velocity(default_vel);
            let amp = vary_velocity(raw_vel, note.velocity_variance, *node_id) as f32 / 127.0;
            let sound_dur = dur * note.sound_duration_factor();
            let pan = note.pan
                .map(|p| p as f32 / 63.0)
                .or_else(|| bass_cfg.and_then(|c| c.pan).map(|p| p as f32 / 63.0))
                .unwrap_or(0.0);
            let porta = portamento_args(bass_cfg, prev_bass_freq);
            events.push(Event {
                time: t_swing + note.offset_ms / 1000.0,
                msg: format!(
                    "[ '/s_new', '{}', {}, 0, 0, 'freq', {:.2}, 'amp', {:.3}, 'dur', {:.3}, 'pan', {:.2}, 'rev', {:.2}{}{} ]",
                    bass_synth, node_id, freq, amp, sound_dur, pan, bass_rev, bass_adsr, porta
                ),
            });
            prev_bass_freq = freq;
            *node_id += 1;
        }
        t += dur;
    }

    // Melody
    let mel_cfg    = section.melody_config.as_ref();
    let melody_synth = mel_cfg.map(|c| synth_name(&c.synth, "sonaraMelody")).unwrap_or("sonaraMelody");
    let mel_rev    = mel_cfg.and_then(|c| c.reverb).unwrap_or(0.0);
    let mel_adsr   = adsr_args(mel_cfg);
    let mel_seq = flatten_tied_notes(&section.melody)?;
    let mut t = offset;
    let mut prev_mel_freq = 0.0f32;
    for note in &mel_seq {
        let beat_count = note.effective_beats();
        let dur = beat_dur * beat_count;
        let t_swing = apply_swing(t, offset, beat_dur, swing);
        if note.pitch != 'R' {
            let freq = midi_to_freq(note.to_midi() as i16 + transpose as i16);
            let default_vel = mel_cfg.and_then(|c| c.volume).unwrap_or(38);
            let raw_vel = note.effective_velocity(default_vel);
            let amp = vary_velocity(raw_vel, note.velocity_variance, *node_id) as f32 / 127.0;
            let sound_dur = dur * note.sound_duration_factor();
            let pan = note.pan
                .map(|p| p as f32 / 63.0)
                .or_else(|| mel_cfg.and_then(|c| c.pan).map(|p| p as f32 / 63.0))
                .unwrap_or(0.0);
            let porta = portamento_args(mel_cfg, prev_mel_freq);
            events.push(Event {
                time: t_swing + note.offset_ms / 1000.0,
                msg: format!(
                    "[ '/s_new', '{}', {}, 0, 0, 'freq', {:.2}, 'amp', {:.3}, 'dur', {:.3}, 'pan', {:.2}, 'rev', {:.2}{}{} ]",
                    melody_synth, node_id, freq, amp, sound_dur, pan, mel_rev, mel_adsr, porta
                ),
            });
            prev_mel_freq = freq;
            *node_id += 1;
        }
        t += dur;
    }

    // Drums — track sequencial principal
    let mut t = offset;
    for hit in &section.drums {
        emit_drum_hit(events, node_id, hit, t, beat_dur);
        t += beat_dur;
    }

    // Drum tracks paralelas (euclidianos e múltiplos drums{})
    for track in &section.drum_tracks {
        for hit in track {
            let t_hit = if let Some(beat_pos) = hit.beat_position {
                offset + beat_pos * beat_dur
            } else {
                offset  // fallback: começa no início
            };
            emit_drum_hit(events, node_id, hit, t_hit, beat_dur);
        }
    }
    Ok(())
}

fn emit_drum_hit(events: &mut Vec<Event>, node_id: &mut u32, hit: &DrumHit, t: f32, _beat_dur: f32) {
    let name_amp = match hit.kind {
        DrumKind::Kick  => Some(("sonaraKick",  0.8f32)),
        DrumKind::Snare => Some(("sonaraSnare", 0.6f32)),
        DrumKind::HiHat => Some(("sonaraHihat", 0.3f32)),
        DrumKind::Rest  => None,
    };
    if let Some((n, default_amp)) = name_amp {
        let base_vel = hit.velocity
            .map(|v| v as f32 / 127.0 * 127.0)
            .unwrap_or(default_amp * 127.0) as u8;
        let varied = vary_velocity(base_vel, hit.velocity_variance, *node_id);
        let amp = varied as f32 / 127.0;
        let event_time = t + hit.offset_ms / 1000.0;
        events.push(Event {
            time: event_time,
            msg: format!("[ '/s_new', '{}', {}, 0, 0, 'amp', {:.3} ]", n, node_id, amp),
        });
        *node_id += 1;
    }
}

// PRNG determinístico (LCG) — sem dependências externas
// seed = node_id → cada evento tem variação diferente mas reproduzível
fn vary_velocity(base: u8, variance: u8, seed: u32) -> u8 {
    if variance == 0 { return base; }
    let r = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    let spread = 2 * variance as u32 + 1;
    let offset = (r % spread) as i32 - variance as i32;
    ((base as i32 + offset).clamp(1, 127)) as u8
}

// Gera todos os parâmetros de efeitos para o /s_new (ADSR, reverb já passado, + delay/dist/vibrato/tremolo)
fn adsr_args(cfg: Option<&TrackConfig>) -> String {
    let Some(c) = cfg else { return String::new(); };
    let mut s = String::new();
    if let Some(ref adsr) = c.adsr {
        s.push_str(&format!(", 'atk', {:.3}, 'dec', {:.3}, 'sus', {:.3}, 'rel', {:.3}",
            adsr.attack, adsr.decay, adsr.sustain, adsr.release));
    }
    if let Some(ref del) = c.delay {
        let t = del.time_ms as f32 / 1000.0;
        s.push_str(&format!(", 'del_t', {:.4}, 'del_fb', {:.3}, 'del_wet', {:.3}",
            t, del.feedback, del.wet));
    }
    if let Some(dist) = c.distortion {
        s.push_str(&format!(", 'dist', {:.3}", dist));
    }
    if let Some(ref vib) = c.vibrato {
        s.push_str(&format!(", 'vib_rate', {:.3}, 'vib_depth', {:.3}", vib.rate, vib.depth));
    }
    if let Some(ref trem) = c.tremolo {
        s.push_str(&format!(", 'trem_rate', {:.3}, 'trem_depth', {:.3}", trem.rate, trem.depth));
    }
    s
}

// Parâmetros de portamento: prev_freq e glide time
fn portamento_args(cfg: Option<&TrackConfig>, prev_freq: f32) -> String {
    if let Some(c) = cfg {
        if let Some(glide) = c.portamento {
            if glide > 0.0 && prev_freq > 0.0 {
                return format!(", 'prev_freq', {:.2}, 'glide', {:.4}", prev_freq, glide);
            }
        }
    }
    String::new()
}

// Retorna o nome do SynthDef SuperCollider baseado no SynthType
fn synth_name(synth: &SynthType, default: &'static str) -> &'static str {
    match synth {
        SynthType::Default => default,
        SynthType::Pluck   => "sonaraPluck",
        SynthType::Pad     => "sonaraPad",
        SynthType::Lead    => "sonaraLead",
        SynthType::Bell    => "sonaraBell",
    }
}

// Aplica swing nas notas de contratempo (off-beat 8th notes)
// swing=50 → sem offset; swing=65 → jazz médio; swing=75 → pesado
fn apply_swing(t: f32, offset: f32, beat_dur: f32, swing: u8) -> f32 {
    if swing == 50 { return t; }
    let eighth = beat_dur * 0.5;
    let pos_in_eighth = ((t - offset) / eighth).floor() as u32;
    // off-beats (posição ímpar no grid de colcheias) recebem o offset
    if pos_in_eighth % 2 == 1 {
        let swing_frac = (swing as f32 - 50.0) / 50.0;
        t + eighth * swing_frac * 0.5
    } else {
        t
    }
}

fn render_sc(events: &[Event], total_dur: f32, output_wav_path: &str, tempo: u32, scale: &str, transpose: i8) -> String {
    let mut out = String::new();
    out.push_str("// Generated by Sonara\n");
    out.push_str(&format!("// tempo: {} bpm | scale: {} | transpose: {}\n\n", tempo, scale, transpose));
    out.push_str("(\n");
    out.push_str("var score, options;\n\n");
    out.push_str("options = ServerOptions.new;\n");
    out.push_str("options.numOutputBusChannels = 2;\n");
    out.push_str("options.sampleRate = 44100;\n\n");
    out.push_str("score = Score([\n");

    for (i, ev) in events.iter().enumerate() {
        let comma = if i < events.len() - 1 { "," } else { "" };
        out.push_str(&format!("    [ {:.4}, {} ]{}\n", ev.time, ev.msg, comma));
    }

    out.push_str("]);\n\n");
    out.push_str(&format!(
        "score.recordNRT(\n\
         \toutputFilePath: \"{}\",\n\
         \tsampleRate: 44100,\n\
         \theaderFormat: \"WAV\",\n\
         \tsampleFormat: \"int16\",\n\
         \toptions: options,\n\
         \tduration: {:.2},\n\
         \taction: {{ try {{ \"Sonara: render complete\".postln }} {{ }}; 0.exit }}\n\
         );\n",
        output_wav_path, total_dur
    ));
    out.push_str(")\n");
    out
}

fn section_duration(section: &Section, beat_dur: f32) -> f32 {
    let chord_dur: f32 = section.chords.iter().map(|c| beat_dur * c.beats).sum();
    let melody_dur: f32 = section.melody.iter().map(|n| beat_dur * n.effective_beats()).sum();
    let bass_dur: f32   = section.bass.iter().map(|n| beat_dur * n.effective_beats()).sum();

    // Drums sequenciais (sem beat_position) → contagem × beat_dur
    let seq_hits = section.drums.iter().filter(|h| h.beat_position.is_none()).count();
    let seq_drum_dur = seq_hits as f32 * beat_dur;

    // Drums euclidianos: qualquer padrão kick(n,m) = sempre 4 beats (1 barra)
    // porque m slots × (4.0/m beats/slot) = 4.0 beats
    let eucl_drum_dur = if section.drums.iter().any(|h| h.beat_position.is_some())
        || !section.drum_tracks.is_empty() {
        beat_dur * 4.0
    } else {
        0.0
    };

    let drum_dur = seq_drum_dur.max(eucl_drum_dur);
    chord_dur.max(melody_dur).max(bass_dur).max(drum_dur)
}

fn midi_to_freq(midi: i16) -> f32 {
    440.0 * 2.0_f32.powf((midi as f32 - 69.0) / 12.0)
}
