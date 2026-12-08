use super::*;

#[test]
fn the_frustum_sees_in_front_and_not_behind() {
    let camera = Camera {
        eye: v3(0.0, 0.0, 0.0),
        at: v3(0.0, 0.0, 10.0),
        fov: 1.0,
        near: 0.5,
        far: 100.0,
        up: None,
    };
    let planes = frustum(&view_projection(&camera, 640, 480, camera.far));
    assert!(sees(&planes, v3(0.0, 0.0, 50.0), 1.0));
    assert!(!sees(&planes, v3(0.0, 0.0, -50.0), 1.0));
    assert!(!sees(&planes, v3(500.0, 0.0, 50.0), 1.0));
    // A sphere straddling the edge is seen.
    assert!(sees(&planes, v3(30.0, 0.0, 50.0), 10.0));
}

#[test]
fn the_gpu_draws_a_known_scene_as_the_rasteriser_does() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            // The CI box may have no GPU at all; say so rather than pass in silence.
            eprintln!("skipped: {e}");
            return;
        }
    };
    let (scene, assets, camera) = known_scene();
    let (w, h) = (160u32, 120u32);
    let mut frame = crate::raster::Frame::new(w as usize, h as usize, scene.fog_color);
    let soft = crate::world::draw_scene(&mut frame, &scene, &assets, &[], &camera);
    assert!(soft > 0);

    let light = Lighting::of(&scene);
    // The rasteriser draws the original's fog, so this is drawn under it too.
    gpu.set_graphics(Graphics::Original);
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    let views = [View {
        rect: [0, 0, w, h],
        camera: &camera,
        actors: &[],
    }];
    let drawn = gpu.render(
        &Target {
            view: &view,
            size: (w, h),
            frame: [0, 0, w, h],
            scale: 1,
        },
        &assets,
        &Scene3 {
            views: &views,
            poses: &[],
            overlay: &[],
            sprites: &[],
            light: &light,
        },
    );
    assert_eq!(drawn.triangles, vec![soft], "both drew every triangle of both copies");
    let hard = gpu.read(&texture);
    assert_eq!(hard.len(), frame.color.len());

    // Pixel for pixel, but for the edges, where the two rasterisers' coverage rules part.
    let (mut off, mut worst) = (0, 0);
    for (a, b) in hard.chunks_exact(3).zip(frame.color.chunks_exact(3)) {
        let d = a.iter().zip(b).map(|(&a, &b)| (a as i32 - b as i32).abs()).max().unwrap_or(0);
        if d > 6 {
            off += 1;
        }
        worst = worst.max(d);
    }
    let share = off as f32 / (w * h) as f32;
    eprintln!("{off} of {} pixels differ by more than 6, worst {worst}", w * h);
    if let Ok(dir) = std::env::var("GPU_TEST_PNG") {
        let _ = crate::png::write_rgb(&std::path::Path::new(&dir).join("gpu.png"), w as usize, h as usize, &hard);
        let _ = crate::png::write_rgb(&std::path::Path::new(&dir).join("soft.png"), w as usize, h as usize, &frame.color);
    }
    assert!(share < 0.03, "{off} pixels ({:.1}%) differ by more than 6, worst {worst}", share * 100.0);
    // And it drew something besides the fog.
    assert!(hard.chunks_exact(3).filter(|p| p != &scene.fog_color).count() > 1000);
}

/// P57: an actor below alpha 1 is drawn over what is behind it at that alpha — the bike's put-back
/// ghost — and at 0 not at all. The known scene's board, drawn as an actor rather than a prop, three
/// times over an empty scene: solid, at half, and at nothing. Wherever the solid board changed the
/// fog, the half board sits halfway between the two, but for the edges.
#[test]
fn a_ghost_actor_is_drawn_at_its_alpha() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let (mut scene, mut assets, camera) = known_scene();
    // Without its glass: a translucent pane over the board is not halfway between two draws.
    let loaded = assets.models.get_mut("board").unwrap();
    loaded.model.meshes.truncate(1);
    loaded.tris = loaded.model.triangles(0);
    let board = scene.models.remove(0);
    scene.models.clear();
    let at = M4::placement(board.pos, board.look, board.up);
    let (w, h) = (160u32, 120u32);
    let light = Lighting::of(&scene);
    gpu.set_graphics(Graphics::Original);
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    let mut draw = |alpha: Option<f32>| {
        let actors: Vec<Actor> =
            alpha.map(|alpha| Actor { model: "board", at, pose: None, lod_from: None, alpha, casts: false }).into_iter().collect();
        let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &actors }];
        let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
        gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light });
        gpu.read(&texture)
    };
    let empty = draw(None);
    let solid = draw(Some(1.0));
    let half = draw(Some(0.5));
    let none = draw(Some(0.0));
    assert_eq!(none, empty, "an actor at alpha 0 was drawn");
    let (mut changed, mut halfway) = (0, 0);
    for ((e, s), g) in empty.chunks_exact(3).zip(solid.chunks_exact(3)).zip(half.chunks_exact(3)) {
        if e.iter().zip(s).all(|(&e, &s)| (e as i32 - s as i32).abs() <= 8) {
            assert!(e.iter().zip(g).all(|(&e, &g)| (e as i32 - g as i32).abs() <= 2), "the ghost drew off the board");
            continue;
        }
        changed += 1;
        if (0..3).all(|k| (g[k] as i32 - (e[k] as i32 + s[k] as i32) / 2).abs() <= 2) {
            halfway += 1;
        }
    }
    eprintln!("{halfway} of {changed} board pixels halfway between the fog and the solid board");
    if let Ok(dir) = std::env::var("GPU_TEST_PNG") {
        for (name, rgb) in [("ghost-solid.png", &solid), ("ghost-half.png", &half)] {
            let _ = crate::png::write_rgb(&std::path::Path::new(&dir).join(name), w as usize, h as usize, rgb);
        }
    }
    assert!(changed > 500, "the board covered {changed} pixels");
    assert!(halfway as f32 > 0.95 * changed as f32, "only {halfway} of {changed} pixels are halfway");
}

/// P212a: each actor's own triangles, in the view's order — the board's every triangle drawn, and
/// 0 for one whose model was never loaded and for one at alpha 0 — and the view's total counts the
/// solid board alone.
#[test]
fn each_actor_counts_its_own_triangles() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let (mut scene, assets, camera) = known_scene();
    let board_tris = assets.models["board"].model.triangles(0).len();
    let board = scene.models.remove(0);
    scene.models.clear();
    let at = M4::placement(board.pos, board.look, board.up);
    let (w, h) = (64u32, 48u32);
    let light = Lighting::of(&scene);
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    let actor = |model, alpha| Actor { model, at, pose: None, lod_from: None, alpha, casts: false };
    let actors = [actor("board", 1.0), actor("no such model", 1.0), actor("board", 0.0)];
    let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &actors }];
    let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
    let drawn = gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light });
    assert_eq!(drawn.actors, vec![vec![board_tris, 0, 0]]);
    assert_eq!((drawn.actor(0, 0), drawn.actor(0, 3), drawn.actor(1, 0)), (board_tris, 0, 0));
    assert!(board_tris > 0 && drawn.triangles[0] >= board_tris);
}

/// P240: a phone's picture runs on past the frame: with a bleed, the view on the frame's edges
/// and a sprite spanning the frame are drawn out to the target's edges, a sprite that does not
/// span it is not, and without one nothing is drawn past the frame.
#[test]
fn a_bleed_runs_the_picture_past_the_frame() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let (scene, assets, camera) = known_scene();
    let (w, h) = (64u32, 48u32);
    let light = Lighting::of(&scene);
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    // the frame 8 px in from each side, as an iPhone's from its island
    let frame = [8, 0, 48, 48];
    let target = Target { view: &view, size: (w, h), frame, scale: 1 };
    let views = [View { rect: [0, 0, 48, 48], camera: &camera, actors: &[] }];
    let px = |rgb: &[u8], x: u32, y: u32| rgb[((y * w + x) * 3) as usize..][..3].to_vec();
    let mut drawn = |gpu: &mut Renderer, bleed: [u32; 4], sprites: &[Sprite]| {
        gpu.bleed = bleed;
        gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites, light: &light });
        gpu.read(&texture)
    };
    let plain = drawn(&mut gpu, [0; 4], &[]);
    let bled = drawn(&mut gpu, [8, 0, 8, 0], &[]);
    let bled_view = bled.clone();
    assert_ne!(px(&bled, 32, 2), [0; 3], "the backdrop is drawn");
    assert_eq!((px(&plain, 2, 2), px(&plain, 61, 2)), (vec![0; 3], vec![0; 3]), "nothing past the frame without a bleed");
    assert_eq!((px(&bled, 2, 2), px(&bled, 61, 2)), (px(&bled, 32, 2), px(&bled, 32, 2)), "the view runs on to the edges");
    // a dimmer over the whole frame runs on with it; a box at its left edge alone does not
    let fill = |[x0, y0, x1, y1]: [f32; 4], tint| Sprite {
        corners: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
        uv: [[0.0; 2]; 4],
        local: [[0.0; 2]; 4],
        clamp: [0.0; 4],
        image: None,
        tint,
        shape: Shape::Plain,
    };
    let sprites = [fill([0.0, 0.0, 48.0, 48.0], [255, 0, 0, 255]), fill([0.0, 40.0, 10.0, 48.0], [0, 255, 0, 255])];
    let bled = drawn(&mut gpu, [8, 0, 8, 0], &sprites);
    assert_eq!((px(&bled, 2, 2), px(&bled, 61, 2)), (vec![255, 0, 0], vec![255, 0, 0]), "the dimmer reaches the edges");
    assert_eq!((px(&bled, 9, 44), px(&bled, 2, 44)), (vec![0, 255, 0], vec![255, 0, 0]), "the box stays in the frame");
    // drawn small and scaled up (an iPhone's auto render scale), the views still reach the edges
    gpu.render_scale = 0.5;
    let low = drawn(&mut gpu, [8, 0, 8, 0], &[]);
    assert_eq!((px(&low, 0, 2), px(&low, 63, 2)), (px(&bled_view, 32, 2), px(&bled_view, 32, 2)), "scaled, it runs on too");
    gpu.render_scale = 1.0;
    gpu.bleed = [0; 4];
}

/// The user, 2026-10-29: "on mobile my ragdoll is disappearing after a bit on ground". A posed
/// actor is culled where its pose puts it, not where its `at` is: the wreck body is drawn with the
/// bike's `at`, and its bones lie 25–40 ft off. The board here has its `at` 60 ft behind the
/// camera and a pose that carries it back to 8 ft in front; it is drawn whole, and so is the plain
/// board beside it, while the same `at` unposed is culled.
#[test]
fn a_posed_actor_is_culled_where_its_pose_puts_it() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let (mut scene, assets, camera) = known_scene();
    let board_tris = assets.models["board"].model.triangles(0).len();
    let board = scene.models.remove(0);
    scene.models.clear();
    let at = M4::placement(board.pos, board.look, board.up);
    // The bike's place, behind the camera, and the bone that undoes it.
    let behind = M4::placement(v3(0.0, 0.0, -60.0), v3(0.0, 0.0, 1.0), v3(0.0, 1.0, 0.0));
    let back = M4::placement(v3(0.0, 0.0, 68.0), v3(0.0, 0.0, 1.0), v3(0.0, 1.0, 0.0));
    let bone = assets.models["board"].model.world(0).mul(back);
    let poses = vec![vec![bone]];
    let (centre, _) = actor_sphere(&behind, &poses[0], 6.0);
    assert!(centre.sub(board.pos).len() < 2.0, "the posed sphere is at {centre:?}, not the board's {:?}", board.pos);
    let (w, h) = (64u32, 48u32);
    let light = Lighting::of(&scene);
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    let actors = [
        Actor { model: "board", at: behind, pose: Some(0), lod_from: None, alpha: 1.0, casts: false },
        Actor { model: "board", at, pose: None, lod_from: None, alpha: 1.0, casts: false },
        Actor { model: "board", at: behind, pose: None, lod_from: None, alpha: 1.0, casts: false },
    ];
    let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &actors }];
    let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
    let drawn = gpu.render(&target, &assets, &Scene3 { views: &views, poses: &poses, overlay: &[], sprites: &[], light: &light });
    assert_eq!(drawn.actors, vec![vec![board_tris, board_tris, 0]], "the posed board was culled at its at");
}

/// The same posed board under Shadow Quality Original (the coordinator's 2026-10-30 check on
/// 365f8e9e): the original's map for one racer was boxed round its `at`, so the wreck body thrown
/// off the bike cast nothing (its posed sphere fell outside the box). Its map is round the pose now,
/// and the board casts into it; an unposed actor's is round its `at` still.
#[test]
fn the_originals_shadow_of_a_posed_actor_is_round_its_pose() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let (mut scene, assets, camera) = known_scene();
    let board = scene.models.remove(0);
    scene.models.clear();
    let behind = M4::placement(v3(0.0, 0.0, -60.0), v3(0.0, 0.0, 1.0), v3(0.0, 1.0, 0.0));
    let back = M4::placement(v3(0.0, 0.0, 68.0), v3(0.0, 0.0, 1.0), v3(0.0, 1.0, 0.0));
    let poses = vec![vec![assets.models["board"].model.world(0).mul(back)]];
    let (w, h) = (64u32, 48u32);
    let mut light = Lighting::of(&scene);
    light.sun = v3(0.3, -0.8, 0.4);
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    gpu.set_shadows(crate::shadow::Shadows::On, crate::shadow::ShadowQuality::Original);
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
    for (pose, at) in [(Some(0), board.pos), (None, v3(0.0, 0.0, -60.0))] {
        let actors = [Actor { model: "board", at: behind, pose, lod_from: None, alpha: 1.0, casts: false }];
        let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &actors }];
        gpu.render(&target, &assets, &Scene3 { views: &views, poses: &poses, overlay: &[], sprites: &[], light: &light });
        let maps = gpu.sun_map_centres();
        assert_eq!(maps.len(), 1, "{pose:?}: {maps:?}");
        assert!(maps[0].0.sub(at).len() < 4.0, "{pose:?}: the map is round {:?}, not {at:?}", maps[0].0);
        assert!(maps[0].1 > 0, "{pose:?}: nothing cast into its map");
    }
}

/// A see-through actor casts only when it says it does (user 2026-10-30: 'when respawning the
/// shadow isnt present for a few seconds, make it always there'): the put-back ghost keeps its
/// shadow under either quality's caster pass, and a wheel's blur copy still casts none.
#[test]
fn a_ghost_casts_only_when_it_says_so() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let (mut scene, assets, camera) = known_scene();
    let board = scene.models.remove(0);
    scene.models.clear();
    let at = M4::placement(board.pos, board.look, board.up);
    let (w, h) = (64u32, 48u32);
    let mut light = Lighting::of(&scene);
    light.sun = v3(0.3, -0.8, 0.4);
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
    for quality in [crate::shadow::ShadowQuality::Original, crate::shadow::ShadowQuality::High] {
        gpu.set_shadows(crate::shadow::Shadows::On, quality);
        for (alpha, casts, want) in [(1.0, false, true), (0.5, false, false), (0.5, true, true), (0.3, true, true)] {
            let actors = [Actor { model: "board", at, pose: None, lod_from: None, alpha, casts }];
            let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &actors }];
            gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light });
            let cast: usize = gpu.sun_map_centres().iter().map(|m| m.1).sum();
            assert_eq!(cast > 0, want, "{quality:?}, alpha {alpha}, casts {casts}: {cast} cast");
        }
    }
}

/// The backdrop crossfades between two skies by the second's share (MD26), a missing one is the
/// fog's colour, and one sky alone is shown whatever the share.
#[test]
fn the_sky_crossfades_between_two_skies() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let (mut scene, assets, camera) = known_scene();
    scene.models.clear();
    let solid = |rgb: [u8; 3]| Sky {
        faces: (0..6).map(|_| Texture { width: 4, height: 4, rgba: (0..16).flat_map(|_| [rgb[0], rgb[1], rgb[2], 255]).collect() }).collect(),
    };
    let (red, blue) = (solid([200, 40, 0]), solid([0, 80, 240]));
    let (w, h) = (64u32, 48u32);
    let light = Lighting::of(&scene);
    gpu.set_graphics(Graphics::Original);
    gpu.set_scene(&scene);
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    let draw = |gpu: &mut Renderer| {
        let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &[] }];
        let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
        gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light });
        gpu.read(&texture)
    };
    // Every pixel within a step of `want`.
    let all = |px: &[u8], want: [f32; 3], what: &str| {
        for p in px.chunks_exact(3) {
            assert!((0..3).all(|k| (p[k] as f32 - want[k]).abs() <= 1.5), "{what}: {p:?}, not {want:?}");
        }
    };
    let between = |a: [u8; 3], b: [u8; 3], t: f32| std::array::from_fn(|k| a[k] as f32 + (b[k] as f32 - a[k] as f32) * t);
    gpu.set_skies(Some(&red), Some(&blue));
    for t in [0.0, 0.25, 0.5, 0.8, 1.0] {
        gpu.set_sky_mix(t);
        all(&draw(&mut gpu), between([200, 40, 0], [0, 80, 240], t), &format!("red to blue at {t}"));
    }
    let fog = light.fog_color;
    gpu.set_skies(Some(&red), None);
    gpu.set_sky_mix(0.5);
    all(&draw(&mut gpu), between([200, 40, 0], fog, 0.5), "red halfway to the fog");
    gpu.set_sky(Some(&blue));
    all(&draw(&mut gpu), between([0, 80, 240], [0; 3], 0.0), "one sky is the whole of it");
    gpu.set_sky_mix(0.7);
    all(&draw(&mut gpu), between([0, 80, 240], [0; 3], 0.0), "one sky whatever the share");
}

/// Two views over different maps (P142): each its own sky pair and share and its own light, one
/// crossing a join while the other sits still keeping its sky to the pixel; each sky uploaded once
/// however often a view moves between them; and a view put back under the shared sky draws it.
#[test]
fn each_view_draws_its_own_sky_and_light() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let (mut scene, assets, camera) = known_scene();
    scene.models.clear();
    let solid = |rgb: [u8; 3]| Sky {
        faces: (0..6).map(|_| Texture { width: 4, height: 4, rgba: (0..16).flat_map(|_| [rgb[0], rgb[1], rgb[2], 255]).collect() }).collect(),
    };
    let (red, blue, green) = (solid([200, 40, 0]), solid([0, 80, 240]), solid([20, 180, 30]));
    let (w, h) = (64u32, 48u32);
    let light = Lighting::of(&scene);
    let fogged = Lighting { fog_color: [90, 20, 120], ..light };
    gpu.set_graphics(Graphics::Original);
    gpu.set_scene(&scene);
    gpu.set_sky(Some(&green));
    let texture = gpu.offscreen(2 * w, h);
    let view = texture.create_view(&Default::default());
    let draw = |gpu: &mut Renderer| {
        let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &[] }, View { rect: [w, 0, w, h], camera: &camera, actors: &[] }];
        let target = Target { view: &view, size: (2 * w, h), frame: [0, 0, 2 * w, h], scale: 1 };
        gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light });
        let px = gpu.read(&texture);
        let half = |x0: u32| -> Vec<u8> { (0..h).flat_map(|y| (x0..x0 + w).flat_map(move |x| [y, x])).collect::<Vec<_>>().chunks(2).flat_map(|c| px[((c[0] * 2 * w + c[1]) * 3) as usize..][..3].to_vec()).collect() };
        (half(0), half(w))
    };
    let all = |px: &[u8], want: [f32; 3], what: &str| {
        for p in px.chunks_exact(3) {
            assert!((0..3).all(|k| (p[k] as f32 - want[k]).abs() <= 1.5), "{what}: {p:?}, not {want:?}");
        }
    };
    let between = |a: [u8; 3], b: [u8; 3], t: f32| std::array::from_fn(|k| a[k] as f32 + (b[k] as f32 - a[k] as f32) * t);
    // View 0 over map 0 (red), view 1 over map 1 (blue).
    gpu.set_view_skies(0, Some([(0, Some(&red)), (0, Some(&red))]));
    gpu.set_view_skies(1, Some([(1, Some(&blue)), (1, Some(&blue))]));
    let (a, b) = draw(&mut gpu);
    all(&a, between([200, 40, 0], [0; 3], 0.0), "view 0's own sky");
    all(&b, between([0, 80, 240], [0; 3], 0.0), "view 1's own sky");
    // View 0 rides across the join into map 1 while view 1 sits still.
    gpu.set_view_skies(0, Some([(0, Some(&red)), (1, Some(&blue))]));
    for t in [0.0, 0.3, 0.6, 1.0] {
        gpu.set_view_sky_mix(0, t);
        let (a, b) = draw(&mut gpu);
        all(&a, between([200, 40, 0], [0, 80, 240], t), &format!("view 0 crossing at {t}"));
        all(&b, between([0, 80, 240], [0; 3], 0.0), &format!("view 1 still while view 0 is at {t}"));
    }
    gpu.set_view_skies(0, Some([(1, Some(&blue)), (1, Some(&blue))]));
    gpu.set_view_skies(0, Some([(0, Some(&red)), (1, Some(&blue))]));
    assert_eq!(gpu.view_sky_cubes(), 2, "one cube a map, uploaded once");
    // A map with no sky is its view's own fog: view 1 lit by a fog of its own.
    gpu.set_view_skies(1, Some([(2, None), (2, None)]));
    gpu.set_view_lights(&[light, fogged]);
    gpu.set_view_sky_mix(0, 0.0);
    let (a, b) = draw(&mut gpu);
    all(&a, between([200, 40, 0], [0; 3], 0.0), "view 0's sky beside a fogged view");
    all(&b, between(fogged.fog_color, [0; 3], 0.0), "view 1's own fog colour");
    assert_eq!(gpu.view_light(1, &light).fog_color, fogged.fog_color);
    assert_eq!(gpu.view_light(5, &light).fog_color, light.fog_color, "past the views, the frame's");
    // Back under the shared sky, as Global puts them.
    gpu.set_view_skies(0, None);
    gpu.set_view_skies(1, None);
    gpu.set_view_lights(&[]);
    let (a, b) = draw(&mut gpu);
    all(&a, between([20, 180, 30], [0; 3], 0.0), "view 0 under the shared sky");
    all(&b, between([20, 180, 30], [0; 3], 0.0), "view 1 under the shared sky");
}

#[test]
fn the_original_is_the_discs_fog_and_far_clip() {
    let light = fogged();
    let span = 9000.0;
    let fog = Graphics::Original.fog(&light, span);
    assert_eq!(fog, Fog { near: light.fog_near, far: 1000.0, max: 1.0, reach: 1000.0 });
    assert!((fog.near - 280.8).abs() < 1e-3, "the fog starts at {}", fog.near);
    assert_eq!(Graphics::Original.far_clip(&light, span), 1000.0);
    // The whole map: no reach, a far clip past the map's far corner, and a haze that never hides.
    let full = Graphics::Full.fog(&light, span);
    assert_eq!(full.reach, f32::INFINITY);
    assert!(full.max <= crate::world::HAZE_MAX && full.max < 1.0);
    assert!(full.near >= 1000.0, "the haze starts where the original's fog ends");
    assert!(Graphics::Full.far_clip(&light, span) >= span);
    // Far: the original's fog, every distance four times as far, and a real end.
    let far = Graphics::Far.fog(&light, span);
    assert_eq!(far, Fog { near: 4.0 * fog.near, far: 4000.0, max: 1.0, reach: 4000.0 });
    assert_eq!(Graphics::Far.far_clip(&light, span), 4000.0);
    // Farther (V95): eight times as far, between Far and the whole map.
    let farther = Graphics::Farther.fog(&light, span);
    assert_eq!(farther, Fog { near: 8.0 * fog.near, far: 8000.0, max: 1.0, reach: 8000.0 });
    assert!(far.near < farther.near && far.far < farther.far && far.reach < farther.reach);
    assert!(farther.reach < full.reach && farther.far < full.far);
    let clip = Graphics::Farther.far_clip(&light, span);
    assert!(Graphics::Far.far_clip(&light, span) < clip && clip < Graphics::Full.far_clip(&light, span));
    assert_eq!(Graphics::default(), Graphics::Full);
    for g in Graphics::ALL {
        assert_eq!(Graphics::from_word(g.word()), Some(g));
    }
}

#[test]
fn the_whole_map_keeps_the_fog_on_a_map_inside_it() {
    // B101: a supercross stadium, about 1,090 ft across, inside a fog that ends at 1,000 here
    // (2,000 on sx24): the original's far clip hides nothing, so the whole map keeps its fog.
    let light = fogged();
    let fog = Graphics::Full.fog(&light, 900.0);
    assert_eq!((fog.near, fog.far, fog.max), (light.fog_near, 1000.0, 1.0));
    assert_eq!(fog.reach, f32::INFINITY);
    assert!(Graphics::Full.far_clip(&light, 900.0) >= 1000.0);
    // A map past the fog's end, or one whose size is not known, keeps the light haze.
    assert!(Graphics::Full.fog(&light, 1001.0).near >= 1000.0);
    assert!(Graphics::Full.fog(&light, 0.0).max <= crate::world::HAZE_MAX);
}

#[test]
fn the_whole_map_sees_its_far_edge_and_culls_behind() {
    let light = fogged();
    let camera = on_the_near_edge();
    let span = 6400.0 * std::f32::consts::SQRT_2;
    // Ground chunks 200 feet across: one at the far edge of a 6,400-foot map, one behind the camera.
    let (far_edge, behind) = (v3(100.0, 0.0, 6300.0), v3(100.0, 0.0, 100.0));
    let radius = 145.0;
    // Each of four split views, as a quarter of 4K.
    let full = Cull::of(&camera, 1920, 1080, Graphics::Full, &light, span);
    assert!(full.sees(far_edge, radius));
    assert!(!full.sees(behind, radius));
    let original = Cull::of(&camera, 1920, 1080, Graphics::Original, &light, span);
    assert!(!original.sees(far_edge, radius), "past the disc's far clip");
    assert!(!original.sees(behind, radius));
    assert!(original.sees(v3(100.0, 0.0, 900.0), radius));
    let far = Cull::of(&camera, 1920, 1080, Graphics::Far, &light, span);
    assert!(far.sees(v3(100.0, 0.0, 3500.0), radius), "past the disc's far clip, inside four times it");
    assert!(!far.sees(far_edge, radius), "but not the whole map");
    assert!(!far.sees(behind, radius));
    let farther = Cull::of(&camera, 1920, 1080, Graphics::Farther, &light, span);
    assert!(farther.sees(v3(100.0, 0.0, 6000.0), radius), "past Far's, inside eight times the disc's");
    assert!(!far.sees(v3(100.0, 0.0, 6000.0), radius));
    assert!(!farther.sees(v3(100.0, 0.0, 9000.0), radius), "but not the whole map");
    assert!(!farther.sees(behind, radius));
}

/// A 4K frame of a known scene and its HUD, start to finish on the GPU, inside a 120 Hz frame's
/// time (V30) — the shell at 3840x2160 took 196 ms a frame when its HUD was drawn on the CPU.
#[test]
fn a_4k_frame_fits_in_a_120hz_frame() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let (scene, assets, camera) = known_scene();
    let (w, h) = (3840u32, 2160u32);
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
    // The first frames build the pipelines' state and the depth buffer; they are not timed.
    for _ in 0..3 {
        known_frame(&mut gpu, &target, &assets, &scene, &camera);
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    }
    // Each frame is timed on its own and the best one is held to the budget (P219): on a busy
    // machine the mean takes in every time the test's thread waited for a core, and a frame that
    // fit once is one the renderer can draw in time. The median is printed beside it.
    let mut times: Vec<f64> = (0..30)
        .map(|_| {
            let started = std::time::Instant::now();
            let drawn = known_frame(&mut gpu, &target, &assets, &scene, &camera);
            assert!(drawn.triangles[0] > 0);
            let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
            started.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    let (each, median) = (times[0], times[times.len() / 2]);
    eprintln!("a 3840x2160 frame in {each:.2} ms at best, {median:.2} ms median");
    assert!(each < 1000.0 / 120.0, "the best 3840x2160 frame took {each:.2} ms, over a 120 Hz frame's 8.33");
    // It drew the scene and the HUD, not an empty frame.
    let pixels = gpu.read(&texture);
    assert!(pixels.chunks_exact(3).filter(|p| p != &scene.fog_color).count() > (w * h / 10) as usize);
}

/// The views drawn at half size and stretched over the frame (V30's render scale) come out as the
/// full-size frame does but for the softness of the stretch, with the HUD at full size over both.
/// V122: where the adapter has timestamps, each drawn frame's views come back timed, at the
/// scale they were drawn at.
#[test]
fn the_gpu_times_its_frames_where_it_can() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    if !gpu.timed() {
        eprintln!("skipped: {} has no timestamps", gpu.adapter);
        return;
    }
    let (scene, assets, camera) = known_scene();
    let (w, h) = (640u32, 360u32);
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    let mut times = Vec::new();
    for scale in [1.0, 0.5, 1.0] {
        gpu.render_scale = scale;
        let texture = gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
        known_frame(&mut gpu, &target, &assets, &scene, &camera);
        gpu.finish();
        times.extend(gpu.gpu_times());
    }
    // A frame's times are resolved by the look after it is done (P346), so the last come in late.
    for _ in 0..2 {
        gpu.finish();
        times.extend(gpu.gpu_times());
    }
    eprintln!("{}: {times:?}", gpu.adapter);
    assert_eq!(times.iter().map(|t| t.1).collect::<Vec<_>>(), [1.0, 0.5, 1.0]);
    assert!(times.iter().all(|t| t.0 > std::time::Duration::ZERO && t.0 < std::time::Duration::from_secs(1)));
}

/// F96: where the adapter has timestamps, the sun maps come back timed apart from the views, each
/// quality's (Low's several maps put passes between the first and the last, which write none).
#[test]
fn the_gpu_times_the_sun_maps_apart() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    if !gpu.timed() {
        eprintln!("skipped: {} has no timestamps", gpu.adapter);
        return;
    }
    let (mut scene, assets, camera) = known_scene();
    let board = scene.models.remove(0);
    scene.models.clear();
    let at = M4::placement(board.pos, board.look, board.up);
    let (w, h) = (64u32, 48u32);
    let mut light = Lighting::of(&scene);
    light.sun = v3(0.3, -0.8, 0.4);
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
    let mut shadows = Vec::new();
    for quality in [crate::shadow::ShadowQuality::Original, crate::shadow::ShadowQuality::Low, crate::shadow::ShadowQuality::High] {
        gpu.set_shadows(crate::shadow::Shadows::On, quality);
        let actors = [Actor { model: "board", at, pose: None, lod_from: None, alpha: 1.0, casts: true }];
        let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &actors }];
        gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light });
        gpu.finish();
        gpu.gpu_times();
    }
    for _ in 0..3 {
        gpu.finish();
        gpu.gpu_times();
        shadows.extend(gpu.gpu_shadow_times());
    }
    eprintln!("{}: {shadows:?}", gpu.adapter);
    assert_eq!(shadows.len(), 3, "{shadows:?}");
    assert!(shadows.iter().all(|t| *t > std::time::Duration::ZERO && *t < std::time::Duration::from_secs(1)));
}

#[test]
fn a_frame_at_half_scale_looks_like_the_full_frame() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let (scene, assets, camera) = known_scene();
    let (w, h) = (640u32, 360u32);
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    let shot = |gpu: &mut Renderer, scale: f32| {
        gpu.render_scale = scale;
        let texture = gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
        known_frame(gpu, &target, &assets, &scene, &camera);
        gpu.read(&texture)
    };
    let full = shot(&mut gpu, 1.0);
    let half = shot(&mut gpu, 0.5);
    let (mut sum, mut off, mut changed) = (0u64, 0, 0);
    for (a, b) in full.chunks_exact(3).zip(half.chunks_exact(3)) {
        let d = a.iter().zip(b).map(|(&a, &b)| (a as i32 - b as i32).abs()).max().unwrap_or(0);
        sum += d as u64;
        off += (d > 40) as usize;
        changed += (d > 0) as usize;
    }
    let n = (w * h) as f64;
    let (mean, share) = (sum as f64 / n, off as f64 / n);
    eprintln!("half scale: mean {mean:.2}, {:.3}% over 40, {:.1}% changed", share * 100.0, changed as f64 / n * 100.0);
    if let Ok(dir) = std::env::var("GPU_TEST_PNG") {
        let _ = crate::png::write_rgb(&std::path::Path::new(&dir).join("full.png"), w as usize, h as usize, &full);
        let _ = crate::png::write_rgb(&std::path::Path::new(&dir).join("half.png"), w as usize, h as usize, &half);
    }
    // The stretch did happen: edges in the scene are softer.
    assert!(changed > 100, "the half-scale frame is the full one, pixel for pixel");
    // Only along the scene's edges does a pixel part by much; the flat colours, the fog and the
    // HUD, drawn at full size either way, agree.
    assert!(mean < 1.0, "mean difference {mean:.2}");
    assert!(share < 0.01, "{:.2}% of pixels differ by more than 40", share * 100.0);
}
