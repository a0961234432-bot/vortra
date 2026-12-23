import { create } from "zustand";
import { parseVbm1, ParsedVbm1 } from "../engine/vbm1Parser";

export interface MeshInvariantReport {
  vertex_count: number;
  referenced_vertex_count: number;
  tri_count: number;
  sharp_edge_count: number;
  unique_edge_count: number;
  boundary_edges: number;
  non_manifold_edges: number;
  duplicate_directed_edges: number;
  degenerate_tris: number;
  out_of_range_indices: number;
  nan_or_inf_count: number;
  euler_characteristic: number;
  genus: number | null;
  watertight: boolean;
}

export interface SmokeWingResponse {
  revision_id: number;
  spec: {
    name: string;
    span_m: number;
    root_chord_m: number;
    tip_chord_m: number;
    sweep_m: number;
    dihedral_deg: number;
    twist_deg: number;
    thickness_ratio: number;
  };
  guardrail: string;
  warnings: string[];
  fillet_state: string;
  occt_version: string;
  step_sha256: string;
  step_size_bytes: number;
  has_b_spline_surface: boolean;
  vbm1_size_bytes: number;
  area_m2: number;
  volume_m3: number;
  planform_area_m2: number;
  aspect_ratio: number;
  solid_valid: boolean;
  mesh_invariants: MeshInvariantReport;
  worker_wall_ms: number;
}

interface SmokeStore {
  loading: boolean;
  error: string | null;
  data: SmokeWingResponse | null;
  mesh: ParsedVbm1 | null;
  rebuildDefault: () => Promise<void>;
}

export const useSmokeStore = create<SmokeStore>((set) => ({
  loading: false,
  error: null,
  data: null,
  mesh: null,
  rebuildDefault: async () => {
    set({ loading: true, error: null });
    try {
      const resp = await fetch("/api/v0/smoke/wing/default");
      if (!resp.ok) {
        const text = await resp.text();
        throw new Error(`HTTP ${resp.status}: ${text}`);
      }
      const data = (await resp.json()) as SmokeWingResponse;
      const meshResp = await fetch(`/api/v0/smoke/mesh/${encodeURIComponent(data.step_sha256)}`);
      if (!meshResp.ok) {
        throw new Error(`Mesh fetch failed: HTTP ${meshResp.status}`);
      }
      const buf = await meshResp.arrayBuffer();
      const mesh = parseVbm1(buf);
      set({ loading: false, data, mesh, error: null });
    } catch (err) {
      set({
        loading: false,
        error: err instanceof Error ? err.message : String(err),
      });
    }
  },
}));
