use std::collections::{HashMap, HashSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

pub const VBM1_MAGIC: &[u8; 4] = b"VBM1";
pub const VBM1_VERSION: u32 = 1;
pub const VBM1_HEADER_BYTES: usize = 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Vbm1Mesh {
    pub vertex_count: u32,
    pub tri_count: u32,
    pub sharp_edge_count: u32,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<[u32; 3]>,
    pub sharp_edges: Vec<[u32; 2]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export)]
pub struct MeshInvariantReport {
    pub vertex_count: u32,
    pub referenced_vertex_count: u32,
    pub tri_count: u32,
    pub sharp_edge_count: u32,
    pub unique_edge_count: u32,
    pub boundary_edges: u32,
    pub non_manifold_edges: u32,
    pub duplicate_directed_edges: u32,
    pub degenerate_tris: u32,
    pub out_of_range_indices: u32,
    pub nan_or_inf_count: u32,
    pub euler_characteristic: i64,
    pub genus: Option<i64>,
    pub watertight: bool,
}

#[derive(Debug, Error)]
pub enum MeshParseError {
    #[error("VBM1 buffer too short: expected at least {expected} bytes, got {actual}")]
    TooShort { expected: usize, actual: usize },
    #[error("Invalid VBM1 magic bytes")]
    BadMagic,
    #[error("Unsupported VBM1 version: {0}")]
    UnsupportedVersion(u32),
    #[error("VBM1 buffer size mismatch: expected {expected} bytes, got {actual}")]
    SizeMismatch { expected: usize, actual: usize },
    #[error("VBM1 count overflow")]
    CountOverflow,
}

fn read_u32_le(bytes: &[u8], offset: &mut usize) -> u32 {
    let val = u32::from_le_bytes([
        bytes[*offset],
        bytes[*offset + 1],
        bytes[*offset + 2],
        bytes[*offset + 3],
    ]);
    *offset += 4;
    val
}

fn read_f32_le(bytes: &[u8], offset: &mut usize) -> f32 {
    let val = f32::from_le_bytes([
        bytes[*offset],
        bytes[*offset + 1],
        bytes[*offset + 2],
        bytes[*offset + 3],
    ]);
    *offset += 4;
    val
}

impl Vbm1Mesh {
    /// Parse a little-endian indexed binary mesh (`VBM1`).
    pub fn parse(bytes: &[u8]) -> Result<Self, MeshParseError> {
        if bytes.len() < VBM1_HEADER_BYTES {
            return Err(MeshParseError::TooShort {
                expected: VBM1_HEADER_BYTES,
                actual: bytes.len(),
            });
        }
        if &bytes[0..4] != VBM1_MAGIC {
            return Err(MeshParseError::BadMagic);
        }

        let mut offset = 4usize;
        let version = read_u32_le(bytes, &mut offset);
        if version != VBM1_VERSION {
            return Err(MeshParseError::UnsupportedVersion(version));
        }

        let vertex_count = read_u32_le(bytes, &mut offset);
        let tri_count = read_u32_le(bytes, &mut offset);
        let sharp_edge_count = read_u32_le(bytes, &mut offset);

        let pos_bytes = (vertex_count as usize)
            .checked_mul(12)
            .ok_or(MeshParseError::CountOverflow)?;
        let norm_bytes = pos_bytes;
        let idx_bytes = (tri_count as usize)
            .checked_mul(12)
            .ok_or(MeshParseError::CountOverflow)?;
        let edge_bytes = (sharp_edge_count as usize)
            .checked_mul(8)
            .ok_or(MeshParseError::CountOverflow)?;

        let expected = VBM1_HEADER_BYTES
            .checked_add(pos_bytes)
            .and_then(|v| v.checked_add(norm_bytes))
            .and_then(|v| v.checked_add(idx_bytes))
            .and_then(|v| v.checked_add(edge_bytes))
            .ok_or(MeshParseError::CountOverflow)?;

        if bytes.len() != expected {
            return Err(MeshParseError::SizeMismatch {
                expected,
                actual: bytes.len(),
            });
        }

        let mut positions = Vec::with_capacity(vertex_count as usize);
        for _ in 0..vertex_count {
            positions.push([
                read_f32_le(bytes, &mut offset),
                read_f32_le(bytes, &mut offset),
                read_f32_le(bytes, &mut offset),
            ]);
        }

        let mut normals = Vec::with_capacity(vertex_count as usize);
        for _ in 0..vertex_count {
            normals.push([
                read_f32_le(bytes, &mut offset),
                read_f32_le(bytes, &mut offset),
                read_f32_le(bytes, &mut offset),
            ]);
        }

        let mut indices = Vec::with_capacity(tri_count as usize);
        for _ in 0..tri_count {
            indices.push([
                read_u32_le(bytes, &mut offset),
                read_u32_le(bytes, &mut offset),
                read_u32_le(bytes, &mut offset),
            ]);
        }

        let mut sharp_edges = Vec::with_capacity(sharp_edge_count as usize);
        for _ in 0..sharp_edge_count {
            sharp_edges.push([
                read_u32_le(bytes, &mut offset),
                read_u32_le(bytes, &mut offset),
            ]);
        }

        Ok(Self {
            vertex_count,
            tri_count,
            sharp_edge_count,
            positions,
            normals,
            indices,
            sharp_edges,
        })
    }

    /// Encode this mesh back to little-endian `VBM1` bytes (useful for tests & round-trips).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(
            VBM1_HEADER_BYTES
                + self.positions.len() * 12
                + self.normals.len() * 12
                + self.indices.len() * 12
                + self.sharp_edges.len() * 8,
        );
        out.extend_from_slice(VBM1_MAGIC);
        out.extend_from_slice(&VBM1_VERSION.to_le_bytes());
        out.extend_from_slice(&self.vertex_count.to_le_bytes());
        out.extend_from_slice(&self.tri_count.to_le_bytes());
        out.extend_from_slice(&self.sharp_edge_count.to_le_bytes());
        for p in &self.positions {
            for c in p {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
        for n in &self.normals {
            for c in n {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
        for tri in &self.indices {
            for i in tri {
                out.extend_from_slice(&i.to_le_bytes());
            }
        }
        for edge in &self.sharp_edges {
            for i in edge {
                out.extend_from_slice(&i.to_le_bytes());
            }
        }
        out
    }
}

/// Exact integer half-edge `MeshInvariants` verifier (`O(T)` zero-tolerance check).
pub fn verify_vbm1(mesh: &Vbm1Mesh) -> MeshInvariantReport {
    let mut nan_or_inf_count = 0u32;
    for p in &mesh.positions {
        for &c in p {
            if !c.is_finite() {
                nan_or_inf_count = nan_or_inf_count.saturating_add(1);
            }
        }
    }
    for n in &mesh.normals {
        for &c in n {
            if !c.is_finite() {
                nan_or_inf_count = nan_or_inf_count.saturating_add(1);
            }
        }
    }

    let mut out_of_range_indices = 0u32;
    let mut degenerate_tris = 0u32;
    let mut referenced_vertices = HashSet::<u32>::with_capacity(mesh.vertex_count as usize);
    let mut undirected_counts = HashMap::<(u32, u32), u32>::with_capacity(mesh.tri_count as usize * 2);
    let mut directed_counts = HashMap::<(u32, u32), u32>::with_capacity(mesh.tri_count as usize * 3);

    for &[a, b, c] in &mesh.indices {
        let mut valid = true;
        for v in [a, b, c] {
            if v >= mesh.vertex_count {
                out_of_range_indices = out_of_range_indices.saturating_add(1);
                valid = false;
            }
        }
        if !valid {
            continue;
        }
        if a == b || b == c || c == a {
            degenerate_tris = degenerate_tris.saturating_add(1);
            continue;
        }

        referenced_vertices.insert(a);
        referenced_vertices.insert(b);
        referenced_vertices.insert(c);

        for (u, v) in [(a, b), (b, c), (c, a)] {
            *directed_counts.entry((u, v)).or_insert(0) += 1;
            let key = if u < v { (u, v) } else { (v, u) };
            *undirected_counts.entry(key).or_insert(0) += 1;
        }
    }

    let mut boundary_edges = 0u32;
    let mut non_manifold_edges = 0u32;
    for &cnt in undirected_counts.values() {
        if cnt == 1 {
            boundary_edges = boundary_edges.saturating_add(1);
        } else if cnt > 2 {
            non_manifold_edges = non_manifold_edges.saturating_add(1);
        }
    }

    let mut duplicate_directed_edges = 0u32;
    for &cnt in directed_counts.values() {
        if cnt > 1 {
            duplicate_directed_edges = duplicate_directed_edges.saturating_add(1);
        }
    }

    let referenced_vertex_count = referenced_vertices.len() as u32;
    let unique_edge_count = undirected_counts.len() as u32;
    let valid_tris = mesh.tri_count.saturating_sub(degenerate_tris);
    let euler_characteristic =
        referenced_vertex_count as i64 - unique_edge_count as i64 + valid_tris as i64;

    let watertight = nan_or_inf_count == 0
        && out_of_range_indices == 0
        && degenerate_tris == 0
        && boundary_edges == 0
        && non_manifold_edges == 0
        && duplicate_directed_edges == 0
        && valid_tris >= 4;

    let genus = if watertight && euler_characteristic <= 2 && (2 - euler_characteristic) % 2 == 0 {
        Some((2 - euler_characteristic) / 2)
    } else {
        None
    };

    MeshInvariantReport {
        vertex_count: mesh.vertex_count,
        referenced_vertex_count,
        tri_count: mesh.tri_count,
        sharp_edge_count: mesh.sharp_edge_count,
        unique_edge_count,
        boundary_edges,
        non_manifold_edges,
        duplicate_directed_edges,
        degenerate_tris,
        out_of_range_indices,
        nan_or_inf_count,
        euler_characteristic,
        genus,
        watertight,
    }
}
