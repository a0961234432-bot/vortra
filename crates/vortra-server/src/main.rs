mod sandbox;
mod store;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use axum::extract::{Path as AxumPath, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;
use tower_http::cors::{Any, CorsLayer};
use tracing::{info, warn};
use vortra_core::config::WingSmokeSpec;
use vortra_core::contract::{AuditTraceEntry, HealthResponse, SmokeWingResponse};
use vortra_core::mesh::{verify_vbm1, Vbm1Mesh};

use crate::sandbox::run_brep_worker;
use crate::store::VortraStore;

const WORKER_TIMEOUT: Duration = Duration::from_secs(15);
const WORKER_MEMORY_LIMIT_BYTES: usize = 1024 * 1024 * 1024; // 1 GiB

#[derive(Clone)]
struct AppState {
    worker_bin: PathBuf,
    bind_addr: String,
    store: Arc<VortraStore>,
    mesh_cache: Arc<RwLock<HashMap<String, Vec<u8>>>>,
}

fn default_worker_bin() -> PathBuf {
    if let Ok(val) = std::env::var("VORTRA_BREP_BIN") {
        if !val.trim().is_empty() {
            return PathBuf::from(val);
        }
    }
    PathBuf::from("workers/brep-occt/bin/vortra-brep.exe")
}

fn default_data_dir() -> PathBuf {
    if let Ok(val) = std::env::var("VORTRA_DATA_DIR") {
        if !val.trim().is_empty() {
            return PathBuf::from(val);
        }
    }
    PathBuf::from(".vortra-data")
}

fn api_error(status: StatusCode, code: &str, message: impl Into<String>) -> Response {
    (
        status,
        Json(json!({
            "error": code,
            "message": message.into(),
        })),
    )
        .into_response()
}

async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        bind: state.bind_addr.clone(),
        worker_ready: state.worker_bin.is_file(),
        worker_path: state.worker_bin.display().to_string(),
        data_dir: state.store.data_dir().display().to_string(),
    })
}

async fn execute_smoke(state: &AppState, spec: WingSmokeSpec) -> Result<SmokeWingResponse, Response> {
    let validation = spec
        .validate()
        .map_err(|e| api_error(StatusCode::UNPROCESSABLE_ENTITY, "SINGULARITY_REJECTED", e.to_string()))?;

    let output = run_brep_worker(
        state.worker_bin.clone(),
        spec.clone(),
        WORKER_TIMEOUT,
        WORKER_MEMORY_LIMIT_BYTES,
    )
    .await
    .map_err(|e| {
        warn!(error = %e, "brep worker failed");
        api_error(StatusCode::INTERNAL_SERVER_ERROR, "WORKER_FAILED", e.to_string())
    })?;

    let step_text = String::from_utf8_lossy(&output.step_bytes);
    if !step_text.contains("ISO-10303-21;") {
        return Err(api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INVALID_STEP",
            "Worker STEP output missing ISO-10303-21; header",
        ));
    }
    let has_b_spline_surface = step_text.contains("B_SPLINE_SURFACE");

    let mesh = Vbm1Mesh::parse(&output.vbm1_bytes).map_err(|e| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INVALID_VBM1",
            e.to_string(),
        )
    })?;
    let invariants = verify_vbm1(&mesh);

    let step_sha256 = state
        .store
        .put_cas_bytes(&output.step_bytes, "step")
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, "CAS_ERROR", e.to_string()))?;

    {
        let mut cache = state.mesh_cache.write().expect("mesh cache poisoned");
        cache.insert(step_sha256.clone(), output.vbm1_bytes.clone());
    }

    let mut trace = vec![
        AuditTraceEntry {
            stage: "validate".to_string(),
            code: "CONFIG_F64_SI".to_string(),
            message: format!(
                "Validated {} (S={:.6} m^2, AR={:.4})",
                spec.name, validation.planform_area_m2, validation.aspect_ratio
            ),
            source_ref: "vortra-core::config::WingSmokeSpec::validate".to_string(),
        },
        AuditTraceEntry {
            stage: "brep_export".to_string(),
            code: if has_b_spline_surface {
                "NURBS_STEP_OK".to_string()
            } else {
                "NURBS_STEP_MISSING".to_string()
            },
            message: format!(
                "OCCT {} STEP {} bytes, B_SPLINE_SURFACE={}",
                output.meta.occt_version,
                output.step_bytes.len(),
                has_b_spline_surface
            ),
            source_ref: "workers/brep-occt (OpenCASCADE LGPL-2.1+Exception)".to_string(),
        },
        AuditTraceEntry {
            stage: "mesh_invariants".to_string(),
            code: if invariants.watertight {
                "VBM1_WATERTIGHT".to_string()
            } else {
                "VBM1_NON_WATERTIGHT".to_string()
            },
            message: format!(
                "V={}, T={}, E={}, boundary={}, NM={}, NaN={}, genus={:?}",
                invariants.referenced_vertex_count,
                invariants.tri_count,
                invariants.unique_edge_count,
                invariants.boundary_edges,
                invariants.non_manifold_edges,
                invariants.nan_or_inf_count,
                invariants.genus
            ),
            source_ref: "vortra-core::mesh::verify_vbm1".to_string(),
        },
    ];
    for w in &validation.warnings {
        trace.push(AuditTraceEntry {
            stage: "guardrail".to_string(),
            code: "OUT_OF_ENVELOPE_WARN".to_string(),
            message: w.clone(),
            source_ref: "vortra-core::config::WingSmokeSpec::validate".to_string(),
        });
    }

    let mut response = SmokeWingResponse {
        revision_id: 0,
        spec,
        guardrail: validation.guardrail,
        warnings: validation.warnings,
        fillet_state: output.meta.fillet_state,
        occt_version: output.meta.occt_version,
        step_sha256,
        step_size_bytes: output.step_bytes.len() as u64,
        has_b_spline_surface,
        vbm1_size_bytes: output.vbm1_bytes.len() as u64,
        area_m2: output.meta.area_m2,
        volume_m3: output.meta.volume_m3,
        planform_area_m2: validation.planform_area_m2,
        aspect_ratio: validation.aspect_ratio,
        bbox_min: output.meta.bbox_min,
        bbox_max: output.meta.bbox_max,
        solid_valid: output.meta.solid_valid,
        mesh_invariants: invariants,
        worker_wall_ms: output.wall_ms,
        audit_trace: trace,
    };

    state
        .store
        .next_revision_and_record(&mut response)
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, "DB_ERROR", e.to_string()))?;

    Ok(response)
}

async fn smoke_wing_default(State(state): State<AppState>) -> Response {
    match execute_smoke(&state, WingSmokeSpec::default()).await {
        Ok(resp) => (StatusCode::OK, Json(resp)).into_response(),
        Err(err) => err,
    }
}

async fn smoke_wing_post(
    State(state): State<AppState>,
    Json(spec): Json<WingSmokeSpec>,
) -> Response {
    match execute_smoke(&state, spec).await {
        Ok(resp) => (StatusCode::OK, Json(resp)).into_response(),
        Err(err) => err,
    }
}

async fn get_mesh(State(state): State<AppState>, AxumPath(sha256): AxumPath<String>) -> Response {
    let maybe_bytes = {
        let cache = state.mesh_cache.read().expect("mesh cache poisoned");
        cache.get(&sha256).cloned()
    };
    match maybe_bytes {
        Some(bytes) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/octet-stream")],
            bytes,
        )
            .into_response(),
        None => api_error(StatusCode::NOT_FOUND, "MESH_NOT_FOUND", "Unknown mesh SHA-256"),
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "vortra_server=info".into()),
        )
        .init();

    let port: u16 = std::env::var("VORTRA_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(18420);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let data_dir = default_data_dir();
    let worker_bin = default_worker_bin();

    let store = Arc::new(
        VortraStore::open(&data_dir).expect("failed to initialize Vortra SQLite/CAS store"),
    );

    let state = AppState {
        worker_bin: worker_bin.clone(),
        bind_addr: addr.to_string(),
        store,
        mesh_cache: Arc::new(RwLock::new(HashMap::new())),
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/api/v0/health", get(health))
        .route("/api/v0/smoke/wing/default", get(smoke_wing_default))
        .route("/api/v0/smoke/wing", post(smoke_wing_post))
        .route("/api/v0/smoke/mesh/{sha256}", get(get_mesh))
        .layer(cors)
        .with_state(state);

    info!(
        bind = %addr,
        data_dir = %data_dir.display(),
        worker_bin = %worker_bin.display(),
        worker_ready = worker_bin.is_file(),
        "Starting Vortra local server"
    );

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind 127.0.0.1");
    axum::serve(listener, app).await.expect("server error");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn end_to_end_brep_sandbox_smoke_test() {
        let worker = default_worker_bin();
        if !worker.is_file() {
            eprintln!("SKIP: worker binary not found at {}", worker.display());
            return;
        }
        let temp = tempfile::tempdir().expect("temp data dir");
        let store = Arc::new(VortraStore::open(temp.path()).expect("open store"));
        let state = AppState {
            worker_bin: worker,
            bind_addr: "127.0.0.1:0".to_string(),
            store,
            mesh_cache: Arc::new(RwLock::new(HashMap::new())),
        };
        let resp = execute_smoke(&state, WingSmokeSpec::default())
            .await
            .expect("smoke execution must succeed");
        assert!(resp.has_b_spline_surface, "STEP must contain B_SPLINE_SURFACE");
        assert!(resp.solid_valid, "OCCT solid must be valid");
        assert!(resp.area_m2 > 0.0 && resp.volume_m3 > 0.0);
        assert!(
            resp.mesh_invariants.watertight,
            "mesh must be watertight: {:?}",
            resp.mesh_invariants
        );
        assert_eq!(resp.mesh_invariants.non_manifold_edges, 0);
        assert_eq!(resp.mesh_invariants.boundary_edges, 0);
        assert_eq!(resp.mesh_invariants.nan_or_inf_count, 0);
        assert_eq!(resp.revision_id, 1);
    }
}
