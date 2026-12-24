use super::*;

fn dl_entry(pos: usize) -> CDl {
    DL_BUF.with_borrow(|b| b.dllist_vec[b.dlsort_vec[pos]])
}

#[test]
fn dl_autogrid_duplicates_previous_entry_with_opposite_grids() {
    DL_BUF.with_borrow_mut(|b| b.dlused = 0);
    let dllast_ptr = dl_next_set(100, 12345, 320, 240, 4);
    assert!(!dllast_ptr.is_null());
    let prev_pos = DL_BUF.with_borrow(|b| (b.dlused - 1) as usize);

    let dl_ptr = dl_autogrid();
    assert_ne!(dl_ptr, dllast_ptr);
    let new_pos = DL_BUF.with_borrow(|b| (b.dlused - 1) as usize);
    let prev = dl_entry(prev_pos);
    let dl = dl_entry(new_pos);

    assert_eq!(dl.ddfx.sprite, 12345);
    assert_eq!(dl.layer, 100 + GMEGRD_LAYADD);
    assert_ne!(dl.ddfx.grid, prev.ddfx.grid);
    assert!(
        (dl.ddfx.grid == DDFX_LEFTGRID && prev.ddfx.grid == DDFX_RIGHTGRID)
            || (dl.ddfx.grid == DDFX_RIGHTGRID && prev.ddfx.grid == DDFX_LEFTGRID)
    );
}

#[test]
fn dl_autogrid_skips_dummy_slot_at_multiple_of_16_boundary() {
    DL_BUF.with_borrow_mut(|b| b.dlused = 0);
    let mut last_ptr = ptr::null_mut();
    for i in 0..15 {
        last_ptr = dl_next_set(200 + i, 54321 + i, 100 + i, 200, 3);
    }
    assert!(!last_ptr.is_null());
    let prev_pos = DL_BUF.with_borrow(|b| (b.dlused - 1) as usize);

    // With dlused == 15, the next dl_next() hits dlused == 16 (DLC_DUMMY) and advances to 17.
    let dl_ptr = dl_autogrid();
    assert_ne!(dl_ptr, last_ptr);
    let new_pos = DL_BUF.with_borrow(|b| (b.dlused - 1) as usize);
    let prev = dl_entry(prev_pos);
    let dl = dl_entry(new_pos);

    assert_eq!(dl.ddfx.sprite, prev.ddfx.sprite);
    assert_eq!(dl.layer, prev.layer + GMEGRD_LAYADD);
    assert_ne!(dl.ddfx.grid, prev.ddfx.grid);
    assert_ne!(dl.call, DLC_DUMMY);
}
