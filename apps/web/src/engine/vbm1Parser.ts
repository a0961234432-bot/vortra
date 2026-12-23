import * as THREE from "three";

export interface ParsedVbm1 {
  vertexCount: number;
  triCount: number;
  sharpEdgeCount: number;
  surfaceGeometry: THREE.BufferGeometry;
  sharpEdgesGeometry: THREE.BufferGeometry;
}

const VBM1_MAGIC = 0x314d4256; // "VBM1" little-endian
const HEADER_BYTES = 20;

export function parseVbm1(buffer: ArrayBuffer): ParsedVbm1 {
  if (buffer.byteLength < HEADER_BYTES) {
    throw new Error(`VBM1 buffer too short (${buffer.byteLength} bytes)`);
  }
  const view = new DataView(buffer);
  const magic = view.getUint32(0, true);
  if (magic !== VBM1_MAGIC) {
    throw new Error(`Invalid VBM1 magic: 0x${magic.toString(16)}`);
  }
  const version = view.getUint32(4, true);
  if (version !== 1) {
    throw new Error(`Unsupported VBM1 version: ${version}`);
  }

  const vertexCount = view.getUint32(8, true);
  const triCount = view.getUint32(12, true);
  const sharpEdgeCount = view.getUint32(16, true);

  const posOffset = HEADER_BYTES;
  const posLen = vertexCount * 3;
  const normOffset = posOffset + posLen * 4;
  const idxOffset = normOffset + posLen * 4;
  const idxLen = triCount * 3;
  const edgeOffset = idxOffset + idxLen * 4;
  const edgeLen = sharpEdgeCount * 2;
  const expectedBytes = edgeOffset + edgeLen * 4;

  if (buffer.byteLength !== expectedBytes) {
    throw new Error(
      `VBM1 size mismatch: expected ${expectedBytes} bytes, got ${buffer.byteLength}`,
    );
  }

  const positions = new Float32Array(buffer.slice(posOffset, normOffset));
  const normals = new Float32Array(buffer.slice(normOffset, idxOffset));
  const indices = new Uint32Array(buffer.slice(idxOffset, edgeOffset));
  const sharpEdges = new Uint32Array(buffer.slice(edgeOffset, expectedBytes));

  const surfaceGeometry = new THREE.BufferGeometry();
  surfaceGeometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  surfaceGeometry.setAttribute("normal", new THREE.BufferAttribute(normals, 3));
  surfaceGeometry.setIndex(new THREE.BufferAttribute(indices, 1));
  surfaceGeometry.computeBoundingSphere();

  const edgePositions = new Float32Array(sharpEdgeCount * 6);
  for (let i = 0; i < sharpEdgeCount; i++) {
    const a = sharpEdges[i * 2] * 3;
    const b = sharpEdges[i * 2 + 1] * 3;
    const o = i * 6;
    edgePositions[o] = positions[a];
    edgePositions[o + 1] = positions[a + 1];
    edgePositions[o + 2] = positions[a + 2];
    edgePositions[o + 3] = positions[b];
    edgePositions[o + 4] = positions[b + 1];
    edgePositions[o + 5] = positions[b + 2];
  }

  const sharpEdgesGeometry = new THREE.BufferGeometry();
  sharpEdgesGeometry.setAttribute("position", new THREE.BufferAttribute(edgePositions, 3));
  sharpEdgesGeometry.computeBoundingSphere();

  return {
    vertexCount,
    triCount,
    sharpEdgeCount,
    surfaceGeometry,
    sharpEdgesGeometry,
  };
}
