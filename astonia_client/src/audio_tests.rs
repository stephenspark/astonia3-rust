use super::*;

#[test]
fn ambient_score_generates_bounded_stereo_audio_across_all_moods() {
    let mut score = AmbientScore::new(48000);
    for (indoor, night, area_id) in [
        (false, false, 1), // DayTown
        (false, true, 1),  // NightWilds
        (true, false, 3),  // Dungeon
        (true, true, 15),  // DeepRealm
    ] {
        score.set_mood(indoor, night, area_id);
        let mut energy = 0.0f64;
        let mut peak = 0.0f32;
        let mut stereo_diff = 0.0f64;
        // Advance 2 seconds so fade-in, crossfade, and Karplus-Strong harp notes all trigger
        for _ in 0..96000 {
            let (l, r) = score.next_stereo(false);
            assert!(l.is_finite() && r.is_finite());
            peak = peak.max(l.abs()).max(r.abs());
            energy += (l * l + r * r) as f64;
            stereo_diff += (l - r).abs() as f64;
        }
        assert!(energy > 1.0, "expected audible energy for area {area_id}");
        assert!(peak < 1.0, "expected headroom below clipping (peak={peak})");
        assert!(stereo_diff > 0.1, "expected stereo width for area {area_id}");
    }
}

#[test]
fn ambient_score_fades_out_when_custom_wav_active() {
    let mut score = AmbientScore::new(48000);
    for _ in 0..48000 {
        let _ = score.next_stereo(false);
    }
    assert!(score.synth_fade > 0.4);
    for _ in 0..(48000 * 3) {
        let _ = score.next_stereo(true);
    }
    assert_eq!(score.next_stereo(true), (0.0, 0.0));
}

#[test]
fn synthesized_ui_click_and_footsteps_are_bounded_and_audible() {
    for samples in [synth_ui_click(), synth_footstep(true), synth_footstep(false)] {
        assert!(samples.len() >= 400);
        let mut peak = 0.0f32;
        let mut energy = 0.0f32;
        for s in samples {
            assert!(s.is_finite());
            peak = peak.max(s.abs());
            energy += s * s;
        }
        assert!(peak < 0.8 && peak > 0.02, "unexpected peak={peak}");
        assert!(energy > 0.01, "expected audible energy={energy}");
    }
}

#[test]
fn pitch_jitter_varies_combat_sfx_within_bounds_and_keeps_chimes_pure() {
    let mut rng = 0x1234_5678;
    assert_eq!(pitch_jitter_factor(41, &mut rng), 1.0); // SFX_CHIME stays pure
    let mut min_f = f64::MAX;
    let mut max_f = f64::MIN;
    for _ in 0..64 {
        let f = pitch_jitter_factor(7, &mut rng); // SFX_HIT
        assert!((0.95..=1.05).contains(&f), "jitter out of bounds: {f}");
        min_f = min_f.min(f);
        max_f = max_f.max(f);
    }
    assert!(max_f - min_f > 0.03, "expected audible pitch variation");
}
