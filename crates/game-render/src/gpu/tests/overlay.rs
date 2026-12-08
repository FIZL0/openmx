use super::*;

#[test]
fn an_overlay_keeps_only_what_it_touched() {
    // A 4x3 layer that filled one pixel red at (1, 1) and halved the one at (2, 2).
    let (w, h) = (4, 3);
    let mut black = vec![0u8; w * h * 3];
    let mut white = vec![255u8; w * h * 3];
    for (frame, under) in [(&mut black, 0u8), (&mut white, 255u8)] {
        frame[(w + 1) * 3..(w + 1) * 3 + 3].copy_from_slice(&[255, 0, 0]);
        let half = under / 2;
        frame[(2 * w + 2) * 3..(2 * w + 2) * 3 + 3].copy_from_slice(&[half; 3]);
    }
    let p = Patch::of(&black, &white, w, h, (10, 20)).expect("it touched two pixels");
    assert_eq!(p.rect, [11, 21, 2, 2]);
    // The fill: nothing of what is under, all of the red.
    assert_eq!(&p.mul[..3], &[0, 0, 0]);
    assert_eq!(&p.add[..3], &[255, 0, 0]);
    // The halving: half of what is under, nothing added.
    assert_eq!(&p.mul[9..12], &[127; 3]);
    assert_eq!(&p.add[9..12], &[0; 3]);
    // An untouched pixel inside the rectangle passes the frame through.
    assert_eq!(&p.mul[3..6], &[255; 3]);
    assert!(Patch::of(&vec![0; 12], &vec![255; 12], 2, 2, (0, 0)).is_none());
}

/// [`Patch::of`]'s quick search (V30) finds the rectangle the plain one does: every row and column
/// looked at, for layers touched in scattered spots of every size.
#[test]
fn an_overlay_finds_the_rectangle_the_plain_search_finds() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    for _ in 0..500 {
        let (w, h) = (1 + next(40), 1 + next(30));
        let mut black = vec![0u8; w * h * 3];
        let mut white = vec![255u8; w * h * 3];
        for _ in 0..next(6) {
            let (x, y, c) = (next(w), next(h), next(3));
            match next(2) {
                0 => black[(y * w + x) * 3 + c] = 1 + next(255) as u8,
                _ => white[(y * w + x) * 3 + c] = next(255) as u8,
            }
        }
        let touched = |x: usize, y: usize| {
            let i = (y * w + x) * 3;
            black[i..i + 3] != [0; 3] || white[i..i + 3] != [255; 3]
        };
        let spots: Vec<(usize, usize)> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| touched(x, y)).collect();
        let found = Patch::of(&black, &white, w, h, (3, 5)).map(|p| p.rect);
        let plain = (!spots.is_empty()).then(|| {
            let (x0, x1) = (spots.iter().map(|s| s.0).min().unwrap(), spots.iter().map(|s| s.0).max().unwrap());
            let (y0, y1) = (spots.iter().map(|s| s.1).min().unwrap(), spots.iter().map(|s| s.1).max().unwrap());
            [3 + x0 as u32, 5 + y0 as u32, (x1 - x0 + 1) as u32, (y1 - y0 + 1) as u32]
        });
        assert_eq!(found, plain, "{w}x{h}, touched at {spots:?}");
    }
}
