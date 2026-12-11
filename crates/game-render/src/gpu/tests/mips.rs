use super::*;

/// A phone's cap drops a model texture's levels over it and never its last (P223), and a
/// picture's levels are made whole whatever the cap: a sprite reads its texels.
#[test]
fn the_phone_cap_is_for_model_textures() {
    let t = Texture { width: 1024, height: 256, rgba: vec![255; 1024 * 256 * 4] };
    let mips = Mips::of(&t, 0);
    assert_eq!((mips.0[0].0, mips.0[0].1), (1024, 256), "Mips::of keeps the full size");
    assert_eq!(levels_over(&mips.0, 512), 1);
    assert_eq!(levels_over(&mips.0, 0), 0);
    assert_eq!(levels_over(&mips.0[mips.0.len() - 1..], 1), 0, "the smallest level stays");
}

/// A lean world's page (P301a) is held at a level of its own mip chain: a 256 page in a 128
/// layer is the chain from its 128 level down, the same bytes, not a resample; one the
/// layer's size is its whole chain, and one smaller is still resampled up to it.
#[test]
fn a_lean_page_is_its_own_smaller_level() {
    assert_eq!((capped_size((256, 256), 128), capped_size((512, 256), 256), capped_size((128, 128), 128), capped_size((256, 256), 0)), ((128, 128), (256, 128), (128, 128), (256, 256)));
    let rgba: Vec<u8> = (0..256 * 256 * 4).map(|i| (i * 7 % 251) as u8).collect();
    let t = Texture { width: 256, height: 256, rgba };
    let whole = mips(&t);
    let lean = page_layer_mips(&t, (128, 128));
    assert_eq!(lean.len(), whole.len() - 1);
    assert!(lean.iter().zip(&whole[1..]).all(|(a, b)| a == b), "the 128 level and on, as they are");
    assert_eq!(page_layer_mips(&t, (256, 256)), whole);
    let up = page_layer_mips(&Texture { width: 64, height: 64, rgba: vec![9; 64 * 64 * 4] }, (128, 128));
    assert_eq!((up[0].0, up[0].1, up.len()), (128, 128, 8));
}

/// A sparse cut-out (one solid texel in eight, scattered, as twigs are) and a solid block beside it in one
/// 256x256 texture: each of its smaller levels, read bilinearly, covers within a tenth of the
/// full size's share of each half at the cutoff (V58), where the plain box mips thin the sparse
/// half to nothing by the third level; and a texture whose levels need no help is left as its
/// plain mips have it.
#[test]
fn cut_out_mips_keep_the_full_sizes_coverage() {
    let n = 256;
    let rgba = (0..n * n)
        .flat_map(|i| {
            let (x, y) = (i % n, i / n);
            // The sparse half's texels by a hash of their place, about one in eight solid.
            let hash = ((x * 7919 + y * 104_729) as u32).wrapping_mul(0x9e37_79b9) >> 29;
            let solid = if x < n / 2 { hash == 0 } else { (n / 2 + 32..n - 32).contains(&x) && (32..n - 32).contains(&y) };
            [90, 140, 60, if solid { 255 } else { 0 }]
        })
        .collect();
    let t = Texture { width: n, height: n, rgba };
    let share = |px: &[u8], w: usize, half: usize| filtered_share(px, w, w, (half * w / 2, 0, (half + 1) * w / 2, w), 128);
    let (plain, kept) = (mips(&t), mips_keeping(&t, 128));
    let want = [0, 1].map(|half| share(&t.rgba, n, half));
    for (level, ((w, _, a), (_, _, b))) in plain.iter().zip(&kept).enumerate().skip(1).take(5) {
        let w = *w as usize;
        for half in [0, 1] {
            let (p, k) = (share(a, w, half), share(b, w, half));
            println!("level {level}, half {half}: plain {p:.3}, kept {k:.3}, full size {:.3}", want[half]);
            assert!((k - want[half]).abs() <= 0.1 * want[half], "level {level}, half {half}: {k:.3} against {:.3}", want[half]);
            if half == 0 && level >= 3 {
                assert!(p < 0.5 * want[0], "the plain mips keep the sparse half at level {level}: {p:.3}");
            }
        }
    }
    assert_eq!(mips_keeping(&t, 0), plain);
    let start = std::time::Instant::now();
    let big = Texture { width: 512, height: 512, rgba: [t.rgba.clone(), t.rgba.clone(), t.rgba.clone(), t.rgba].concat() };
    mips_keeping(&big, 128);
    println!("a 512x512 cut-out's levels in {:.0} ms", start.elapsed().as_secs_f64() * 1000.0);
}

/// V129: an opaque material's alpha is a gloss mask, not holes. The cars' tire texture keeps its
/// rubber at alpha 0 beside white at 255; its levels keep the rubber dark, as the full size has
/// it, where the cut-out levels paint it with the coarser levels' white. A cut-out, a blended
/// material and one that keeps its coverage still get theirs.
#[test]
fn an_opaque_materials_levels_ignore_its_alpha() {
    let n = 64;
    let rgba = (0..n * n).flat_map(|i| if i % n < n / 4 { [255, 255, 255, 255] } else { [40, 40, 40, 0] }).collect();
    let t = Texture { width: n, height: n, rgba };
    let tire = Surface { cutoff: 0, ..Surface::default() };
    assert_eq!(mip_keep(&tire), SOLID_MIPS);
    let solid = Mips::of(&t, mip_keep(&tire)).0;
    let holes = Mips::of(&t, 0).0;
    assert_eq!(solid.len(), holes.len());
    // A rubber texel well inside the dark part, at every level down to 4x4.
    for (level, ((w, _, a), (_, _, b))) in solid.iter().zip(&holes).enumerate().take(5) {
        let i = ((*w as usize / 2) * *w as usize + *w as usize * 3 / 4) * 4;
        assert_eq!(&a[i..i + 3], &[40, 40, 40], "level {level}: the rubber is not its own colour");
        if level > 0 {
            assert_eq!(&b[i..i + 3], &[255, 255, 255], "level {level}: the cut-out levels no longer fill holes");
        }
    }
    assert_eq!(mip_keep(&Surface::default()), 0, "a cut-out");
    assert_eq!(mip_keep(&Surface { cutoff: 0, blend: true, ..Surface::default() }), 0, "blended");
    assert_eq!(mip_keep(&Surface { cutoff: 0, additive: true, ..Surface::default() }), 0, "additive");
    assert_eq!(mip_keep(&Surface { cutoff: 0, depth_cutoff: 64, ..Surface::default() }), 0, "depth by alpha");
    // B101: a blended cut-out (the supercross seats: GEQUAL 80, a failing texel kept in colour)
    // filters its clear texels' own colour in, as the GS does; an additive one still repaints them.
    assert_eq!(mip_keep(&Surface { cutoff: 0, depth_cutoff: 161, blend: true, ..Surface::default() }), SOLID_MIPS, "the seats");
    assert_eq!(mip_keep(&Surface { cutoff: 161, blend: true, ..Surface::default() }), SOLID_MIPS, "blended cut-out");
    assert_eq!(mip_keep(&Surface { cutoff: 161, blend: true, additive: true, ..Surface::default() }), 0, "additive cut-out");
    assert_eq!(mip_keep(&Surface { cutoff: 128, keep_coverage: true, ..Surface::default() }), 128);
    assert_eq!(mip_keep(&Surface { cutoff: 1, keep_coverage: true, ..Surface::default() }), 2);
}

/// B101a: a solid material's levels are the disc's own where it has them, box filters under the
/// disc's smallest; any other material's, or levels that do not halve from the picture, are the
/// box filters alone.
#[test]
fn a_solid_materials_levels_are_the_discs_own() {
    let grey = |n: usize, v: u8| Texture { width: n, height: n, rgba: [v, v, v, 255].repeat(n * n) };
    let t = grey(8, 200);
    let disc = [grey(4, 10), grey(2, 20)];
    let mips = Mips::of_levels(&t, SOLID_MIPS, Some(&disc)).0;
    let firsts: Vec<_> = mips.iter().map(|(w, h, px)| (*w, *h, px[0])).collect();
    assert_eq!(firsts, [(8, 8, 200), (4, 4, 10), (2, 2, 20), (1, 1, 20)]);
    let boxed = Mips::of(&t, SOLID_MIPS).0;
    assert_eq!(Mips::of_levels(&t, SOLID_MIPS, None).0, boxed);
    assert_eq!(Mips::of_levels(&t, SOLID_MIPS, Some(&[grey(2, 10)])).0, boxed, "a level of the wrong size");
    assert_eq!(Mips::of_levels(&t, 0, Some(&disc)).0, Mips::of(&t, 0).0, "levels that repaint holes");
    assert_eq!(Mips::of_levels(&t, 128, Some(&disc)).0, Mips::of(&t, 128).0, "levels that keep coverage");
}

/// B101a: the level the original reads at a depth reaches the shader for a material that reads
/// levels, and not for one that keeps its coverage (whose levels are made for it) or reads none.
#[test]
fn a_materials_level_rule_reaches_the_shader() {
    let rails = crate::scene::TextureLod { levels: 2, fixed: false, l: 0, k: -113, nearest: true };
    let s = Surface { lod: rails, ..Surface::default() };
    assert_eq!(lod_uniform(&s, 0, 0), [2.0, -113.0 / 16.0, 1.0, 1.0]);
    assert_eq!(lod_uniform(&Surface { lod: crate::scene::TextureLod { fixed: true, nearest: false, l: 2, ..rails }, ..s }, 0, 0), [2.0, -113.0 / 16.0, 4.0, 2.0]);
    // A phone's cap leaving one level out is counted off in the shader.
    assert_eq!(lod_uniform(&s, 1, 0), [2.0, -113.0 / 16.0, 1.0, 5.0]);
    // B104: a replacement four times the disc's size reads two levels further down.
    assert_eq!(lod_uniform(&s, 0, 2), [2.0, -113.0 / 16.0, 1.0, 129.0]);
    assert_eq!(lod_uniform(&Surface { keep_coverage: true, ..s }, 0, 2), [0.0; 4]);
    assert_eq!(lod_uniform(&Surface::default(), 0, 0), [0.0; 4]);
}

/// B150: Glamis' bush material (`nat03eco.psm`: blended, alpha over 120, no `MipMap_1`) is read at
/// its full size alone, and the shader is told so, with the phone's cap and a replacement's size;
/// a plain cut-out, our Crisp foliage's cut-out (V58, V85) and a material that names levels are not.
#[test]
fn a_blended_cut_out_with_no_levels_reads_its_full_size() {
    let bush = Surface { cutoff: 242, blend: true, ..Surface::default() };
    assert!(full_size_only(&bush));
    assert!(!full_size_only(&crate::eco::cut_out(bush)), "cut out (Crisp foliage): its own levels");
    assert_eq!(lod_uniform(&bush, 1, 2), [0.0, 0.0, 0.0, (FULL_SIZE | 1 << 2 | 2 << 6) as f32]);
    assert!(!full_size_only(&Surface::default()), "a plain cut-out reads its levels");
    assert!(!full_size_only(&Surface { cutoff: 0, depth_cutoff: 0, ..Surface::default() }), "opaque");
    assert!(!full_size_only(&Surface { cutoff: 0, blend: true, additive: true, ..Surface::default() }), "additive");
    let rails = crate::scene::TextureLod { levels: 2, fixed: false, l: 0, k: -113, nearest: true };
    assert!(!full_size_only(&Surface { lod: rails, ..bush }), "levels named: the original's own rule (B101a)");
    assert!(MESH_WGSL.contains(&format!("& {FULL_SIZE}u")), "the shader reads the same bit");
}
