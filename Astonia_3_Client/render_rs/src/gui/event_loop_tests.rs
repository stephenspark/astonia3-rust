use super::*;

#[test]
fn compute_tick_interval_tracks_exact_24hz_and_smoothly_corrects_drift() {
    assert!((compute_tick_interval_ms(1) - (1000.0 / 24.0)).abs() < 1e-6);
    assert!((compute_tick_interval_ms(2) - (1000.0 / 24.0)).abs() < 1e-6);
    assert!(compute_tick_interval_ms(0) > (1000.0 / 24.0));
    assert!(compute_tick_interval_ms(3) < (1000.0 / 24.0));
    assert!(compute_tick_interval_ms(5) < compute_tick_interval_ms(3));
}
