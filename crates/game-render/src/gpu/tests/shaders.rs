use super::*;

/// B117b: a paint with a near detail map binds it after its layers and ends with the original's
/// near and far split; one without leaves the lit paint as it is.
#[test]
fn the_near_detail_pass_is_written_out_after_the_paint() {
    let layer = Texture { width: 1, height: 1, rgba: vec![255; 4] };
    let pass = crate::splat::Pass {
        texture: 0,
        scale: [0.01, 0.01],
        angle: 0.0,
        turn: 0f32.sin_cos(),
        reads: (true, true),
        mip: None,
        rgba: [128.0; 4],
        blend: None,
        fixed: 128.0,
    };
    let near = crate::splat::NearDetail {
        texture: layer.clone(),
        levels: Vec::new(),
        repeat: 24.0,
        near_colour: [128.0; 3],
        far_colour: [116.0; 3],
    };
    let mut splat = Splat { textures: vec![layer], passes: vec![pass], shadow: None, meshes: None, near: Some(near) };
    let s = ground_wgsl(Some(&splat), [1.0; 3]);
    assert!(s.contains("@group(1) @binding(4) var near_detail: texture_2d<f32>"), "{s}");
    assert!(s.contains("textureSample(near_detail, tiled, i.world.xz / 24.0)"), "{s}");
    assert!(s.contains("< 448.0"), "{s}");
    assert!(s.contains("floor(shaded * vec3f(116.0, 116.0, 116.0) / 128.0)"), "{s}");
    let source = faded_ground(s);
    let module = naga::front::wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module).expect("the shader validates");
    splat.near = None;
    let s = ground_wgsl(Some(&splat), [1.0; 3]);
    assert!(s.contains("let texel = shaded;") && !s.contains("near_detail"), "{s}");
}

/// F115: a world's disc map with a near detail map reads it from the splat layers, the layer after
/// the map's own, in its own feet, and ends its paint with the original's near and far split; a
/// map without one does not.
#[test]
fn a_worlds_disc_map_takes_its_near_detail() {
    let layer = || Texture { width: 1, height: 1, rgba: vec![255; 4] };
    let pass = crate::splat::Pass {
        texture: 0,
        scale: [0.01, 0.01],
        angle: 0.0,
        turn: 0f32.sin_cos(),
        reads: (true, true),
        mip: None,
        rgba: [128.0; 4],
        blend: None,
        fixed: 128.0,
    };
    let near = crate::splat::NearDetail { texture: layer(), levels: Vec::new(), repeat: 24.0, near_colour: [128.0; 3], far_colour: [116.0; 3] };
    let pages = Pages { pages: vec![layer()], across: 1, along: 1, page_of: vec![Some(0)], spacing: 9.0, detail: None, detail_repeat: 8.0 };
    let sharp = |near: Option<crate::splat::NearDetail>| crate::terrain::SharpSplat {
        splat: std::sync::Arc::new(Splat { textures: vec![layer()], passes: vec![pass.clone()], shadow: None, meshes: None, near }),
        modulate: vec![layer()],
    };
    let world = WorldPaint {
        regions: crate::terrain::Regions { owned: vec![[0.0, 0.0, 144.0, 144.0], [400.0, 0.0, 544.0, 144.0]], period: [0.0; 2] },
        tiles: vec![
            crate::terrain::PaintTile { at: [0.0, 0.0], pages: Some(pages.clone()), sharp: Some(sharp(None)) },
            crate::terrain::PaintTile { at: [400.0, 0.0], pages: Some(pages.clone()), sharp: Some(sharp(Some(near))) },
        ],
        dirt: [200.0, 180.0, 150.0],
        far: Default::default(),
    };
    let packed = world.pack(256, 2048);
    // The first map's one layer, then the second's and its near detail.
    let (layers, firsts) = world_splat_layers(&world, &packed);
    assert_eq!((layers.len(), firsts), (3, vec![Some(0), Some(1)]));
    assert_eq!(world_splat_gs_layers(&world, &packed).len(), 3);
    let s = ground_world_wgsl(&world, &packed);
    assert_eq!(s.matches("textureSampleGrad(splat_layers, tiled, q / 24.0, 2, gx / 24.0, gy / 24.0)").count(), 1, "{s}");
    assert_eq!(s.matches("< 448.0").count(), 1, "{s}");
    assert!(s.contains("mixed = floor(shaded * vec3f(116.0, 116.0, 116.0) / 128.0) / sun"), "{s}");
    // B140: the near detail works on the paint under the light, as alone's does.
    assert!(s.contains("let shaded = min(mixed * sun, vec3f(255.0));") && s.contains("ground_sun = i.sunlit;"), "{s}");
    let source = faded_ground(s);
    let module = naga::front::wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module).expect("the shader validates");
}

#[test]
fn the_paint_program_is_written_out_as_the_shader() {
    let splat = Splat {
        textures: vec![Texture {
            width: 1,
            height: 1,
            rgba: vec![255; 4],
        }],
        passes: vec![crate::splat::Pass {
            texture: 0,
            scale: [0.01, 0.01],
            angle: 0.0,
            turn: 0f32.sin_cos(),
            reads: (true, true),
            mip: None,
            rgba: [128.0; 4],
            blend: Some([0, 1, 0, 1]),
            fixed: 128.0,
        }],
        shadow: None,
        meshes: None,
        near: None,
    };
    let s = ground_wgsl(Some(&splat), [1.0; 3]);
    assert!(s.contains("var layer0: texture_2d<f32>"), "{s}");
    assert!(s.contains("frame = vec4f(floor(clamp((src.rgb - frame.rgb) * src.a / 128.0 + frame.rgb"), "{s}");
    assert!(s.contains("src = floor(vec4f(t.rgb"), "{s}");
    assert!(ground_wgsl(None, [150.0, 118.0, 86.0]).contains("let texel = vec3f(255.0)"));
    // B114: the texture's alpha is already the GS's, so it is not halved again; each read takes
    // off the filter's mean loss (none for a one-texel layer).
    assert!(!s.contains("t.a * 0.5") && !s.contains("0.5 * t.a") && s.contains("min(t.a * "), "{s}");
    assert!(s.contains("* 255.0 - vec4f(0.0, 0.0, 0.0, 0.0)"), "{s}");
}

/// No array texture is one wgpu's GL backend takes for a plain 2D texture or a cube map (P48:
/// the sky's six square faces were a cube there, and sampled black on WebGL2).
#[test]
fn array_textures_stay_arrays_on_gl() {
    assert_eq!(array_layers(0, 4, 4), 2);
    assert_eq!(array_layers(1, 4, 8), 2);
    assert_eq!(array_layers(6, 512, 512), 7, "six square layers are a cube");
    assert_eq!(array_layers(12, 64, 64), 13);
    assert_eq!(array_layers(6, 512, 256), 6, "not square: no cube");
    assert_eq!(array_layers(5, 64, 64), 5);
}

/// Every shader, written out as the GLSL ES 3.00 wgpu's WebGL2 backend hands the browser (P48):
/// WebGL2 has no storage buffers, no compute and no textures read without a sampler in GLSL's
/// sense, and a shader that needs any of them fails to translate here. The ground's is written
/// with every paint layer WebGL2 can sample beside the light map, and every blend a pass can ask.
#[test]
fn every_shader_translates_for_webgl2() {
    use naga::back::glsl;
    let layer = || Texture { width: 1, height: 1, rgba: vec![0; 4] };
    let max = wgpu::Limits::downlevel_webgl2_defaults().max_sampled_textures_per_shader_stage as usize;
    // Every layer but the light map's and the sun's shadow maps' (V108).
    let passes = (0..max - 2)
        .map(|i| crate::splat::Pass {
            texture: i,
            scale: [0.5, 0.25],
            angle: 0.3,
            turn: 0.3f32.sin_cos(),
            reads: (true, true),
            mip: None,
            rgba: [128.0; 4],
            blend: [None, Some([0, 1, 0, 1]), Some([1, 2, 1, 0]), Some([2, 0, 2, 2])][i % 4],
            fixed: 64.0,
        })
        .collect();
    let shadow = crate::splat::Shadow { tiles: vec![layer()], across: 1, x0: -10.0, x1: 10.0, z0: -10.0, z1: 10.0 };
    let paint = Splat { textures: (0..max - 2).map(|_| layer()).collect(), passes, shadow: Some(shadow), meshes: None, near: None };
    let pages = Pages {
        pages: vec![layer()],
        across: 1,
        along: 1,
        page_of: vec![Some(0)],
        spacing: 1.0,
        detail: Some(layer()),
        detail_repeat: 8.0,
    };
    let shaders = [
        ("mesh", mesh_wgsl()),
        ("sky", SKY_WGSL.to_string()),
        ("place", PLACE_WGSL.to_string()),
        ("sprite", sprite::SPRITE_WGSL.to_string()),
        ("glow", format!("{VIEW_WGSL}{}", glows::GLOW_WGSL)),
        ("sprites", format!("{VIEW_WGSL}{}", sprites::SPRITE_WGSL)),
        ("upscale", scale::UPSCALE_WGSL.to_string()),
        ("ground, painted", faded_ground(ground_wgsl(Some(&paint), [200.0, 180.0, 150.0]))),
        ("ground, bare", faded_ground(ground_wgsl(None, [200.0, 180.0, 150.0]))),
        // With the roads and ruts (V67), whose two targets take two layers' places.
        ("ground, meshed", {
            let pass = paint.passes[1].clone();
            let flat = crate::ground_mesh::Flat::new([[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]], [[0.0; 2]; 3], [[128.0; 4]; 3], pass);
            let meshed = Splat {
                textures: (0..max - 4).map(|_| layer()).collect(),
                passes: paint.passes[..max - 4].to_vec(),
                shadow: Some(crate::splat::Shadow { tiles: vec![layer()], across: 1, x0: -10.0, x1: 10.0, z0: -10.0, z1: 10.0 }),
                meshes: crate::ground_mesh::GroundMeshes::of(vec![layer()], vec![flat]),
                near: None,
            };
            faded_ground(ground_wgsl(Some(&meshed), [200.0, 180.0, 150.0]))
        }),
        ("ground meshes", ground_mesh::DRAW_WGSL.to_string()),
        ("ground, pages", faded_ground(ground_pages_wgsl(&pages, [200.0, 180.0, 150.0], true))),
        // Wrapped on x (MD51), so the shader reads each map's nearest copy across the seam.
        ("ground, world", {
            let world = WorldPaint {
                regions: crate::terrain::Regions { owned: vec![[0.0, 0.0, 16.0, 16.0], [40.0, 0.0, 56.0, 16.0]], period: [72.0, 0.0] },
                tiles: vec![
                    crate::terrain::PaintTile { at: [0.0, 0.0], pages: Some(pages.clone()), sharp: None },
                    crate::terrain::PaintTile { at: [40.0, 0.0], pages: None, sharp: None },
                ],
                dirt: [200.0, 180.0, 150.0],
                far: Default::default(),
            };
            faded_ground(ground_world_wgsl(&world, &world.pack(256, 2048)))
        }),
        // Two page sizes, so two page arrays (MD31): a disc map's baked pages and a mod map's.
        ("ground, world of two page sizes", {
            let small = Pages { pages: vec![Texture { width: 128, height: 128, rgba: vec![255; 128 * 128 * 4] }], ..pages.clone() };
            let world = WorldPaint {
                regions: crate::terrain::Regions { owned: vec![[0.0, 0.0, 16.0, 16.0], [40.0, 0.0, 56.0, 16.0]], period: [0.0; 2] },
                tiles: vec![
                    crate::terrain::PaintTile { at: [0.0, 0.0], pages: Some(small), sharp: None },
                    crate::terrain::PaintTile { at: [40.0, 0.0], pages: Some(pages.clone()), sharp: None },
                ],
                dirt: [200.0, 180.0, 150.0],
                far: Default::default(),
            };
            let packed = world.pack(256, 2048);
            assert_eq!(world.array_sizes(&packed).len(), 2, "{packed:?}");
            faded_ground(ground_world_wgsl(&world, &packed))
        }),
        // A disc map's sharp splat with its roads and ruts laid over it (V115).
        ("ground, world with roads", {
            let pass = paint.passes[1].clone();
            let flat = crate::ground_mesh::Flat::new([[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]], [[0.0; 2]; 3], [[128.0; 4]; 3], pass.clone());
            let splat = Splat {
                textures: vec![layer()],
                passes: vec![crate::splat::Pass { texture: 0, ..pass }],
                shadow: None,
                meshes: crate::ground_mesh::GroundMeshes::of(vec![layer()], vec![flat]),
                near: None,
            };
            let sharp = crate::terrain::SharpSplat { splat: std::sync::Arc::new(splat), modulate: vec![layer()] };
            let world = WorldPaint {
                regions: crate::terrain::Regions { owned: vec![[0.0, 0.0, 16.0, 16.0], [40.0, 0.0, 56.0, 16.0]], period: [0.0; 2] },
                tiles: vec![
                    crate::terrain::PaintTile { at: [0.0, 0.0], pages: Some(pages.clone()), sharp: Some(sharp.clone()) },
                    crate::terrain::PaintTile { at: [40.0, 0.0], pages: Some(pages.clone()), sharp: Some(sharp) },
                ],
                dirt: [200.0, 180.0, 150.0],
                far: Default::default(),
            };
            let packed = world.pack(256, 2048);
            assert_eq!(world_mesh_tiles(&world, &packed), vec![0, 1]);
            let joined = world_meshes(&world, &packed).unwrap();
            assert_eq!((joined.tris.len(), joined.bounds().1[0] >= 41.0), (2, true));
            let wgsl = faded_ground(ground_world_meshed_wgsl(&world, &packed, true));
            assert_eq!(wgsl.matches("frame = mesh_over(").count(), 2);
            wgsl
        }),
    ];
    let mut written = 0;
    let mut translate = |name: &str, source: &str| -> Result<(), String> {
        let module = naga::front::wgsl::parse_str(source).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
        let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
            .validate(&module)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
        // WebGL2's uniform blocks are bound in whole 16-byte rows: wgpu refuses a pipeline whose
        // uniform is any other size where the adapter lacks BUFFER_BINDINGS_NOT_16_BYTE_ALIGNED,
        // as every WebGL2 one does (the desktop's adapters have it, so only a browser saw it).
        for (_, var) in module.global_variables.iter() {
            if var.space == naga::AddressSpace::Uniform {
                let size = module.types[var.ty].inner.size(module.to_ctx());
                if size % 16 != 0 {
                    return Err(format!("{name}: the uniform {:?} is {size} bytes, not a multiple of 16", var.name));
                }
            }
        }
        let options = glsl::Options {
            version: glsl::Version::Embedded { version: 300, is_webgl: true },
            writer_flags: glsl::WriterFlags::ADJUST_COORDINATE_SPACE | glsl::WriterFlags::FORCE_POINT_SIZE,
            ..Default::default()
        };
        for entry in &module.entry_points {
            assert!(
                matches!(entry.stage, naga::ShaderStage::Vertex | naga::ShaderStage::Fragment),
                "{name}: a {:?} shader, which WebGL2 does not have",
                entry.stage
            );
            let pipeline = glsl::PipelineOptions { shader_stage: entry.stage, entry_point: entry.name.clone(), multiview: None };
            let mut out = String::new();
            glsl::Writer::new(&mut out, &module, &info, &options, &pipeline, Default::default())
                .and_then(|mut w| w.write())
                .map_err(|e| format!("{name}, {}: not GLSL ES 3.00: {e}", entry.name))?;
            assert!(out.starts_with("#version 300 es"), "{name}, {}: {}", entry.name, &out[..40.min(out.len())]);
            assert!(!out.contains("buffer "), "{name}, {}: a storage buffer", entry.name);
            written += 1;
        }
        Ok(())
    };
    let refused: Vec<String> = shaders.iter().filter_map(|(name, source)| translate(name, source).err()).collect();
    assert!(refused.is_empty(), "{}", refused.join("\n"));
    // The check bites: a storage buffer, which WebGPU has and WebGL2 does not, is refused.
    let storage = "@group(0) @binding(0) var<storage, read> palette: array<vec4f>;\n\
                       @vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return palette[i]; }\n";
    assert!(translate("storage", storage).is_err());
    // And so is a uniform of 24 bytes (the sprites' place had one).
    let ragged = "struct P { a: vec2f, b: vec2f, c: f32 }\n@group(0) @binding(0) var<uniform> p: P;\n\
                      @vertex fn vs() -> @builtin(position) vec4f { return vec4f(p.a, p.b.x, p.c); }\n";
    assert!(translate("ragged", ragged).unwrap_err().contains("24 bytes"));
    // mesh: vs + its fragment entries; sky, place, and the two grounds: one of each at least.
    assert!(written >= 2 * shaders.len(), "only {written} entry points written");
}

/// F97: the disc maps' splat runs whole inside the sharp reach, fades over its last
/// [`SHARP_FADE_FT`], and is gone past it; everywhere by default, nowhere at a reach of 0.
#[test]
fn the_splat_fades_out_at_the_sharp_reach() {
    assert_eq!(sharp_mix(10.0, 200.0), 1.0);
    assert_eq!(sharp_mix(200.0 - SHARP_FADE_FT, 200.0), 1.0);
    assert_eq!(sharp_mix(200.0 - SHARP_FADE_FT / 2.0, 200.0), 0.5);
    assert_eq!(sharp_mix(200.0, 200.0), 0.0);
    assert_eq!(sharp_mix(5000.0, 200.0), 0.0);
    assert_eq!(sharp_mix(0.0, 0.0), 0.0);
    assert_eq!(sharp_mix(200_000.0, SHARP_EVERYWHERE), 1.0);
    assert!(sharp_mix_wgsl().contains(&format!("{:?}", SHARP_FADE_FT)));
}
