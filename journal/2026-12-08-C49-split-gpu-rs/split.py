"""C49: move gpu.rs's items, byte for byte, into gpu/<area>.rs files.

Run once, from the worktree root. Only visibility (pub(super)) and the module
lines are added; every item's text is otherwise as it was.
"""
import os
import re
import sys

SRC = "crates/game-render/src/gpu.rs"
DIR = "crates/game-render/src/gpu"


def lex(lines):
    """Per line: (depth at start, string/comment state at start, depth at end, last code char)."""
    out = []
    depth = 0
    state = None  # None, ('str',), ('raw', hashes), ('block',)
    for line in lines:
        start_depth, start_state = depth, state
        i, last = 0, ""
        n = len(line)
        while i < n:
            c = line[i]
            if state is None:
                if line.startswith("//", i):
                    break
                if line.startswith("/*", i):
                    state = ("block",)
                    i += 2
                    continue
                m = re.match(r'b?r(#*)"', line[i:])
                if m and (i == 0 or not (line[i - 1].isalnum() or line[i - 1] == "_")):
                    state = ("raw", len(m.group(1)))
                    i += m.end()
                    continue
                if c == '"':
                    state = ("str",)
                    i += 1
                    continue
                if c == "'":
                    m = re.match(r"'(\\.[^']*|[^\\'])'", line[i:])
                    if m:
                        i += m.end()
                        last = "'"
                    else:  # a lifetime
                        i += 1
                    continue
                if c in "{([":
                    depth += 1
                elif c in "})]":
                    depth -= 1
                if not c.isspace():
                    last = c
                i += 1
            elif state[0] == "str":
                if c == "\\":
                    i += 2
                    continue
                if c == '"':
                    state = None
                    last = '"'
                i += 1
            elif state[0] == "raw":
                end = '"' + "#" * state[1]
                if line.startswith(end, i):
                    state = None
                    last = '"'
                    i += len(end)
                else:
                    i += 1
            else:
                if line.startswith("*/", i):
                    state = None
                    i += 2
                else:
                    i += 1
        out.append((start_depth, start_state, depth, "" if state else last))
    return out


def items(lines, info, lo, hi, base):
    """Items at depth `base` in lines[lo:hi], each with its leading blank, doc and attribute lines."""
    got, start = [], lo
    for i in range(lo, hi):
        _, _, end_depth, last = info[i]
        if end_depth == base and last in (";", "}"):
            got.append(lines[start:i + 1])
            start = i + 1
    rest = lines[start:hi]
    if any(l.strip() for l in rest):
        sys.exit("left over after the last item: %r" % rest[:5])
    return got


HEAD = re.compile(
    r"^\s*(pub(?:\([a-z]+\))? )?(?:async )?(?:unsafe )?"
    r"(const fn|fn|struct|enum|impl|mod|const|static|type|trait|use)\b\s*(.*)"
)


def head(item):
    """(index of the item's first code line, visibility, keyword, name)."""
    for k, line in enumerate(item):
        s = line.strip()
        if not s or s.startswith("//") or s.startswith("#"):
            continue
        m = HEAD.match(line)
        if not m:
            sys.exit("no item head: %r" % line)
        vis, kw, rest = m.groups()
        if kw == "impl":
            rest = re.sub(r"^<[^>]*>\s*", "", rest)
            if " for " in rest:
                rest = rest.split(" for ")[1]
        if kw == "static":
            rest = re.sub(r"^mut ", "", rest)
        name = re.match(r"[A-Za-z0-9_]*", rest).group(0)
        return k, (vis or "").strip(), kw, name
    sys.exit("empty item")


def widen(line):
    """Add pub(super) to a private declaration line."""
    indent = len(line) - len(line.lstrip())
    return line[:indent] + "pub(super) " + line[indent:]


def visible(item):
    """The item with what was private to gpu.rs visible to gpu and its children."""
    item = list(item)
    k, vis, kw, _ = head(item)
    info = lex(item)
    if kw == "impl":
        if " for " in item[k]:
            return item
        for i in range(k + 1, len(item)):
            if info[i][0] == 1 and info[i][1] is None and re.match(r"    (const fn|fn|const) ", item[i]):
                item[i] = widen(item[i])
        return item
    if kw == "struct":
        if "(" in item[k].split("{")[0]:
            item[k] = re.sub(r"(struct \w+)\((?!pub)", r"\1(pub(super) ", item[k])
        else:
            for i in range(k + 1, len(item)):
                if info[i][0] == 1 and info[i][1] is None and re.match(r"    (r#)?[a-z_][a-z0-9_]*\s*:", item[i]):
                    item[i] = widen(item[i])
    if not vis:
        item[k] = widen(item[k])
    return item


# area -> (module doc, top-level names, Renderer method names)
AREAS = {
    "setup": ("Making the renderer: the device, its layouts and the pipelines made at the start.",
              "uniform_entry texture_entry sampler_entry",
              "headless new request"),
    "props": ("The props and plants the renderer holds: the scene's, and each owner's.",
              "Prop SCENE",
              "set_scene move_scene_prop loose_props SCENE_PROPS move_owned_prop add_props drop_owner "
              "props_of set_plant_lod set_plant_foliage set_prop_fade"),
    "sky": ("The skies: the frame's pair, each view's own, and the views' lights.",
            "sky_faces ViewSky sky_bind_group",
            "set_sky set_skies set_sky_mix put_skies set_view_skies set_view_sky_mix view_sky_cubes "
            "set_view_lights view_light"),
    "ground": ("The ground on the GPU: its chunks, pieces, stand-ins, fades and levels of detail.",
               "GROUND_PIXELS GROUND_BLOCK COPY_GROUND GroundVertex GroundPaint TrackPaint track_paint "
               "GroundChunk GroundPiece GpuChunk GpuGround STAND_IN faded_by FADE_STEPS StandIn Cover "
               "COVER_ROW fade_level chunks_hash ground_vertex_buffer GroundView GroundPart sides",
               "ground_bind set_ground set_ground_painted set_ground_streamed ground_meshed add_ground_piece "
               "add_ground_piece_of more_ground_piece put_ground_piece drop_ground_piece set_ground_stand_in "
               "show_ground_piece fade_out_ground_piece advance_ground_fades ground_fades ground_piece_hash "
               "ground_chunks set_first_join_piece ground_for"),
    "paint": ("The ground's paint on the GPU: splat layers, pages, a world's paged arrays and the light map.",
              "WORLD_LEAN LEAN_PAGE LEAN_DETAIL LEAN_VERTEX_PAGE world_lean PagedPaint PagedTile "
              "upload_splat_layer upload_pages upload_array upload_array_shaped ArrayShape array_layers "
              "array_shape world_paint_arrays world_page_shape world_detail_shape lean_shape "
              "world_page_layers world_splat_layers world_mesh_tiles world_meshes world_textures far_binding "
              "far_atlas_cols world_splat_array upload_world_paged paged_array upload_shadow",
              "world_paint_pool world_paint_shown world_paint_layer_size world_paint_take world_paint_write "
              "world_paint_show world_paint_let_go ground_paint_warming warm_ground_paint"),
    "ground_wgsl": ("The ground's shaders and their pipeline.",
                    "ground_wgsl GROUND_VS_WGSL SHARP_FADE_FT SHARP_EVERYWHERE sharp_mix_wgsl sharp_mix "
                    "ground_pipeline faded_ground GROUND_SHADOWED_WGSL ground_pages_wgsl splat_binding "
                    "splat_passes_wgsl ground_world_wgsl ground_world_meshed_wgsl",
                    ""),
    "wgsl": ("The shaders of the views, the meshes, the sky and the overlay.",
             "VIEW_WGSL MESH_WGSL mesh_wgsl SKY_WGSL PLACE_WGSL",
             ""),
    "mips": ("Textures' mip levels and their upload.",
             "TEXTURE_CAP capped_size page_layer_mips mips solid_mips SOLID_MIPS mip_keep upload_texture "
             "mips_keeping filtered filtered_share KEEP_TILE KEEP_EDGE upload_texture_keeping Mips "
             "upload_model_mips levels_over upload_mips upload_levels write_layer",
             ""),
    "materials": ("Materials, their samplers and the mesh pipelines they are drawn with.",
                  "ADDITIVE MaterialUniform lod_uniform Blend PipelineKey MaterialKey GpuMaterial "
                  "MaterialSource SamplerKey REPEAT CLAMPED texture_sampler",
                  "blank_material set_anisotropy anisotropy bound_anisotropy material reload_textures "
                  "make_material material_bind pipeline warm_pipelines"),
    "models": ("Models and their textures going up to the GPU.",
               "Range GpuModel strips_of MIPS_IN_THE_FRAME MipsOff FrameUploads LAZY_UPLOADS_A_FRAME",
               "uploaded wait_for_levels_made_off_the_frame texture_levels upload_all upload_models "
               "mips_wanted put_mips model model_within"),
    "give_back": ("Giving GPU memory back (an app sent away) and taking it again.",
                  "",
                  "forget_assets give_back_models set_upload_budget give_back_ground take_back_ground_paint"),
    "cull": ("What a view sees: its projection and frustum, and the sphere an actor is culled by.",
             "ACTOR_CULL_GROWTH actor_sphere view_projection reversed Cull frustum sees",
             ""),
    "views": ("Drawing a frame's views: the render pass, its uniforms, palettes and batches.",
              "PROP_PIXELS PALETTE_ROW VIEW_STRIDE MeshVertex InstanceRaw ViewUniform "
              "Batch begin_pass begin_pass_over palette_texture view_bind_group picture_rect view_rect",
              "offscreen read depth_for write_palette render_over render timed gpu_times gpu_shadow_times "
              "gpu_misses note_drawn draw_views finish"),
    "overlay": ("What is laid over the views: the overlay's patches, the sprites, layers and blits.",
                "Patch PlaceUniform Overlay Blit",
                "draw_overlay bleed bled_sprites draw_sprites set_images layer draw_layer write_overlay "
                "place_bind blit blit_again"),
}

TESTS = {
    "mips": "the_phone_cap_is_for_model_textures a_lean_page_is_its_own_smaller_level "
            "cut_out_mips_keep_the_full_sizes_coverage an_opaque_materials_levels_ignore_its_alpha "
            "a_solid_materials_levels_are_the_discs_own a_materials_level_rule_reaches_the_shader",
    "overlay": "an_overlay_keeps_only_what_it_touched an_overlay_finds_the_rectangle_the_plain_search_finds",
    "ground": "the_gpu_draws_the_far_edge_under_full_and_not_under_original "
              "a_ground_without_meshes_sets_an_empty_group_2 a_wrapped_world_draws_the_far_side_across_its_seam",
    "shaders": "the_paint_program_is_written_out_as_the_shader array_textures_stay_arrays_on_gl "
               "every_shader_translates_for_webgl2 the_splat_fades_out_at_the_sharp_reach",
    "views": "the_frustum_sees_in_front_and_not_behind the_gpu_draws_a_known_scene_as_the_rasteriser_does "
             "a_ghost_actor_is_drawn_at_its_alpha each_actor_counts_its_own_triangles "
             "a_bleed_runs_the_picture_past_the_frame a_posed_actor_is_culled_where_its_pose_puts_it "
             "the_originals_shadow_of_a_posed_actor_is_round_its_pose a_ghost_casts_only_when_it_says_so "
             "the_sky_crossfades_between_two_skies each_view_draws_its_own_sky_and_light "
             "the_original_is_the_discs_fog_and_far_clip "
             "the_whole_map_keeps_the_fog_on_a_map_inside_it the_whole_map_sees_its_far_edge_and_culls_behind "
             "a_4k_frame_fits_in_a_120hz_frame the_gpu_times_its_frames_where_it_can "
             "the_gpu_times_the_sun_maps_apart a_frame_at_half_scale_looks_like_the_full_frame",
}
# Test helpers more than one test file uses stay in gpu/tests.rs.
SHARED = "known_scene known_frame fogged on_the_near_edge flat_chunk"


def text(chunks):
    return "".join(l for c in chunks for l in c).lstrip("\n")


def main():
    lines = open(SRC).read().splitlines(keepends=True)
    info = lex(lines)

    first = next(i for i, l in enumerate(lines) if l.startswith("pub use wgpu;"))
    top = items(lines, info, first, len(lines), 0)

    where, method_of = {}, {}
    for area, (_, names, methods) in AREAS.items():
        for n in names.split():
            where[n] = area
        for n in methods.split():
            method_of[n] = area

    kept, moved = [], {a: [] for a in AREAS}
    methods = {a: [] for a in AREAS}
    kept_methods, public = [], {a: [] for a in AREAS}
    used, used_methods = set(), set()
    tests = None
    for item in top:
        _, vis, kw, name = head(item)
        if kw == "mod" and name == "tests":
            tests = item
        elif kw == "impl" and name == "Renderer":
            k = head(item)[0]
            close = len(item) - 1
            for m in items(item, lex(item), k + 1, close, 1):
                _, mvis, _, mname = head(m)
                area = method_of.get(mname)
                if area is None:
                    kept_methods.append(m)
                else:
                    used_methods.add(mname)
                    if not mvis:
                        m = list(m)
                        j = head(m)[0]
                        m[j] = widen(m[j])
                    methods[area].append(m)
            kept.append(("RENDERER", item[: k + 1]))
        elif kw not in ("use", "mod") and name in where:
            area = where[name]
            used.add(name)
            if vis == "pub" and kw != "impl":
                public[area].append(name)
            moved[area].append(visible(item))
        else:
            kept.append((None, item))

    missing = (set(where) - used) | (set(method_of) - used_methods)
    if missing:
        sys.exit("named but not found: %s" % sorted(missing))

    # The tests, one file an area, their shared helpers in tests.rs.
    def dedent(item):
        sub = lex(item)
        return [l[4:] if sub[i][1] is None and l.startswith("    ") else l for i, l in enumerate(item)]

    k = head(tests)[0]
    of = {n: a for a, names in TESTS.items() for n in names.split()}
    uses, shared, files = [], [], {a: [] for a in TESTS}
    for item in items(tests, lex(tests), k + 1, len(tests) - 1, 1):
        item = dedent(item)
        _, _, kw, name = head(item)
        if kw == "use":
            uses.append(item)
        elif name in SHARED.split():
            shared.append(visible(item))
        elif name in of:
            files[of.pop(name)].append(item)
        else:
            sys.exit("test item with no file: %s" % name)
    if of:
        sys.exit("tests named but not found: %s" % sorted(of))

    for area, (doc, _, _) in AREAS.items():
        body = "//! %s\n\nuse super::*;\n\n" % doc + text(moved[area])
        if methods[area]:
            if moved[area]:
                body += "\n"
            body += "impl Renderer {\n" + text(methods[area]) + "}\n"
        open("%s/%s.rs" % (DIR, area), "x").write(body)

    mods = "\n// The renderer by area (C49).\n"
    for area in AREAS:
        mods += "mod %s;\n" % area
        if moved[area]:
            mods += "use %s::*;\n" % area
        if public[area]:
            mods += "pub use %s::{%s};\n" % (area, ", ".join(public[area]))

    out = "".join(lines[:first])
    for tag, item in kept:
        if tag == "RENDERER":
            out += "".join(item) + text(kept_methods) + "}\n"
        else:
            _, _, kw, name = head(item)
            out += "".join(item)
            if kw == "mod" and name == "texture_frames":
                out += mods
    out += "\n#[cfg(test)]\nmod tests;\n"
    open(SRC, "w").write(out)

    os.makedirs(DIR + "/tests", exist_ok=True)
    root = "//! The GPU renderer's unit tests, a file an area, and what they share.\n\n" + text(uses)
    root += "\n" + "".join("mod %s;\n" % a for a in TESTS) + "\n" + text(shared)
    open(DIR + "/tests.rs", "x").write(root)
    for area, got in files.items():
        open("%s/tests/%s.rs" % (DIR, area), "x").write("use super::*;\n\n" + text(got))


main()
