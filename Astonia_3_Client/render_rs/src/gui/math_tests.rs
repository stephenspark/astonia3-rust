use super::*;

#[test]
fn mil_rank_thresholds() {
    assert_eq!(mil_rank(0), 0);
    assert_eq!(mil_rank(1), 1);
    assert_eq!(mil_rank(7), 1);
    assert_eq!(mil_rank(8), 2);
    assert_eq!(mil_rank(27), 3);
}

#[test]
fn trans_date_wraps_hours_and_minutes() {
    let mut hour = -1;
    let mut min = -1;
    trans_date(0, &mut hour, &mut min);
    assert_eq!((hour, min), (0, 0));

    trans_date(HOURLEN * 13 + MINLEN * 42, &mut hour, &mut min);
    assert_eq!((hour, min), (13, 42));

    trans_date(DAYLEN + HOURLEN * 2 + MINLEN * 5, &mut hour, &mut min);
    assert_eq!((hour, min), (2, 5));
}

#[test]
fn mtos_stom_round_trip_with_offsets() {
    set_mapoff(400, 300, 10, 10);
    set_mapadd(7, -3);

    // Visible map coordinates are non-negative (`0..MAPDX`, `0..MAPDY`).
    for &(mx, my) in &[(0, 0), (5, 7), (12, 3), (30, 28)] {
        let mut sx = 0;
        let mut sy = 0;
        mtos(mx, my, &mut sx, &mut sy);

        let mut rx = 0;
        let mut ry = 0;
        stom(sx, sy, &mut rx, &mut ry);
        assert_eq!((rx, ry), (mx, my), "round-trip failed for ({mx}, {my})");
    }

    // Negative `mapx` truncates toward zero in original `stom` integer division.
    let (mut sx, mut sy, mut rx, mut ry) = (0, 0, 0, 0);
    mtos(-4, 9, &mut sx, &mut sy);
    stom(sx, sy, &mut rx, &mut ry);
    assert_eq!((rx, ry), (-3, 9));
}
