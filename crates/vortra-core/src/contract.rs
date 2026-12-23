use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::config::{GuardrailStatus, WingSmokeSpec};
use crate::mesh::MeshInvariantReport;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
pub enum FilletBuildState {
    SkippedSmoke,
    SkippedDragging,
    Pending,
    Applied,
    FallbackSharpJunction,
    FallbackMultibodyCompound,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export)]
pub struct AuditTraceEntry {
    pub stage: String,
    pub code: String,
    pub message: String,
    pub source_ref: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct WorkerMeta {
    pub occt_version: String,
    pub fillet_state: FilletBuildState,
    pub area_m2: f64,
    pub volume_m3: f64,
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    pub vertex_count: u32,
    pub tri_count: u32,
    pub sharp_edge_count: u32,
    pub solid_valid: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export)]
pub struct SmokeWingResponse {
    pub revision_id: u64,
    pub spec: WingSmokeSpec,
    pub guardrail: GuardrailStatus,
    pub warnings: Vec<String>,
    pub fillet_state: FilletBuildState,
    pub occt_version: String,
    pub step_sha256: String,
    pub step_size_bytes: u64,
    pub has_b_spline_surface: bool,
    pub vbm1_size_bytes: u64,
    pub area_m2: f64,
    pub volume_m3: f64,
    pub planform_area_m2: f64,
    pub aspect_ratio: f64,
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    pub solid_valid: bool,
    pub mesh_invariants: MeshInvariantReport,
    pub worker_wall_ms: f64,
    pub audit_trace: Vec<AuditTraceEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export)]
pub struct HealthResponse {
    pub status: String,
    pub bind: String,
    pub worker_ready: bool,
    pub worker_path: String,
    pub data_dir: String,
}
