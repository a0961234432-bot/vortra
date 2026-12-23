import { useEffect, useRef } from "react";
import { ViewportController } from "./engine/ViewportController";
import { useSmokeStore } from "./store/useSmokeStore";

export function App() {
  const stageRef = useRef<HTMLDivElement | null>(null);
  const controllerRef = useRef<ViewportController | null>(null);

  const loading = useSmokeStore((s) => s.loading);
  const error = useSmokeStore((s) => s.error);
  const data = useSmokeStore((s) => s.data);
  const mesh = useSmokeStore((s) => s.mesh);
  const rebuildDefault = useSmokeStore((s) => s.rebuildDefault);

  useEffect(() => {
    if (!stageRef.current) return;
    const ctrl = new ViewportController(stageRef.current);
    controllerRef.current = ctrl;
    void rebuildDefault();
    return () => {
      ctrl.dispose();
      controllerRef.current = null;
    };
  }, [rebuildDefault]);

  useEffect(() => {
    if (mesh && controllerRef.current) {
      controllerRef.current.setWingMesh(mesh);
    }
  }, [mesh]);

  const inv = data?.mesh_invariants;

  return (
    <main className="stage" ref={stageRef}>
      <header className="hud hud-top-left">
        <span className="brand-mark" aria-hidden="true" />
        <div>
          <div className="brand-title">Vortra</div>
          <div className="brand-sub">Phase 0B Smoke · Tech CAD</div>
        </div>
        <button
          type="button"
          className="btn btn-primary"
          disabled={loading}
          onClick={() => void rebuildDefault()}
        >
          {loading ? "Rebuilding..." : "Rebuild B-Rep"}
        </button>
      </header>

      <section className="hud hud-top-center" aria-label="B-Rep smoke verification metrics">
        <div className="kpi-item">
          <span className="kpi-label">Model</span>
          <span className="kpi-value">{data?.spec.name ?? "Aero-200 Trainer"}</span>
        </div>
        <div className="hud-divider" />
        <div className="kpi-item">
          <span className="kpi-label">Area (S_wet)</span>
          <span className="kpi-value num">
            {data ? `${data.area_m2.toFixed(4)} m^2` : "--"}
          </span>
        </div>
        <div className="hud-divider" />
        <div className="kpi-item">
          <span className="kpi-label">Volume</span>
          <span className="kpi-value num">
            {data ? `${(data.volume_m3 * 1e3).toFixed(3)} L` : "--"}
          </span>
        </div>
        <div className="hud-divider" />
        <div className="kpi-item">
          <span className="kpi-label">Invariants</span>
          <span
            className={`kpi-value num ${
              inv ? (inv.watertight && inv.non_manifold_edges === 0 ? "kpi-ok" : "kpi-err") : ""
            }`}
          >
            {inv
              ? `${inv.watertight ? "WT=PASS" : "WT=FAIL"} · NM=${inv.non_manifold_edges}`
              : "--"}
          </span>
        </div>
        <div className="hud-divider" />
        <div className="kpi-item">
          <span className="kpi-label">STEP NURBS</span>
          <span
            className={`kpi-value num ${
              data ? (data.has_b_spline_surface ? "kpi-ok" : "kpi-err") : ""
            }`}
          >
            {data ? (data.has_b_spline_surface ? "B_SPLINE_SURFACE" : "MISSING") : "--"}
          </span>
        </div>
        <div className="hud-divider" />
        <div className="kpi-item">
          <span className="kpi-label">STEP SHA-256</span>
          <span className="kpi-value mono">
            {data ? data.step_sha256.slice(0, 12) : "--"}
          </span>
        </div>
      </section>

      {error ? (
        <div className="status-banner" role="alert">
          {error}
        </div>
      ) : null}

      <footer className="hud hud-bottom-left mono">
        <span>OCCT {data?.occt_version ?? "--"}</span>
        <span>|</span>
        <span>
          V={inv?.referenced_vertex_count ?? "--"} T={inv?.tri_count ?? "--"} E=
          {inv?.unique_edge_count ?? "--"}
        </span>
        <span>|</span>
        <span>{data ? `${data.worker_wall_ms.toFixed(1)} ms` : "--"}</span>
        <span>|</span>
        <span>Rev #{data?.revision_id ?? "--"}</span>
      </footer>
    </main>
  );
}
