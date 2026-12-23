pub mod config;
pub mod contract;
pub mod mesh;

#[cfg(test)]
mod tests {
    use super::config::{GuardrailStatus, WingSmokeSpec};
    use super::contract::SmokeWingResponse;
    use super::mesh::{verify_vbm1, Vbm1Mesh};

    fn tetrahedron_mesh() -> Vbm1Mesh {
        // Consistent outward winding for a regular-ish tetrahedron
        let positions = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        let normals = vec![
            [-0.577, -0.577, -0.577],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        let indices = vec![
            [0, 2, 1], // bottom (-z)
            [0, 1, 3], // side (-y)
            [1, 2, 3], // slant (+x+y+z)
            [2, 0, 3], // side (-x)
        ];
        let sharp_edges = vec![[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]];
        Vbm1Mesh {
            vertex_count: positions.len() as u32,
            tri_count: indices.len() as u32,
            sharp_edge_count: sharp_edges.len() as u32,
            positions,
            normals,
            indices,
            sharp_edges,
        }
    }

    #[test]
    fn aero_200_default_is_nominal_and_exact() {
        let spec = WingSmokeSpec::default();
        let outcome = spec.validate().expect("default spec must be valid");
        assert_eq!(outcome.guardrail, GuardrailStatus::Nominal);
        assert!(outcome.warnings.is_empty());
        let expected_s = 0.5 * (0.28 + 0.18) * 2.0;
        let expected_ar = 4.0 / expected_s;
        assert!((outcome.planform_area_m2 - expected_s).abs() < 1e-12);
        assert!((outcome.aspect_ratio - expected_ar).abs() < 1e-12);
    }

    #[test]
    fn soft_out_of_envelope_never_clamps() {
        let spec = WingSmokeSpec {
            dihedral_deg: 22.0,
            ..WingSmokeSpec::default()
        };
        let outcome = spec.validate().expect("soft OOB must be allowed");
        assert_eq!(outcome.guardrail, GuardrailStatus::OutOfEnvelopeWarn);
        assert!(!outcome.warnings.is_empty());
        assert_eq!(spec.dihedral_deg, 22.0);
    }

    #[test]
    fn singularity_and_nan_are_rejected() {
        let zero_span = WingSmokeSpec {
            span_m: 0.0,
            ..WingSmokeSpec::default()
        };
        assert!(zero_span.validate().is_err());

        let nan_chord = WingSmokeSpec {
            root_chord_m: f64::NAN,
            ..WingSmokeSpec::default()
        };
        assert!(nan_chord.validate().is_err());
    }

    #[test]
    fn mesh_invariants_pass_for_watertight_tetrahedron() {
        let mesh = tetrahedron_mesh();
        let bytes = mesh.to_bytes();
        let parsed = Vbm1Mesh::parse(&bytes).expect("VBM1 round-trip must parse");
        let report = verify_vbm1(&parsed);
        assert!(report.watertight, "expected watertight: {report:?}");
        assert_eq!(report.boundary_edges, 0);
        assert_eq!(report.non_manifold_edges, 0);
        assert_eq!(report.duplicate_directed_edges, 0);
        assert_eq!(report.nan_or_inf_count, 0);
        assert_eq!(report.euler_characteristic, 2);
        assert_eq!(report.genus, Some(0));
    }

    #[test]
    fn mesh_invariants_fail_on_open_boundary_non_manifold_and_nan() {
        // Open hole (missing face)
        let mut open = tetrahedron_mesh();
        open.indices.pop();
        open.tri_count -= 1;
        let r_open = verify_vbm1(&open);
        assert!(!r_open.watertight);
        assert_eq!(r_open.boundary_edges, 3);

        // Non-manifold edge (3 faces sharing edge 0-1)
        let mut nm = tetrahedron_mesh();
        nm.positions.push([0.5, -1.0, 0.5]);
        nm.normals.push([0.0, -1.0, 0.0]);
        nm.vertex_count += 1;
        nm.indices.push([0, 1, 4]);
        nm.tri_count += 1;
        let r_nm = verify_vbm1(&nm);
        assert!(!r_nm.watertight);
        assert_eq!(r_nm.non_manifold_edges, 1);

        // NaN vertex
        let mut nan = tetrahedron_mesh();
        nan.positions[0][0] = f32::NAN;
        let r_nan = verify_vbm1(&nan);
        assert!(!r_nan.watertight);
        assert_eq!(r_nan.nan_or_inf_count, 1);

        // Inverted face winding -> duplicate directed edges
        let mut inv = tetrahedron_mesh();
        inv.indices[0] = [0, 1, 2];
        let r_inv = verify_vbm1(&inv);
        assert!(!r_inv.watertight);
        assert!(r_inv.duplicate_directed_edges > 0);
    }

    #[test]
    fn json_schema_generation_contains_required_types() {
        let schema = schemars::schema_for!(WingSmokeSpec);
        let text = serde_json::to_string_pretty(&schema).expect("schema json");
        assert!(text.contains("span_m"));
        assert!(text.contains("thickness_ratio"));

        let resp_schema = schemars::schema_for!(SmokeWingResponse);
        let resp_text = serde_json::to_string_pretty(&resp_schema).expect("resp schema json");
        assert!(resp_text.contains("has_b_spline_surface"));
        assert!(resp_text.contains("mesh_invariants"));
    }
}
