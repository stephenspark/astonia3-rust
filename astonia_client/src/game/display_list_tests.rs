use super::*;

#[test]
fn dl_autogrid_duplicates_previous_entry_with_opposite_grids() {
    unsafe {
        DL_BUF.with_borrow_mut(|b| b.dlused = 0);
        let dllast = dl_next_set(100, 12345, 320, 240, 4);
        assert!(!dllast.is_null());

        let dl = dl_autogrid();
        assert_ne!(dl, dllast);
        assert_eq!((*dl).ddfx.sprite, 12345);
        assert_eq!((*dl).layer, 100 + GMEGRD_LAYADD);
        assert_ne!((*dl).ddfx.grid, (*dllast).ddfx.grid);
        assert!(
            ((*dl).ddfx.grid == DDFX_LEFTGRID && (*dllast).ddfx.grid == DDFX_RIGHTGRID)
                || ((*dl).ddfx.grid == DDFX_RIGHTGRID && (*dllast).ddfx.grid == DDFX_LEFTGRID)
        );
    }
}

#[test]
fn dl_autogrid_skips_dummy_slot_at_multiple_of_16_boundary() {
    unsafe {
        DL_BUF.with_borrow_mut(|b| b.dlused = 0);
        let mut last = ptr::null_mut();
        for i in 0..15 {
            last = dl_next_set(200 + i, 54321 + i, 100 + i, 200, 3);
        }
        assert!(!last.is_null());
        // With dlused == 15, the next dl_next() hits dlused == 16 (DLC_DUMMY) and recurses to 17.
        let dl = dl_autogrid();
        assert_ne!(dl, last);
        assert_eq!((*dl).ddfx.sprite, (*last).ddfx.sprite);
        assert_eq!((*dl).layer, (*last).layer + GMEGRD_LAYADD);
        assert_ne!((*dl).ddfx.grid, (*last).ddfx.grid);
        assert_ne!((*dl).call, DLC_DUMMY);
    }
}
