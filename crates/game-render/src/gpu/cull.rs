//! What a view sees: its projection and frustum, and the sphere an actor is culled by.

use super::*;

/// How much an actor's bounding sphere is grown by before it is culled against a view (P223): a
/// posed rider reaches past the bind pose's sphere, an arm or a leg thrown out in a wreck.
pub(super) const ACTOR_CULL_GROWTH: f32 = 1.5;
/// **The sphere an actor is culled by** (P223's cull; the user, 2026-10-29: "on mobile my ragdoll is
/// disappearing after a bit on ground"): its model's bind sphere round `at`'s origin, unless it is
/// posed, and then round every posed node, each node's origin reaching the model's radius.
///
/// A posed actor's `at` need not be anywhere near what it draws: the wreck ragdoll's body is drawn
/// with the tumbling bike's `at` and a palette that carries each bone to where it lies (openmx's
/// `Shown::of`), so a body thrown 25–40 ft from the bike was culled with the bike's
/// sphere whenever the wreck camera, which frames the body, left the bike out of view — on every
/// preset alike (High at 1280×720 and Phone at 852×393 lost it on the same 47 of the run's frames).
pub fn actor_sphere(at: &M4, pose: &[M4], radius: f32) -> (V3, f32) {
    let row = |m: &M4, r: usize| v3(m.0[r][0], m.0[r][1], m.0[r][2]);
    let scale = |m: &M4| row(m, 0).len().max(row(m, 1).len()).max(row(m, 2).len());
    if pose.is_empty() {
        return (row(at, 3), radius * scale(at));
    }
    let (mut lo, mut hi) = (v3(f32::MAX, f32::MAX, f32::MAX), v3(f32::MIN, f32::MIN, f32::MIN));
    let mut reach = 0.0f32;
    for node in pose {
        let m = node.mul(*at);
        let o = row(&m, 3);
        lo = v3(lo.x.min(o.x), lo.y.min(o.y), lo.z.min(o.z));
        hi = v3(hi.x.max(o.x), hi.y.max(o.y), hi.z.max(o.z));
        reach = reach.max(radius * scale(&m));
    }
    let centre = lo.add(hi).scale(0.5);
    let r = hi.sub(lo).len() * 0.5 + reach;
    if centre.x.is_finite() && centre.y.is_finite() && centre.z.is_finite() && r.is_finite() {
        (centre, r)
    } else {
        (row(at, 3), radius * scale(at))
    }
}

/// World to clip for a view of this shape, with its far plane at `far`, depth running 0 to 1 from
/// near to far.
pub(super) fn view_projection(camera: &Camera, width: u32, height: u32, far: f32) -> M4 {
    let aspect = width.max(1) as f32 / height.max(1) as f32;
    M4::look_at(camera.eye, camera.at, camera.up()).mul(M4::perspective(camera.fov, aspect, camera.near, far.max(camera.near * 2.0)))
}

/// [`view_projection`] as the GPU draws it: depth reversed, 1 at the near plane and 0 at the far one.
pub(super) fn reversed(vp: M4) -> M4 {
    let mut m = vp.0;
    for row in &mut m {
        row[2] = row[3] - row[2];
    }
    M4(m)
}

/// What one view draws (V32): what its frustum holds, no further than its reach, and nothing too
/// small to make a pixel.
pub struct Cull {
    pub(super) planes: [[f32; 4]; 6],
    pub(super) eye: V3,
    pub(super) reach: f32,
    pub(super) focal: f32,
}

impl Cull {
    /// The cull of `camera` drawn `width` by `height` pixels under `graphics`, for a map `span` feet
    /// across and a scene lit (and fogged) by `light`.
    pub fn of(camera: &Camera, width: u32, height: u32, graphics: Graphics, light: &Lighting, span: f32) -> Cull {
        let vp = view_projection(camera, width, height, graphics.far_clip(light, span));
        Cull {
            planes: frustum(&vp),
            eye: camera.eye,
            reach: graphics.fog(light, span).reach,
            focal: camera.focal(height.max(1) as usize),
        }
    }

    /// Whether a sphere is in view: inside the frustum and not past the reach.
    pub fn sees(&self, centre: V3, radius: f32) -> bool {
        centre.sub(self.eye).len() - radius <= self.reach && sees(&self.planes, centre, radius)
    }

    /// Whether a sphere is wholly in view: inside every plane of the frustum and within the reach.
    pub fn holds(&self, centre: V3, radius: f32) -> bool {
        centre.sub(self.eye).len() + radius <= self.reach && self.planes.iter().all(|p| p[0] * centre.x + p[1] * centre.y + p[2] * centre.z + p[3] >= radius)
    }

    /// How far the camera is from a sphere's surface; 0 inside it.
    pub fn distance(&self, centre: V3, radius: f32) -> f32 {
        (centre.sub(self.eye).len() - radius).max(0.0)
    }

    /// Whether a sphere is at least `pixels` across on screen.
    pub fn big_enough(&self, centre: V3, radius: f32, pixels: f32) -> bool {
        2.0 * radius * self.focal >= pixels * centre.sub(self.eye).len()
    }
}

/// The frustum's planes out of a row-vector world-to-clip matrix: left, right, bottom, top, near, far,
/// as `(normal, offset)` with the inside where `normal . p + offset >= 0`.
pub(super) fn frustum(vp: &M4) -> [[f32; 4]; 6] {
    let m = vp.0;
    let col = |k: usize| [m[0][k], m[1][k], m[2][k], m[3][k]];
    let (x, y, z, w) = (col(0), col(1), col(2), col(3));
    let plane = |a: [f32; 4], s: f32, b: [f32; 4]| {
        let p = [a[0] + s * b[0], a[1] + s * b[1], a[2] + s * b[2], a[3] + s * b[3]];
        let n = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt().max(1e-12);
        [p[0] / n, p[1] / n, p[2] / n, p[3] / n]
    };
    [plane(w, 1.0, x), plane(w, -1.0, x), plane(w, 1.0, y), plane(w, -1.0, y), plane(z, 0.0, z), plane(w, -1.0, z)]
}

pub(super) fn sees(planes: &[[f32; 4]; 6], c: V3, r: f32) -> bool {
    planes.iter().all(|p| p[0] * c.x + p[1] * c.y + p[2] * c.z + p[3] >= -r)
}
