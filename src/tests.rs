use crate::ast::*;
use crate::lexer::Lexer;
use crate::parser::Parser;
use crate::preprocessor::preprocess;
use crate::transpiler_nrt::transpile_nrt;
use std::collections::HashSet;

fn parse(src: &str) -> Song {
    let tokens = Lexer::new(src).tokenize().expect("lex failed");
    Parser::new(tokens).parse_song().expect("parse failed")
}

// ── Preprocessor ─────────────────────────────────────────────────────────────

fn tmp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("sonara_test_{}", name));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn preprocessor_passthrough_no_imports() {
    let src = "tempo 120\nscale C_major\n";
    let result = preprocess(src, std::path::Path::new("."), &mut HashSet::new()).unwrap();
    assert!(result.contains("tempo 120"));
    assert!(result.contains("scale C_major"));
}

#[test]
fn preprocessor_expands_import_from_file() {
    let dir = tmp_dir("expand");
    std::fs::write(dir.join("extra.son"), "section extra {\n}\n").unwrap();

    let src = "tempo 120\nscale C_major\nimport extra\n";
    let result = preprocess(src, &dir, &mut HashSet::new()).unwrap();
    assert!(result.contains("section extra"));
}

#[test]
fn preprocessor_error_on_missing_import() {
    let src = "import nonexistent\n";
    let result = preprocess(src, std::path::Path::new("."), &mut HashSet::new());
    assert!(result.is_err());
    assert!(result.unwrap_err().contains("import not found"));
}

#[test]
fn preprocessor_detects_circular_import() {
    let dir = tmp_dir("circular");
    std::fs::write(dir.join("a.son"), "import b\n").unwrap();
    std::fs::write(dir.join("b.son"), "import a\n").unwrap();

    let src = "import a\n";
    let result = preprocess(src, &dir, &mut HashSet::new());
    assert!(result.is_err());
    assert!(result.unwrap_err().contains("circular"));
}

#[test]
fn preprocessor_nested_import() {
    let dir = tmp_dir("nested");
    std::fs::write(dir.join("drums.son"), "section drums_only {\n  drums {\n    kick snare\n  }\n}\n").unwrap();
    std::fs::write(dir.join("parts.son"), "import drums\n").unwrap();

    let src = "tempo 120\nscale C_major\nimport parts\n";
    let result = preprocess(src, &dir, &mut HashSet::new()).unwrap();
    assert!(result.contains("section drums_only"));
    assert!(result.contains("kick snare"));
}

// ── Parser ────────────────────────────────────────────────────────────────────

#[test]
fn parses_tempo_and_scale() {
    let song = parse("tempo 140\nscale D_minor\n");
    assert_eq!(song.tempo, 140);
    assert_eq!(song.scale, "D_minor");
}

#[test]
fn parses_empty_section() {
    let song = parse("tempo 120\nscale C_major\nsection intro {\n}\n");
    assert_eq!(song.sections.len(), 1);
    assert_eq!(song.sections[0].name, "intro");
}

#[test]
fn parses_chord_list() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  chords {\n    C | Am | F | G\n  }\n}\n");
    let chords = &song.sections[0].chords;
    assert_eq!(chords.len(), 4);
    assert_eq!(chords[0].root, 'C');
    assert_eq!(chords[0].quality, ChordQuality::Major);
    assert_eq!(chords[1].root, 'A');
    assert_eq!(chords[1].quality, ChordQuality::Minor);
}

#[test]
fn parses_melody_notes() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    E4 G4 C5\n  }\n}\n");
    let melody = &song.sections[0].melody;
    assert_eq!(melody.len(), 3);
    assert_eq!(melody[0].pitch, 'E');
    assert_eq!(melody[0].octave, 4);
    assert_eq!(melody[2].pitch, 'C');
    assert_eq!(melody[2].octave, 5);
}

#[test]
fn parses_bass_notes() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  bass {\n    C2 G2\n  }\n}\n");
    let bass = &song.sections[0].bass;
    assert_eq!(bass.len(), 2);
    assert_eq!(bass[0].pitch, 'C');
    assert_eq!(bass[0].octave, 2);
}

#[test]
fn parses_drum_hits() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  drums {\n    kick snare hihat _\n  }\n}\n");
    let drums = &song.sections[0].drums;
    assert_eq!(drums.len(), 4);
    assert_eq!(drums[0].kind, DrumKind::Kick);
    assert_eq!(drums[1].kind, DrumKind::Snare);
    assert_eq!(drums[2].kind, DrumKind::HiHat);
    assert_eq!(drums[3].kind, DrumKind::Rest);
}

#[test]
fn parses_multiple_sections() {
    let song = parse("tempo 120\nscale C_major\nsection verse {\n}\nsection chorus {\n}\n");
    assert_eq!(song.sections.len(), 2);
    assert_eq!(song.sections[0].name, "verse");
    assert_eq!(song.sections[1].name, "chorus");
}

#[test]
fn parses_note_duration_suffixes() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    Cw4 Ch4 C4 Ce4\n  }\n}\n");
    let m = &song.sections[0].melody;
    assert_eq!(m[0].duration, NoteDuration::Whole);
    assert_eq!(m[1].duration, NoteDuration::Half);
    assert_eq!(m[2].duration, NoteDuration::Quarter);
    assert_eq!(m[3].duration, NoteDuration::Eighth);
}

#[test]
fn parses_chord_qualities() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  chords {\n    C Am G7 Cmaj7 Dm7\n  }\n}\n");
    let c = &song.sections[0].chords;
    assert_eq!(c[0].quality, ChordQuality::Major);
    assert_eq!(c[1].quality, ChordQuality::Minor);
    assert_eq!(c[2].quality, ChordQuality::Dominant7);
    assert_eq!(c[3].quality, ChordQuality::Major7);
    assert_eq!(c[4].quality, ChordQuality::Minor7);
}

#[test]
fn parses_sharp_chord() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  chords {\n    F#m\n  }\n}\n");
    let c = &song.sections[0].chords[0];
    assert_eq!(c.root, 'F');
    assert_eq!(c.accidental, Accidental::Sharp);
    assert_eq!(c.quality, ChordQuality::Minor);
}

#[test]
fn parses_sharp_note() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    F#4\n  }\n}\n");
    let n = &song.sections[0].melody[0];
    assert_eq!(n.pitch, 'F');
    assert_eq!(n.accidental, Accidental::Sharp);
}

#[test]
fn parse_error_on_invalid_note() {
    let tokens = Lexer::new("tempo 120\nscale C_major\nsection a {\n  melody {\n    Z4\n  }\n}\n")
        .tokenize().unwrap();
    let result = Parser::new(tokens).parse_song();
    assert!(result.is_err());
}

// ── Phase 1: Durations, Articulations, Drum Enhancements ─────────────────────

#[test]
fn parses_sixteenth_note() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    Cs4\n  }\n}\n");
    assert_eq!(song.sections[0].melody[0].duration, NoteDuration::Sixteenth);
}

#[test]
fn chord_default_four_beats() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  chords { C }\n}\n");
    assert!((song.sections[0].chords[0].beats - 4.0).abs() < 1e-5);
}

#[test]
fn chord_at_syntax_beats() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  chords {\n    C@2 Am@1.5\n  }\n}\n");
    assert!((song.sections[0].chords[0].beats - 2.0).abs() < 1e-5);
    assert!((song.sections[0].chords[1].beats - 1.5).abs() < 1e-5);
}

#[test]
fn chord_arp_with_at_beats() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  chords { Cm:arp_up@1 }\n}\n");
    assert!((song.sections[0].chords[0].beats - 1.0).abs() < 1e-5);
    assert_eq!(song.sections[0].chords[0].arp, ArpMode::Up);
}

#[test]
fn triplet_quarter_and_sixteenth() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    Cts4 Ctq4\n  }\n}\n");
    assert_eq!(song.sections[0].melody[0].duration, NoteDuration::TripletSixteenth);
    assert_eq!(song.sections[0].melody[1].duration, NoteDuration::TripletQuarter);
}

#[test]
fn note_ms_offset_suffix() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    C4+15ms C4.acc:80+5ms\n  }\n}\n");
    assert!((song.sections[0].melody[0].offset_ms - 15.0).abs() < 1e-5);
    assert!((song.sections[0].melody[1].offset_ms - 5.0).abs() < 1e-5);
}

#[test]
fn tuplet_three_in_two_beats_equal_slots() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    3:2[ C4 D4 E4 ]\n  }\n}\n");
    let m = &song.sections[0].melody;
    assert_eq!(m.len(), 3);
    for n in m {
        assert!((n.rhythm_override_beats.unwrap() - 2.0 / 3.0).abs() < 1e-5);
    }
}

#[test]
fn tuplet_shorthand_repeat_same_as_three_notes() {
    let a = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    3:2[ C4*3 ]\n  }\n}\n");
    let b = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    3:2[ C4 C4 C4 ]\n  }\n}\n");
    for (na, nb) in a.sections[0].melody.iter().zip(b.sections[0].melody.iter()) {
        assert!((na.rhythm_override_beats.unwrap() - nb.rhythm_override_beats.unwrap()).abs() < 1e-5);
    }
}

#[test]
fn tuplet_proportional_slot_weights() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    3:2[ Cw4 Ce4 Ce4 ]\n  }\n}\n");
    let m = &song.sections[0].melody;
    assert_eq!(m.len(), 3);
    let e = 1e-5;
    assert!((m[0].rhythm_override_beats.unwrap() - 1.6).abs() < e);
    assert!((m[1].rhythm_override_beats.unwrap() - 0.2).abs() < e);
    assert!((m[2].rhythm_override_beats.unwrap() - 0.2).abs() < e);
}

#[test]
fn nested_tuplet_parses() {
    let song = parse(
        "tempo 120\nscale C_major\nsection a {\n  melody {\n    3:2[ 5:4[ C4 D4 E4 F4 G4 ] C4 C4 ]\n  }\n}\n",
    );
    assert_eq!(song.sections[0].melody.len(), 7);
}

#[test]
fn tie_suffix_parses() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    C4^ C4\n  }\n}\n");
    assert!(song.sections[0].melody[0].tied_forward);
    assert!(!song.sections[0].melody[1].tied_forward);
}

#[test]
fn tie_equals_parses() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    C4 = C4\n  }\n}\n");
    assert!(song.sections[0].melody[0].tied_forward);
    assert!(!song.sections[0].melody[1].tied_forward);
}

#[test]
fn flatten_tie_merges_same_pitch() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    C4^ C4\n  }\n}\n");
    let f = flatten_tied_notes(&song.sections[0].melody).unwrap();
    assert_eq!(f.len(), 1);
    assert!((f[0].effective_beats() - 2.0).abs() < 1e-5);
}

#[test]
fn flatten_tie_equals_merges_same_pitch() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    C4 = C4\n  }\n}\n");
    let f = flatten_tied_notes(&song.sections[0].melody).unwrap();
    assert_eq!(f.len(), 1);
    assert!((f[0].effective_beats() - 2.0).abs() < 1e-5);
}

#[test]
fn tuplet_wrong_count_errors() {
    let src = "tempo 120\nscale C_major\nsection a {\n  melody {\n    3:2[ C4 D4 ]\n  }\n}\n";
    let tokens = Lexer::new(src).tokenize().unwrap();
    assert!(Parser::new(tokens).parse_song().is_err());
}

#[test]
fn tuplet_outer_not_enough_slots_errors() {
    let src = "tempo 120\nscale C_major\nsection a {\n  melody {\n    3:2[ 2:1[ C4 E4 ] ]\n  }\n}\n";
    let tokens = Lexer::new(src).tokenize().unwrap();
    assert!(Parser::new(tokens).parse_song().is_err());
}

#[test]
fn parses_dotted_quarter_note() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    Cd4\n  }\n}\n");
    // 'd' before octave with no duration letter = dotted quarter
    let n = &song.sections[0].melody[0];
    assert!(n.dotted);
    assert_eq!(n.duration, NoteDuration::Quarter);
    assert!((n.effective_beats() - 1.5).abs() < 1e-6);
}

#[test]
fn parses_dotted_half_note() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    Cdh4\n  }\n}\n");
    let n = &song.sections[0].melody[0];
    assert!(n.dotted);
    assert_eq!(n.duration, NoteDuration::Half);
    assert!((n.effective_beats() - 3.0).abs() < 1e-6);
}

#[test]
fn parses_staccato_articulation() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    C4.stc\n  }\n}\n");
    assert_eq!(song.sections[0].melody[0].articulation, Articulation::Staccato);
}

#[test]
fn parses_accent_articulation() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    C4.acc\n  }\n}\n");
    assert_eq!(song.sections[0].melody[0].articulation, Articulation::Accent);
}

#[test]
fn parses_tenuto_articulation() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    C4.ten\n  }\n}\n");
    assert_eq!(song.sections[0].melody[0].articulation, Articulation::Tenuto);
}

#[test]
fn parses_articulation_with_velocity() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    C4.acc:90\n  }\n}\n");
    let n = &song.sections[0].melody[0];
    assert_eq!(n.articulation, Articulation::Accent);
    assert_eq!(n.velocity, Some(90));
}

#[test]
fn parses_drum_velocity() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  drums {\n    kick:80\n  }\n}\n");
    let hit = &song.sections[0].drums[0];
    assert_eq!(hit.kind, DrumKind::Kick);
    assert_eq!(hit.velocity, Some(80));
}

#[test]
fn parses_drum_offset_ms() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  drums {\n    hihat+10ms\n  }\n}\n");
    let hit = &song.sections[0].drums[0];
    assert_eq!(hit.kind, DrumKind::HiHat);
    assert!((hit.offset_ms - 10.0).abs() < 1e-6);
}

#[test]
fn parses_drum_velocity_and_offset() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  drums {\n    snare:50+5ms\n  }\n}\n");
    let hit = &song.sections[0].drums[0];
    assert_eq!(hit.kind, DrumKind::Snare);
    assert_eq!(hit.velocity, Some(50));
    assert!((hit.offset_ms - 5.0).abs() < 1e-6);
}

#[test]
fn drum_without_velocity_has_none() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  drums {\n    kick\n  }\n}\n");
    assert_eq!(song.sections[0].drums[0].velocity, None);
    assert_eq!(song.sections[0].drums[0].offset_ms, 0.0);
}

// ── Features estilo Strudel ───────────────────────────────────────────────────

#[test]
fn note_repeat_expands_inline() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    C4*3 E4\n  }\n}\n");
    let m = &song.sections[0].melody;
    assert_eq!(m.len(), 4);
    assert_eq!(m[0].pitch, 'C'); assert_eq!(m[1].pitch, 'C'); assert_eq!(m[2].pitch, 'C');
    assert_eq!(m[3].pitch, 'E');
}

#[test]
fn drum_repeat_expands_inline() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  drums {\n    kick*4\n  }\n}\n");
    assert_eq!(song.sections[0].drums.len(), 4);
    assert!(song.sections[0].drums.iter().all(|h| h.kind == DrumKind::Kick));
}

#[test]
fn section_repeat_stored() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  repeat 4\n  melody { C4 }\n}\n");
    assert_eq!(song.sections[0].repeat, 4);
}

#[test]
fn velocity_variance_parsed() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    C4:80~15\n  }\n}\n");
    let n = &song.sections[0].melody[0];
    assert_eq!(n.velocity, Some(80));
    assert_eq!(n.velocity_variance, 15);
}

#[test]
fn drum_velocity_variance_parsed() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  drums {\n    kick:90~8\n  }\n}\n");
    let h = &song.sections[0].drums[0];
    assert_eq!(h.velocity, Some(90));
    assert_eq!(h.velocity_variance, 8);
}

#[test]
fn euclidean_kick_3_8_generates_3_hits() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  drums { kick(3,8) }\n}\n");
    // kick(3,8) → 8 hits na track principal, 3 ativos
    let active = song.sections[0].drums.iter().filter(|h| h.kind == DrumKind::Kick).count();
    assert_eq!(active, 3);
    assert_eq!(song.sections[0].drums.len(), 8);
}

#[test]
fn euclidean_parallel_tracks() {
    let song = parse(
        "tempo 120\nscale C_major\nsection a {\n  drums { kick(3,8) }\n  drums { hihat(5,8) }\n}\n"
    );
    assert_eq!(song.sections[0].drums.len(), 8);           // kick track
    assert_eq!(song.sections[0].drum_tracks.len(), 1);     // hihat track paralela
    assert_eq!(song.sections[0].drum_tracks[0].len(), 8);
}

#[test]
fn euclidean_beat_positions_set() {
    let song = parse("tempo 120\nscale C_major\nsection a {\n  drums { kick(3,8) }\n}\n");
    // todos os hits da track euclidiana têm beat_position definida
    assert!(song.sections[0].drums.iter().all(|h| h.beat_position.is_some()));
}

// ── Transpiler NRT ────────────────────────────────────────────────────────────

fn simple_song() -> Song {
    parse("tempo 120\nscale C_major\nsection verse {\n  melody {\n    C4 E4 G4\n  }\n  drums {\n    kick snare\n  }\n}\n")
}

#[test]
fn nrt_output_contains_synthdef_chord() {
    let sc = transpile_nrt(&simple_song(), "/tmp/test.wav").unwrap();
    assert!(sc.contains("sonaraChord"));
}

#[test]
fn nrt_output_contains_synthdef_melody() {
    let sc = transpile_nrt(&simple_song(), "/tmp/test.wav").unwrap();
    assert!(sc.contains("sonaraMelody"));
}

#[test]
fn nrt_output_contains_synthdef_drums() {
    let sc = transpile_nrt(&simple_song(), "/tmp/test.wav").unwrap();
    assert!(sc.contains("sonaraKick"));
    assert!(sc.contains("sonaraSnare"));
}

#[test]
fn nrt_output_contains_wav_path() {
    let sc = transpile_nrt(&simple_song(), "/tmp/my_song.wav").unwrap();
    assert!(sc.contains("/tmp/my_song.wav"));
}

#[test]
fn nrt_output_contains_note_events() {
    let sc = transpile_nrt(&simple_song(), "/tmp/test.wav").unwrap();
    assert!(sc.contains("s_new"));
    assert!(sc.contains("sonaraMelody"));
}

#[test]
fn nrt_output_contains_score_record() {
    let sc = transpile_nrt(&simple_song(), "/tmp/test.wav").unwrap();
    assert!(sc.contains("recordNRT"));
}

#[test]
fn nrt_output_has_correct_beat_dur_at_120bpm() {
    let sc = transpile_nrt(&simple_song(), "/tmp/test.wav").unwrap();
    // 60/120 = 0.5 seconds per beat
    assert!(sc.contains("0.5"));
}

#[test]
fn nrt_tempo_affects_event_timing() {
    let slow = parse("tempo 60\nscale C_major\nsection a {\n  melody {\n    C4\n  }\n}\n");
    let fast = parse("tempo 120\nscale C_major\nsection a {\n  melody {\n    C4\n  }\n}\n");
    let sc_slow = transpile_nrt(&slow, "/tmp/test.wav").unwrap();
    let sc_fast = transpile_nrt(&fast, "/tmp/test.wav").unwrap();
    // slow (60bpm=1.0s/beat) has longer duration than fast (120bpm=0.5s/beat)
    assert!(sc_slow.contains("1.000"));
    assert!(sc_fast.contains("0.500"));
}
