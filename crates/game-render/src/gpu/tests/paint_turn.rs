use super::*;

/// B147: the GPU's ground shaders turn each paint pass by its `Pass::turn`, the curve table's
/// entry at or below its `Angle` (B123), as the software path does, not by the exact sine and
/// cosine: free09's grass at Angle 30 lands up to 4.4 ft off the original's otherwise (T34).
#[test]
fn ground_shaders_turn_each_pass_by_the_tables_entry() {
    let layer = |_: &str| Some(Texture { width: 1, height: 1, rgba: vec![255; 4] });
    let psm = "[General]\n\
        TotalShaderPasses = 2\n\
        [ShaderPass_1]\nTextureMap_1 = Grass\n\
        [ShaderPass_1_Animator_1]\nAlgorithm = UVAnimation\nAngle = 30\n\
        [ShaderPass_2]\nTextureMap_1 = Sand\n\
        [ShaderPass_2_Animator_1]\nAlgorithm = UVAnimation\nAngle = 45\n";
    let splat = Splat::parse(psm, layer);
    let world = ground_wgsl(Some(&splat), [1.0; 3]);
    let disc = splat_passes_wgsl(&splat, 0);
    for pass in &splat.passes {
        let (sin, cos) = pass.turn;
        let (exact_sin, exact_cos) = pass.angle.sin_cos();
        assert!(sin != exact_sin && cos != exact_cos, "Angle {}: the table's turn should differ from the exact one", pass.angle);
        let turned = format!("(x * {cos:?} + z * {sin:?})");
        let exact = format!("(x * {exact_cos:?} + z * {exact_sin:?})");
        assert!(world.contains(&turned), "world shader, Angle {}: wants {turned}\n{world}", pass.angle);
        assert!(!world.contains(&exact), "world shader, Angle {}: holds the exact {exact}", pass.angle);
        let turned = format!("(q.x * {cos:?} + q.y * {sin:?})");
        let exact = format!("(q.x * {exact_cos:?} + q.y * {exact_sin:?})");
        assert!(disc.contains(&turned), "disc map passes, Angle {}: wants {turned}\n{disc}", pass.angle);
        assert!(!disc.contains(&exact), "disc map passes, Angle {}: holds the exact {exact}", pass.angle);
    }
}
