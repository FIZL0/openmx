use super::*;

#[test]
fn the_gpu_draws_the_far_edge_under_full_and_not_under_original() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    // A 6,400-foot map of 200-foot chunks with three put down: behind the camera, ahead of it, and
    // at the far edge.
    let chunks = [flat_chunk(8, 25.0, 0, 0), flat_chunk(8, 25.0, 0, 2), flat_chunk(8, 25.0, 0, 31)];
    let scene = crate::scene::Scene::parse("[Fog]\nColorRGB=61,68,76\nMinimumFogDistance=25.00\nMaximumFogDistance=1000.00\n");
    let light = Lighting::of(&scene);
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    gpu.set_ground(&chunks, None, [150.0, 118.0, 86.0]).unwrap();
    let camera = on_the_near_edge();
    let (w, h) = (320u32, 180u32);
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &[] }];
    let assets = Assets::default();
    let mut drawn = |gpu: &mut Renderer, graphics| {
        gpu.set_graphics(graphics);
        let d = gpu.render(
            &Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 },
            &assets,
            &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light },
        );
        d.ground_levels.iter().sum::<usize>()
    };
    assert_eq!(drawn(&mut gpu, Graphics::Full), 2, "the chunk ahead and the far edge's");
    assert_eq!(drawn(&mut gpu, Graphics::Original), 1, "the chunk ahead only");
    // And back: the per-view index list follows the setting.
    assert_eq!(drawn(&mut gpu, Graphics::Full), 2);
}

#[test]
fn a_ground_without_meshes_sets_an_empty_group_2() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    // sx01's ground: no roads and ruts, so group 2 is the empty group Safari wants set (P336a).
    let chunks = [flat_chunk(8, 25.0, 0, 0), flat_chunk(8, 25.0, 0, 2)];
    let scene = crate::scene::Scene::parse("[Fog]\nColorRGB=61,68,76\nMinimumFogDistance=25.00\nMaximumFogDistance=1000.00\n");
    let light = Lighting::of(&scene);
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    gpu.set_ground(&chunks, None, [150.0, 118.0, 86.0]).unwrap();
    let g = gpu.ground.as_ref().unwrap();
    assert!(g.meshes.is_none() && g.no_meshes.is_some(), "the empty group 2 stands in for the meshes");
    // And a frame drawn with it passes wgpu's own validation, the ground drawn.
    let camera = on_the_near_edge();
    let (w, h) = (160u32, 90u32);
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &[] }];
    let watch = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let d = gpu.render(
        &Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 },
        &Assets::default(),
        &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light },
    );
    assert!(d.ground_levels.iter().sum::<usize>() > 0, "the ground is drawn");
    let error = pollster::block_on(watch.pop());
    assert!(error.is_none(), "{error:?}");
}

#[test]
fn a_wrapped_world_draws_the_far_side_across_its_seam() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    // An 800-foot square world of 200-foot chunks, and a camera 10 feet short of its east edge
    // looking east over it, a little down.
    let chunks: Vec<GroundChunk> = (0..16).map(|i| flat_chunk(8, 25.0, i % 4, i / 4)).collect();
    let scene = crate::scene::Scene::parse("[Fog]\nColorRGB=61,68,76\nMinimumFogDistance=25.00\nMaximumFogDistance=1000.00\n");
    let light = Lighting::of(&scene);
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    gpu.set_ground(&chunks, None, [150.0, 118.0, 86.0]).unwrap();
    let camera = Camera { eye: v3(790.0, 30.0, 400.0), at: v3(900.0, 20.0, 400.0), fov: 1.0, near: 2.4, far: 1000.0, up: None };
    let (w, h) = (160u32, 90u32);
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &[] }];
    let assets = Assets::default();
    let mut draw = |gpu: &mut Renderer| {
        let d = gpu.render(
            &Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 },
            &assets,
            &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light },
        );
        let px = gpu.read(&texture);
        // Two points under the horizon in the middle column, 150 and 95 feet out: past the seam.
        let at = |y: u32| -> [u8; 3] {
            let i = ((y * w + w / 2) * 3) as usize;
            [px[i], px[i + 1], px[i + 2]]
        };
        (d.ground_levels.iter().sum::<usize>(), [at(h * 6 / 10), at(h * 8 / 10)])
    };
    let fog = [61u8, 68, 76];
    let near_fog = |c: [u8; 3]| c.iter().zip(fog).all(|(a, b)| a.abs_diff(b) <= 2);
    for graphics in Graphics::ALL {
        gpu.set_graphics(graphics);
        gpu.set_wrap(None);
        let (alone, sky) = draw(&mut gpu);
        assert!(sky.iter().all(|&c| near_fog(c)), "{graphics:?}: past the edge is the fog's colour, {sky:?}");
        gpu.set_wrap(crate::wrap::Wrap::of([true, false], [800.0, 800.0]));
        let (wrapped, ground) = draw(&mut gpu);
        assert!(wrapped > alone, "{graphics:?}: the copy's chunks, {wrapped} against {alone}");
        assert!(ground.iter().all(|&c| !near_fog(c)), "{graphics:?}: across the seam is ground, {ground:?}");
        // Drawn again, its parts kept.
        assert_eq!(draw(&mut gpu), (wrapped, ground));
    }
    gpu.set_wrap(None);
    assert_eq!(draw(&mut gpu).1.map(near_fog), [true, true], "and gone with the wrap");
}

/// B171a: where the frame's buffers go through a texture (Windows' Basic Render Driver), a ground,
/// models and a HUD are drawn as they are where they are written directly, from frame to frame as the
/// camera moves and the ground's picks change.
#[test]
fn a_frame_is_the_same_with_its_buffers_sent_through_a_texture() {
    let (scene, assets, mut camera) = known_scene();
    let (w, h) = (160u32, 120u32);
    let chunks: Vec<_> = (0..16).map(|i| flat_chunk(16, 12.5, i % 4, i / 4)).collect();
    let mut frames = Vec::new();
    for through_texture in [false, true] {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipped: {e}");
                return;
            }
        };
        gpu.uploads = uploads::Uploads::new(through_texture);
        gpu.set_scene(&scene);
        gpu.set_sky(None);
        gpu.set_ground(&chunks, None, [150.0, 118.0, 86.0]).unwrap();
        let texture = gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
        let eye = camera.eye;
        let mut written = Vec::new();
        for step in 0..4 {
            camera.eye = v3(eye.x, eye.y + 4.0 + 40.0 * step as f32, eye.z);
            let drawn = known_frame(&mut gpu, &target, &assets, &scene, &camera);
            written.push(drawn.ground_written);
            frames.push(gpu.read(&texture));
        }
        camera.eye = eye;
        assert!(written[0] > 0 && written[1..].iter().any(|&n| n > 0), "the ground is written again as the camera moves: {written:?}");
    }
    let (direct, through) = frames.split_at(4);
    assert!(direct == through, "the two ways draw different pictures");
    assert!(direct[0] != direct[3], "the camera moved");
}
