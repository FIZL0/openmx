//! The game files an MXA track's scenery is written as (MD260): a solid as a `.col`, a shape as a
//! `.psg`, its picture as a `.pst` and `.psm`. And the pictures it comes with, read: `.tga` (MX vs.
//! ATV's PC ground textures), `.png` and `.jpg` (an imported model's).
//!
//! The layouts are the ones `game_sim::track::Mesh`, `game_render::psg` and `game_render::pst` read;
//! what those readers skip is written as the discs' files have it. `tests/mxa_scenery.rs` reads each
//! back through them.

use game_render::pst::Texture;
use std::collections::HashMap;

pub type P3 = [f32; 3];

pub fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn dot(a: P3, b: P3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `a` at length 1; `None` where it has no direction.
pub fn unit(a: P3) -> Option<P3> {
    let n = dot(a, a).sqrt();
    (n.is_finite() && n > 1e-12).then(|| a.map(|c| c / n))
}

/// The lowest and highest corner of a set of points.
pub fn bounds(points: impl IntoIterator<Item = P3>) -> Option<(P3, P3)> {
    points.into_iter().fold(None, |b, p| match b {
        None => Some((p, p)),
        Some((lo, hi)) => Some(([0, 1, 2].map(|k| p[k].min(lo[k])), [0, 1, 2].map(|k| p[k].max(hi[k])))),
    })
}

fn word(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn floats(out: &mut Vec<u8>, v: &[f32]) {
    for f in v {
        out.extend_from_slice(&f.to_le_bytes());
    }
}

// ---- .col ---------------------------------------------------------------------------------------

/// The most triangles one `.col` holds: a child word has 15 bits for a triangle's or a node's number.
pub const COL_TRIANGLES: usize = 32767;

/// The surface word a building's `.col` has on MX vs. ATV's maps.
const COL_SURFACE: u32 = 1;

/// A triangle mesh as a `.col`, solid from the side its corners turn clockwise on. `None` when no
/// triangle has an area.
pub fn col(points: &[P3], triangles: &[[u32; 3]]) -> Option<Vec<u8>> {
    // Corners at one place are one vertex.
    let (mut verts, mut seen) = (Vec::<P3>::new(), HashMap::new());
    let mut tris: Vec<([u16; 3], P3)> = Vec::new();
    for t in triangles {
        let p = t.map(|i| points[i as usize]);
        let Some(n) = unit(cross(sub(p[1], p[0]), sub(p[2], p[0]))) else { continue };
        let at = p.map(|p| {
            *seen.entry(p.map(|c| (c + 0.0).to_bits())).or_insert_with(|| {
                verts.push(p);
                verts.len() - 1
            })
        });
        if at.iter().any(|&i| i > 0xffff) || tris.len() == COL_TRIANGLES {
            return None;
        }
        tris.push((at.map(|i| i as u16), n));
    }
    // A tree has two children a node, so a lone triangle is there twice.
    if tris.len() == 1 {
        tris.push(tris[0]);
    }
    if tris.is_empty() {
        return None;
    }
    let mut normals = vec![[0f32; 3]; verts.len()];
    for (t, n) in &tris {
        for &i in t {
            let to = &mut normals[i as usize];
            *to = [0, 1, 2].map(|k| to[k] + n[k]);
        }
    }

    // The tree, a node before its children: each splits its triangles in halves along the longest
    // side of their middles' box.
    struct Node {
        lo: P3,
        hi: P3,
        children: [u16; 2],
    }
    let corners = |t: usize| tris[t].0.map(|i| verts[i as usize]);
    let middle = |t: usize, k: usize| corners(t).iter().map(|p| p[k]).sum::<f32>();
    let mut order: Vec<usize> = (0..tris.len()).collect();
    let mut nodes: Vec<Node> = Vec::with_capacity(tris.len());
    // (from, to, the parent's child word to fill)
    let mut todo = vec![(0usize, order.len(), None::<(usize, usize)>)];
    while let Some((from, to, parent)) = todo.pop() {
        let me = if to - from == 1 { 0x8000 | order[from] as u16 } else { nodes.len() as u16 };
        if let Some((node, side)) = parent {
            nodes[node].children[side] = me;
        }
        if to - from == 1 {
            continue;
        }
        let part = &mut order[from..to];
        let (lo, hi) = bounds(part.iter().flat_map(|&t| corners(t))).expect("a node has triangles");
        let (mlo, mhi) = bounds(part.iter().map(|&t| [0, 1, 2].map(|k| middle(t, k)))).expect("a node has triangles");
        let side = sub(mhi, mlo);
        let axis = (0..3).max_by(|&a, &b| side[a].total_cmp(&side[b])).expect("three axes");
        let half = part.len() / 2;
        part.select_nth_unstable_by(half, |&a, &b| middle(a, axis).total_cmp(&middle(b, axis)).then(a.cmp(&b)));
        let k = nodes.len();
        nodes.push(Node { lo, hi, children: [0; 2] });
        todo.push((from + half, to, Some((k, 1))));
        todo.push((from, from + half, Some((k, 0))));
    }

    let mut out = Vec::new();
    word(&mut out, 1234);
    out.extend_from_slice(b"col\0");
    for v in [2, 0, COL_SURFACE] {
        word(&mut out, v);
    }
    floats(&mut out, &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
    word(&mut out, 0);
    for n in [verts.len(), nodes.len(), tris.len(), 0] {
        word(&mut out, n as u32);
    }
    verts.iter().for_each(|v| floats(&mut out, v));
    word(&mut out, 1);
    normals.iter().for_each(|&n| floats(&mut out, &unit(n).unwrap_or([0.0, 1.0, 0.0])));
    for n in &nodes {
        let half = [0, 1, 2].map(|k| (n.hi[k] - n.lo[k]) / 2.0);
        floats(&mut out, &[half.iter().map(|h| (2.0 * h).max(0.01)).product::<f32>()]);
        floats(&mut out, &[0, 1, 2].map(|k| (n.lo[k] + n.hi[k]) / 2.0));
        floats(&mut out, &half);
        n.children.iter().for_each(|c| out.extend_from_slice(&c.to_le_bytes()));
    }
    for (t, n) in &tris {
        floats(&mut out, &[-dot(*n, verts[t[0] as usize])]);
        floats(&mut out, n);
        t.iter().for_each(|i| out.extend_from_slice(&i.to_le_bytes()));
    }
    Some(out)
}

// ---- .psg ---------------------------------------------------------------------------------------

/// One corner of a drawn triangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub at: P3,
    pub normal: P3,
    pub uv: [f32; 2],
}

/// The triangles one material draws.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub material: String,
    pub corners: Vec<[Corner; 3]>,
}

/// Triangles in one mesh of a `.psg`: its vertices are counted in 16 bits.
const MESH_TRIANGLES: usize = 65535 / 3;

/// A still model as a `.psg`: one node, one level of detail, each triangle a strip of its own.
pub fn psg(name: &str, parts: &[Part]) -> Vec<u8> {
    let meshes: Vec<(&str, &[[Corner; 3]])> =
        parts.iter().flat_map(|p| p.corners.chunks(MESH_TRIANGLES).map(move |c| (p.material.as_str(), c))).collect();
    let every = || parts.iter().flat_map(|p| p.corners.iter().flatten());
    let (lo, hi) = bounds(every().map(|c| c.at)).unwrap_or_default();
    let most = |v: &mut dyn Iterator<Item = f32>| v.fold(0f32, |a, b| a.max(b.abs()));
    let step = |m: f32| if m > 0.0 { m / 32767.0 } else { 1.0 / 32767.0 };
    let scales = [
        step(most(&mut every().flat_map(|c| c.at))),
        1.0 / 127.0,
        step(most(&mut every().map(|c| c.uv[0]))),
        step(most(&mut every().map(|c| c.uv[1]))),
    ];
    let text = |s: &str, n: usize| {
        let mut b: Vec<u8> = s.bytes().take(n - 1).collect();
        b.resize(n, 0);
        b
    };
    let mut out = b"psg\0".to_vec();
    word(&mut out, 5);
    word(&mut out, 1);
    out.extend(text(name, 128));
    floats(&mut out, &[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
    let half = sub(hi, lo).map(|c| c / 2.0);
    floats(&mut out, &[0, 1, 2].map(|k| lo[k] + half[k]));
    floats(&mut out, &half);
    floats(&mut out, &[dot(half, half).sqrt()]);
    word(&mut out, u32::MAX);
    word(&mut out, meshes.len() as u32);
    for (material, _) in &meshes {
        out.extend(text(material, 64));
    }
    floats(&mut out, &scales);
    out.extend([0u8; 16]);
    word(&mut out, 1);
    floats(&mut out, &[f32::MAX]);
    word(&mut out, meshes.len() as u32);
    for (k, (_, tris)) in meshes.iter().enumerate() {
        // Which arrays its vertices have (1 position, 2 normal, 4 uv), one level of detail, no name.
        for v in [k as u32, 7, 1] {
            word(&mut out, v);
        }
        out.push(0);
        let stream = stream(tris, &scales);
        floats(&mut out, &[f32::MAX]);
        out.extend_from_slice(&((tris.len() * 3) as u16).to_le_bytes());
        out.extend_from_slice(&((tris.len() * 3) as u16).to_le_bytes());
        word(&mut out, stream.len() as u32);
        out.extend(stream);
    }
    // One node list, the one node, for every mesh.
    word(&mut out, 0x4000_0001);
    word(&mut out, 1);
    out.push(0);
    out
}

/// A mesh's VIF packet: batches of five triangles, each the GIF tag, the positions, the normals, the
/// texture coordinates and a start of the microprogram, as the discs' models have them.
fn stream(tris: &[[Corner; 3]], scales: &[f32; 4]) -> Vec<u8> {
    let mut out = Vec::new();
    for batch in tris.chunks(5) {
        let n = batch.len() as u32 * 3;
        word(&mut out, 0x6c01_8000);
        for v in [0x8000 | n, 0x3002_4000, 0x412, 0] {
            word(&mut out, v);
        }
        let corners = || batch.iter().flat_map(|t| t.iter().enumerate());
        word(&mut out, 0x6d00_8001 | n << 16);
        for (i, c) in corners() {
            for v in c.at {
                out.extend_from_slice(&((v / scales[0]).round() as i16).to_le_bytes());
            }
            // The node's slot, and the flag that no triangle ends here.
            out.extend_from_slice(&(if i < 2 { 0x8010u16 } else { 0x0010 }).to_le_bytes());
        }
        word(&mut out, 0x6a00_8011 | n << 16);
        for (_, c) in corners() {
            out.extend(c.normal.map(|v| (v * 127.0).round() as i8 as u8));
        }
        out.resize(out.len().next_multiple_of(4), 0);
        word(&mut out, 0x6500_8021 | n << 16);
        for (_, c) in corners() {
            for k in 0..2 {
                out.extend_from_slice(&((c.uv[k] / scales[2 + k]).round() as i16).to_le_bytes());
            }
        }
        word(&mut out, 0x1700_0000);
    }
    out
}

/// A `.psg` drawn `scale` times its size: its root nodes' matrices scaled.
pub fn scaled_psg(psg: &[u8], scale: f32) -> Result<Vec<u8>, String> {
    let mut out = psg.to_vec();
    let nodes = psg.get(8..12).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or("a cut .psg")?;
    if nodes > psg.len() / 224 || 12 + nodes * 224 > psg.len() {
        return Err("a cut .psg".into());
    }
    let mut scale_at = |at: usize| {
        let v = f32::from_le_bytes([psg[at], psg[at + 1], psg[at + 2], psg[at + 3]]) * scale;
        out[at..at + 4].copy_from_slice(&v.to_le_bytes());
    };
    for n in 0..nodes {
        let node = 12 + 224 * n;
        if psg[node + 223] & 0x80 != 0 {
            for row in 0..4 {
                (0..3).for_each(|c| scale_at(node + 128 + 16 * row + 4 * c));
            }
        }
    }
    Ok(out)
}

// ---- pictures -----------------------------------------------------------------------------------

/// Where the GS keeps a 256-colour palette's colour `i` (`game_render::pst`'s swap, its own inverse).
fn unswizzle(i: usize) -> usize {
    (i & 0xe7) | ((i & 8) << 1) | ((i & 0x10) >> 1)
}

/// A picture as a 256-colour `.pst`, its sides brought to powers of two of at most `most`.
pub fn pst(t: &Texture, most: usize) -> Vec<u8> {
    let side = |n: usize| {
        let up = n.max(8).next_power_of_two();
        // The nearer power of two.
        (if up - n.max(8) > up / 4 { up / 2 } else { up }).min(most)
    };
    let (w, h) = (side(t.width), side(t.height));
    let t = &shrunk(t, w, h);
    let (palette, pixels) = quantise(&t.rgba);
    let mut out = Vec::with_capacity(1052 + w * h);
    word(&mut out, 0x0002_0002);
    word(&mut out, 0x28);
    let mut table = [0u8; 1024];
    for (i, c) in palette.iter().enumerate() {
        // The GS's opaque is 0x80.
        table[4 * unswizzle(i)..][..4].copy_from_slice(&[c[0], c[1], c[2], c[3].div_ceil(2)]);
    }
    out.extend(table);
    for v in [1, h, w, w * h, 0] {
        word(&mut out, v as u32);
    }
    out.extend(pixels);
    out
}

/// A picture at another size: every pixel the mean of those it covers when smaller, blended when not.
fn shrunk(t: &Texture, w: usize, h: usize) -> Texture {
    if (t.width, t.height) == (w, h) {
        return t.clone();
    }
    // A whole multiple first, so no pixel is passed over.
    let (fx, fy) = ((t.width / w).max(1), (t.height / h).max(1));
    let (bw, bh) = (t.width / fx, t.height / fy);
    let mut rgba = Vec::with_capacity(bw * bh * 4);
    for y in 0..bh {
        for x in 0..bw {
            let mut sum = [0u32; 4];
            for (dy, dx) in (0..fy).flat_map(|dy| (0..fx).map(move |dx| (dy, dx))) {
                let at = 4 * ((y * fy + dy) * t.width + x * fx + dx);
                (0..4).for_each(|k| sum[k] += u32::from(t.rgba[at + k]));
            }
            rgba.extend(sum.map(|s| (s / (fx * fy) as u32) as u8));
        }
    }
    let b = Texture { width: bw, height: bh, rgba };
    if (bw, bh) == (w, h) { b } else { game_render::replace::resample(&b, w, h) }
}

/// At most 256 colours for a picture and each pixel's: the box of its colours cut at the middle of
/// its widest side until there are enough, each box its mean.
fn quantise(rgba: &[u8]) -> (Vec<[u8; 4]>, Vec<u8>) {
    let mut count: HashMap<[u8; 4], u32> = HashMap::new();
    for p in rgba.chunks_exact(4) {
        *count.entry([p[0], p[1], p[2], p[3]]).or_default() += 1;
    }
    let mut colours: Vec<([u8; 4], u32)> = count.into_iter().collect();
    colours.sort_unstable();
    let widest = |b: &[([u8; 4], u32)]| {
        (0..4)
            .map(|k| {
                let (lo, hi) = b.iter().fold((255u8, 0u8), |(lo, hi), (c, _)| (lo.min(c[k]), hi.max(c[k])));
                (hi.saturating_sub(lo), k)
            })
            .max()
            .unwrap_or((0, 0))
    };
    let mut boxes = vec![colours];
    while boxes.len() < 256 {
        let weight = |b: &[([u8; 4], u32)]| u64::from(widest(b).0) * b.iter().map(|c| u64::from(c.1)).sum::<u64>();
        let Some(i) = (0..boxes.len()).filter(|&i| boxes[i].len() > 1).max_by_key(|&i| (weight(&boxes[i]), std::cmp::Reverse(i))) else { break };
        let mut b = boxes.swap_remove(i);
        let k = widest(&b).1;
        b.sort_unstable_by_key(|(c, _)| (c[k], *c));
        let half = b.iter().map(|c| u64::from(c.1)).sum::<u64>() / 2;
        let mut sum = 0;
        let cut = b.iter().position(|c| {
            sum += u64::from(c.1);
            sum > half
        });
        let rest = b.split_off(cut.unwrap_or(1).clamp(1, b.len() - 1));
        boxes.extend([b, rest]);
    }
    let mut of = HashMap::new();
    let palette = boxes
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let n = b.iter().map(|c| u64::from(c.1)).sum::<u64>().max(1);
            b.iter().for_each(|(c, _)| {
                of.insert(*c, i as u8);
            });
            [0, 1, 2, 3].map(|k| ((b.iter().map(|(c, m)| u64::from(c[k]) * u64::from(*m)).sum::<u64>() + n / 2) / n) as u8)
        })
        .collect();
    (palette, rgba.chunks_exact(4).map(|p| of[&[p[0], p[1], p[2], p[3]]]).collect())
}

/// A picture's mean colour.
pub fn mean(t: &Texture) -> [u8; 3] {
    let n = (t.rgba.len() / 4).max(1) as u64;
    [0, 1, 2].map(|k| (t.rgba.iter().skip(k).step_by(4).map(|&c| u64::from(c)).sum::<u64>() / n) as u8)
}

/// The largest side a picture is read at.
const MOST: usize = 8192;

/// A true-colour `.tga` (24 or 32 bits), plain or run-length packed.
pub fn tga(b: &[u8]) -> Result<Texture, String> {
    let cut = || "a cut .tga".to_owned();
    let head = b.get(..18).ok_or_else(cut)?;
    let (width, height) = (usize::from(u16::from_le_bytes([head[12], head[13]])), usize::from(u16::from_le_bytes([head[14], head[15]])));
    let bytes = usize::from(head[16]) / 8;
    if head[1] != 0 || !matches!(head[2], 2 | 10) || !matches!(head[16], 24 | 32) {
        return Err("a .tga that is not true colour".into());
    }
    if width == 0 || height == 0 || width > MOST || height > MOST {
        return Err(format!("a .tga of {width} × {height}"));
    }
    let mut at = 18 + usize::from(head[0]);
    let mut take = |n: usize| {
        let out = b.get(at..at + n).ok_or_else(cut);
        at += n;
        out
    };
    let colour = |p: &[u8]| [p[2], p[1], p[0], if p.len() == 4 { p[3] } else { 255 }];
    let mut pixels: Vec<[u8; 4]> = Vec::with_capacity(width * height);
    if head[2] == 2 {
        pixels.extend(take(width * height * bytes)?.chunks_exact(bytes).map(colour));
    }
    while pixels.len() < width * height {
        let run = take(1)?[0];
        let n = usize::from(run & 0x7f) + 1;
        if run & 0x80 != 0 {
            let c = colour(take(bytes)?);
            pixels.extend(std::iter::repeat_n(c, n));
        } else {
            pixels.extend(take(n * bytes)?.chunks_exact(bytes).map(colour));
        }
    }
    pixels.truncate(width * height);
    // Rows go up from the bottom unless bit 5 says down.
    let down = head[17] & 0x20 != 0;
    let rgba = (0..height).flat_map(|y| &pixels[(if down { y } else { height - 1 - y }) * width..][..width]).flatten().copied().collect();
    Ok(Texture { width, height, rgba })
}

/// A `.png` of any kind, as 8-bit RGBA.
pub fn png(b: &[u8]) -> Result<Texture, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(b));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let (w, h) = (reader.info().width as usize, reader.info().height as usize);
    if w > MOST || h > MOST {
        return Err(format!("a .png of {w} × {h}"));
    }
    let mut buf = vec![0; reader.output_buffer_size().ok_or("a .png too big")?];
    let got = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let buf = &buf[..got.buffer_size()];
    let rgba = match got.color_type {
        png::ColorType::Rgba => buf.to_vec(),
        png::ColorType::GrayscaleAlpha => buf.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        other => return Err(format!("a .png of {other:?}")),
    };
    Ok(Texture { width: w, height: h, rgba })
}

/// A `.jpg`, baseline or progressive (not the rare arithmetic-coded kind), as 8-bit RGBA. One cut
/// short among its pixels may read as far as it goes.
pub fn jpg(b: &[u8]) -> Result<Texture, String> {
    use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
    let options = DecoderOptions::default().set_max_width(MOST).set_max_height(MOST).jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(b), options);
    let rgba = decoder.decode().map_err(|e| e.to_string())?;
    let (width, height) = decoder.dimensions().ok_or("a .jpg of no size")?;
    if rgba.len() != width * height * 4 {
        return Err(format!("a .jpg of {width} × {height} with {} bytes", rgba.len()));
    }
    Ok(Texture { width, height, rgba })
}

/// A `.png` or a `.jpg`, told apart by how it starts.
pub fn picture(b: &[u8]) -> Result<Texture, String> {
    if b.starts_with(&[0xff, 0xd8, 0xff]) { jpg(b) } else { png(b) }
}

/// The material that draws a texture; `cut` when its clear pixels are holes.
pub fn psm(texture: &str, cut: bool) -> String {
    let holes = if cut { "alphaTestOnOff_1 = 1\r\nalphaTestMethod_1 = 5\r\nalphaReferenceValue_1 = 64\r\n" } else { "" };
    format!("[General]\r\nTotalShaderPasses = 1\r\n\r\n[ShaderPass_1]\r\nmicroProgramName = Vu1StripDiffuse.vuo\r\nTextureMap_1 = {texture}\r\n{holes}")
}
