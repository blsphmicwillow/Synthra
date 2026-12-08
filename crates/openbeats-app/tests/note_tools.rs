use openbeats_app::model::Note;
use openbeats_app::note_tools::*;

fn n(id: &str, pitch: f64, start: f64, len: f64, vel: f64) -> Note {
    Note {
        id: id.into(),
        pitch,
        start,
        len,
        vel,
        extra: Default::default(),
    }
}
fn d(id: &str, pitch: f64, start: f64) -> Note {
    n(id, pitch, start, 1.0, 0.8)
}
fn all(notes: &[Note]) -> Ids {
    notes.iter().map(|x| x.id.clone()).collect()
}
fn ids(list: &[&str]) -> Ids {
    list.iter().map(|s| s.to_string()).collect()
}
fn r4(v: f64) -> f64 {
    (v * 10000.0).round() / 10000.0
}
/// (pitch, start, len, vel) sorted by start then pitch.
fn shape(notes: &[Note]) -> Vec<(f64, f64, f64, f64)> {
    let mut v: Vec<_> = notes
        .iter()
        .map(|x| (x.pitch, r4(x.start), r4(x.len), r4(x.vel)))
        .collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
    v
}
fn get<'a>(notes: &'a [Note], id: &str) -> &'a Note {
    notes.iter().find(|x| x.id == id).unwrap()
}

#[test]
fn quantize_full_and_half_only_selected() {
    let notes = [d("a", 60.0, 1.3), d("b", 62.0, 2.6), d("c", 64.0, 5.4)];
    let full = quantize(&notes, &ids(&["a", "b"]), 1.0, 1.0);
    assert_eq!(
        full.iter().map(|x| x.start).collect::<Vec<_>>(),
        [1.0, 3.0, 5.4]
    );
    let half = quantize(&notes, &all(&notes), 1.0, 0.5);
    let got: Vec<f64> = half
        .iter()
        .map(|x| (x.start * 100.0).round() / 100.0)
        .collect();
    assert_eq!(got, [1.15, 2.8, 5.2]);
}

#[test]
fn humanize_bounded_and_clamped() {
    let notes = [n("a", 60.0, 4.0, 1.0, 0.98), n("b", 62.0, 0.0, 1.0, 0.05)];
    let seq = [1.0, 1.0, 0.0, 0.0];
    let mut i = 0;
    let out = humanize(&notes, &all(&notes), 0.15, 0.1, || {
        let v = seq[i % 4];
        i += 1;
        v
    });
    assert!((out[0].start - 4.15).abs() < 1e-9);
    assert_eq!(out[0].vel, 1.0);
    assert_eq!(out[1].start, 0.0);
    assert!((out[1].vel - 0.05).abs() < 1e-9);
}

#[test]
fn legato_extends_to_next_start() {
    let notes = [
        d("a", 60.0, 0.0),
        d("b", 64.0, 0.0),
        d("c", 67.0, 4.0),
        n("d", 60.0, 6.0, 3.0, 0.8),
    ];
    assert_eq!(
        legato(&notes, &all(&notes))
            .iter()
            .map(|x| x.len)
            .collect::<Vec<_>>(),
        [4.0, 4.0, 2.0, 3.0]
    );
}

#[test]
fn chop_keeps_remainder_with_new_ids() {
    let out = chop(&[n("a", 60.0, 2.0, 2.5, 0.7)], &ids(&["a"]), 1.0);
    assert_eq!(
        shape(&out),
        [
            (60.0, 2.0, 1.0, 0.7),
            (60.0, 3.0, 1.0, 0.7),
            (60.0, 4.0, 0.5, 0.7)
        ]
    );
    assert_eq!(all(&out).len(), 3);
}

#[test]
fn glue_merges_same_pitch_only() {
    let notes = [
        d("a", 60.0, 0.0),
        d("b", 60.0, 1.0),
        n("c", 60.0, 1.5, 2.0, 0.8),
        d("d", 62.0, 1.0),
        d("e", 60.0, 6.0),
    ];
    assert_eq!(
        shape(&glue(&notes, &all(&notes))),
        [
            (60.0, 0.0, 3.5, 0.8),
            (62.0, 1.0, 1.0, 0.8),
            (60.0, 6.0, 1.0, 0.8)
        ]
    );
}

#[test]
fn strum_offsets_low_to_high_and_keeps_end() {
    let notes = [
        n("c", 67.0, 0.0, 4.0, 0.8),
        n("a", 60.0, 0.0, 4.0, 0.8),
        n("b", 64.0, 0.0, 4.0, 0.8),
        d("solo", 50.0, 8.0),
    ];
    let out = strum(&notes, &all(&notes), 0.25);
    assert_eq!(
        [
            get(&out, "a").start,
            get(&out, "b").start,
            get(&out, "c").start
        ],
        [0.0, 0.25, 0.5]
    );
    assert_eq!(get(&out, "c").start + get(&out, "c").len, 4.0);
    assert_eq!(get(&out, "solo").start, 8.0);
}

#[test]
fn arpeggiate_modes() {
    let chord = [
        n("a", 60.0, 0.0, 4.0, 0.8),
        n("b", 64.0, 0.0, 4.0, 0.8),
        n("c", 67.0, 0.0, 4.0, 0.8),
    ];
    let pitches = |m| {
        shape(&arpeggiate(&chord, &all(&chord), m, 1.0))
            .iter()
            .map(|x| x.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(pitches(ArpMode::Up), [60.0, 64.0, 67.0, 60.0]);
    assert_eq!(pitches(ArpMode::Down), [67.0, 64.0, 60.0, 67.0]);
    assert_eq!(pitches(ArpMode::UpDown), [60.0, 64.0, 67.0, 64.0]);
    assert!(arpeggiate(&chord, &all(&chord), ArpMode::Up, 1.0)
        .iter()
        .all(|x| x.len == 1.0));
}

#[test]
fn flips() {
    let notes = [d("a", 60.0, 0.0), n("b", 64.0, 2.0, 2.0, 0.8)];
    assert_eq!(
        shape(&flip_time(&notes, &all(&notes))),
        [(64.0, 0.0, 2.0, 0.8), (60.0, 3.0, 1.0, 0.8)]
    );
    assert_eq!(
        flip_pitch(&notes, &all(&notes))
            .iter()
            .map(|x| x.pitch)
            .collect::<Vec<_>>(),
        [64.0, 60.0]
    );
}

#[test]
fn velocity_ramp_in_time_order() {
    let notes = [d("b", 60.0, 4.0), d("a", 60.0, 0.0), d("c", 60.0, 8.0)];
    let out = velocity_ramp(&notes, &all(&notes), 0.2, 1.0);
    let v = |id| (get(&out, id).vel * 100.0).round() / 100.0;
    assert_eq!([v("a"), v("b"), v("c")], [0.2, 0.6, 1.0]);
}

#[test]
fn snap_to_scale_prefers_down_on_ties() {
    let minor = SCALES.iter().find(|s| s.0 == "Minor").unwrap().1;
    let notes = [d("a", 70.0, 0.0), d("b", 69.0, 0.0), d("c", 61.0, 0.0)];
    assert_eq!(
        snap_to_scale(&notes, &all(&notes), 9, minor)
            .iter()
            .map(|x| x.pitch)
            .collect::<Vec<_>>(),
        [69.0, 69.0, 60.0]
    );
}

#[test]
fn transpose_and_nudge_clamped() {
    let notes = [d("a", 127.0, 0.0), d("b", 60.0, 0.5)];
    assert_eq!(
        transpose(&notes, &all(&notes), 12.0)
            .iter()
            .map(|x| x.pitch)
            .collect::<Vec<_>>(),
        [127.0, 72.0]
    );
    assert_eq!(
        nudge(&notes, &ids(&["b"]), -1.0)
            .iter()
            .map(|x| x.start)
            .collect::<Vec<_>>(),
        [0.0, 0.0]
    );
}

#[test]
fn box_selection() {
    let notes = [
        n("a", 60.0, 0.0, 2.0, 0.8),
        d("b", 62.0, 4.0),
        d("c", 70.0, 1.0),
    ];
    assert_eq!(notes_in_box(&notes, 1.0, 4.5, 59.0, 63.0), ids(&["a", "b"]));
}

#[test]
fn copy_paste_and_duplicate() {
    let notes = [d("a", 60.0, 4.0), d("b", 64.0, 6.0), d("c", 50.0, 0.0)];
    let clip = copy(&notes, &ids(&["a", "b"]));
    assert_eq!(
        clip,
        [
            NoteShape {
                pitch: 60.0,
                start: 0.0,
                len: 1.0,
                vel: 0.8
            },
            NoteShape {
                pitch: 64.0,
                start: 2.0,
                len: 1.0,
                vel: 0.8
            },
        ]
    );
    let (pasted, new_ids) = paste(&notes, &clip, 16.0);
    assert_eq!(pasted.len(), 5);
    let added: Vec<Note> = pasted
        .iter()
        .filter(|x| new_ids.contains(&x.id))
        .cloned()
        .collect();
    assert_eq!(
        shape(&added),
        [(60.0, 16.0, 1.0, 0.8), (64.0, 18.0, 1.0, 0.8)]
    );

    let notes = [n("a", 60.0, 4.0, 2.0, 0.8), n("b", 64.0, 6.0, 2.0, 0.8)];
    let (out, new_ids) = duplicate(&notes, &all(&notes));
    let added: Vec<Note> = out
        .iter()
        .filter(|x| new_ids.contains(&x.id))
        .cloned()
        .collect();
    assert_eq!(
        shape(&added).iter().map(|x| x.1).collect::<Vec<_>>(),
        [8.0, 10.0]
    );
}

#[test]
fn chord_stamps_key_detection_and_chord_names() {
    use openbeats_app::note_tools::{chord_at, detect_key, stamp_pitches, CHORD_STAMPS, SCALES};
    let minor = SCALES[1].1;
    // A minor triad in key on A3, and on G#3 snapping down to G.
    assert_eq!(
        stamp_pitches(&CHORD_STAMPS[1], 57, 9, minor),
        vec![57, 60, 64]
    );
    assert_eq!(
        stamp_pitches(&CHORD_STAMPS[1], 56, 9, minor),
        vec![55, 59, 62]
    );
    assert_eq!(
        stamp_pitches(&CHORD_STAMPS[2], 60, 0, &[]),
        vec![60, 64, 67, 71]
    );
    assert_eq!(
        stamp_pitches(&CHORD_STAMPS[14], 120, 0, &[]),
        vec![120, 127]
    );
    let note = |pitch: f64, start: f64| openbeats_app::model::Note {
        id: format!("n{pitch}{start}"),
        pitch,
        start,
        len: 4.0,
        vel: 0.8,
        extra: Default::default(),
    };
    let notes = vec![
        note(57.0, 0.0),
        note(60.0, 0.0),
        note(64.0, 0.0),
        note(62.0, 4.0),
    ];
    assert_eq!(chord_at(&notes, 1.0).as_deref(), Some("Am"));
    assert_eq!(chord_at(&notes, 5.0), None);
    assert_eq!(detect_key(&[]), None);
    assert!(detect_key(&notes).is_some());
}

#[test]
fn flam_adds_a_quieter_grace_note_before_each_pick() {
    let notes = vec![d("a", 60.0, 4.0), d("b", 62.0, 0.0)];
    let out = flam(&notes, &all(&notes), 0.25, 0.5);
    // "b" starts at 0 and has no room for a grace note.
    assert_eq!(out.len(), 3);
    let g = out.iter().find(|x| x.start == 3.75).unwrap();
    assert_eq!((g.pitch, r4(g.len), r4(g.vel)), (60.0, 0.25, 0.4));
}

#[test]
fn fold_to_range_moves_by_octaves() {
    let notes = vec![d("a", 40.0, 0.0), d("b", 90.0, 1.0), d("c", 65.0, 2.0)];
    let out = fold_to_range(&notes, &all(&notes), 60, 72);
    let p: Vec<f64> = out.iter().map(|x| x.pitch).collect();
    assert_eq!(p, vec![64.0, 66.0, 65.0]);
}

#[test]
fn shape_velocity_follows_the_wave() {
    let notes: Vec<Note> = (0..5)
        .map(|i| d(&format!("n{i}"), 60.0, i as f64 * 4.0))
        .collect();
    let out = shape_velocity(&notes, &all(&notes), Wave::Saw, 1.0, 0.2, 1.0);
    // The span runs from the first start to the last note's end (0..17).
    let v: Vec<f64> = out.iter().map(|x| r4(x.vel)).collect();
    assert_eq!(v, vec![0.2, 0.3882, 0.5765, 0.7647, 0.9529]);
    assert_eq!(r4(wave_at(Wave::Triangle, 0.5)), 1.0);
    assert_eq!(r4(wave_at(Wave::Square, 0.75)), -1.0);
}

#[test]
fn dice_is_repeatable_and_stays_in_the_scale() {
    let minor = SCALES[1].1;
    let o = DiceOptions {
        steps: 32.0,
        grid: 1.0,
        density: 0.5,
        low: 57,
        range: 12,
        root: 9,
        scale: minor,
        seed: 7,
    };
    let (a, b) = (dice(&o), dice(&o));
    assert!(!a.is_empty());
    assert_eq!(shape(&a), shape(&b));
    for n in &a {
        let rel = ((n.pitch as i32) - 9).rem_euclid(12) as u8;
        assert!(minor.contains(&rel), "{} out of A minor", n.pitch);
        assert!(n.start + n.len <= 32.0 + 1e-9);
        assert!((57.0..=69.0).contains(&n.pitch));
    }
    // Nothing overlaps: notes are laid end to end.
    let mut s = shape(&a);
    s.sort_by(|x, y| x.1.total_cmp(&y.1));
    assert!(s.windows(2).all(|w| w[0].1 + w[0].2 <= w[1].1 + 1e-9));
}

#[test]
fn thin_out_keeps_removes_or_doubles_in_time_order() {
    let notes: Vec<Note> = (0..6)
        .map(|i| n(&format!("n{i}"), 60.0, i as f64 * 2.0, 2.0, 0.8))
        .collect();
    assert_eq!(thin_out(&notes, &all(&notes), Thin::Half).len(), 3);
    assert_eq!(thin_out(&notes, &all(&notes), Thin::DropThird).len(), 4);
    let doubled = thin_out(&notes, &ids(&["n0"]), Thin::Double);
    assert_eq!(doubled.len(), 7);
    let starts: Vec<f64> = doubled
        .iter()
        .filter(|x| x.start < 2.0)
        .map(|x| x.start)
        .collect();
    assert_eq!(starts, vec![0.0, 1.0]);
}

#[test]
fn articulations() {
    let notes = vec![n("a", 60.0, 0.0, 4.0, 0.5), n("b", 62.0, 6.0, 2.0, 0.5)];
    let st = articulate(&notes, &all(&notes), Articulation::Staccato);
    assert_eq!(st[0].len, 2.0);
    let te = articulate(&notes, &all(&notes), Articulation::Tenuto);
    assert_eq!(r4(te.iter().find(|x| x.id == "a").unwrap().len), 5.9);
    let ac = articulate(&notes, &all(&notes), Articulation::Accents);
    assert_eq!(r4(ac[0].vel), 0.7);
    assert_eq!(r4(ac[1].vel), 0.35);
}

#[test]
fn riff_and_progression_generate_in_key() {
    let minor = SCALES[1].1;
    let r = riff(9, minor, 2, 0, 4, 3);
    assert!(!r.is_empty());
    assert!(r
        .iter()
        .all(|n| minor.contains(&(((n.pitch as i32) - 9).rem_euclid(12) as u8))));
    assert!(r.iter().all(|n| n.start + n.len <= 32.0 + 1e-6));
    let p = progression(0, SCALES[2].1, "pop", 4, 3);
    // Four bars of three-note chords, one per bar.
    assert_eq!(p.len(), 12);
    let starts: std::collections::BTreeSet<i64> = p.iter().map(|n| n.start as i64).collect();
    assert_eq!(starts.into_iter().collect::<Vec<_>>(), vec![0, 16, 32, 48]);
    assert!(p.iter().all(|n| n.len == 16.0));
}
