import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { ParsedVbm1 } from "./vbm1Parser";

/**
 * Imperative Three.js WebGL2 viewport (`Tech CAD` baseline mode).
 * Keeps React reconciler completely out of the 60fps render loop.
 */
export class ViewportController {
  private readonly container: HTMLElement;
  private readonly renderer: THREE.WebGLRenderer;
  private readonly scene: THREE.Scene;
  private readonly camera: THREE.PerspectiveCamera;
  private readonly controls: OrbitControls;
  private readonly resizeObserver: ResizeObserver;
  private wingGroup: THREE.Group | null = null;
  private rafId: number | null = null;
  private disposed = false;

  constructor(container: HTMLElement) {
    this.container = container;
    this.scene = new THREE.Scene();
    this.scene.background = new THREE.Color("#101319");

    const width = Math.max(container.clientWidth, 1);
    const height = Math.max(container.clientHeight, 1);

    this.camera = new THREE.PerspectiveCamera(40, width / height, 0.01, 50);
    // Engineering Z-up coordinate system (X=chord aft, Y=span right, Z=up)
    this.camera.up.set(0, 0, 1);
    this.camera.position.set(1.85, -1.95, 1.05);

    this.renderer = new THREE.WebGLRenderer({
      antialias: true,
      alpha: false,
      powerPreference: "high-performance",
    });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    this.renderer.setSize(width, height, false);
    this.renderer.domElement.className = "viewport-canvas";
    container.appendChild(this.renderer.domElement);

    this.controls = new OrbitControls(this.camera, this.renderer.domElement);
    this.controls.enableDamping = true;
    this.controls.dampingFactor = 0.08;
    this.controls.target.set(0.14, 0, 0.02);
    this.controls.update();

    // Neutral studio-CAD lighting rig
    const hemi = new THREE.HemisphereLight(0xdce8fa, 0x1e2636, 1.15);
    hemi.position.set(0, 0, 5);
    this.scene.add(hemi);

    const key = new THREE.DirectionalLight(0xffffff, 1.3);
    key.position.set(2.5, -3.0, 4.0);
    this.scene.add(key);

    const rim = new THREE.DirectionalLight(0x60a5fa, 0.65);
    rim.position.set(-2.5, 3.0, 1.5);
    this.scene.add(rim);

    // Z-up ground grid (rotated from Three.js XZ grid)
    const grid = new THREE.GridHelper(3.6, 18, 0x334155, 0x1e293b);
    grid.rotation.x = Math.PI / 2;
    grid.position.set(0.14, 0, -0.14);
    this.scene.add(grid);

    const axes = new THREE.AxesHelper(0.35);
    axes.position.set(-0.25, -0.25, -0.135);
    this.scene.add(axes);

    this.resizeObserver = new ResizeObserver(() => this.handleResize());
    this.resizeObserver.observe(container);

    this.startLoop();
  }

  public setWingMesh(parsed: ParsedVbm1): void {
    this.clearWing();

    const group = new THREE.Group();
    const surfaceMat = new THREE.MeshStandardMaterial({
      color: 0x7a8ca8,
      metalness: 0.18,
      roughness: 0.42,
      polygonOffset: true,
      polygonOffsetFactor: 1,
      polygonOffsetUnits: 1,
    });
    const mesh = new THREE.Mesh(parsed.surfaceGeometry, surfaceMat);
    group.add(mesh);

    const lineMat = new THREE.LineBasicMaterial({
      color: 0xe8ecf4,
      transparent: true,
      opacity: 0.85,
    });
    const lines = new THREE.LineSegments(parsed.sharpEdgesGeometry, lineMat);
    group.add(lines);

    this.scene.add(group);
    this.wingGroup = group;

    // Frame object cleanly without jarring reset if already placed
    const box = new THREE.Box3().setFromObject(group);
    if (!box.isEmpty()) {
      const center = new THREE.Vector3();
      box.getCenter(center);
      this.controls.target.copy(center);
      this.controls.update();
    }
  }

  private clearWing(): void {
    if (!this.wingGroup) return;
    this.wingGroup.traverse((obj) => {
      if (obj instanceof THREE.Mesh || obj instanceof THREE.LineSegments) {
        obj.geometry.dispose();
        const mat = obj.material;
        if (Array.isArray(mat)) {
          mat.forEach((m) => m.dispose());
        } else {
          mat.dispose();
        }
      }
    });
    this.scene.remove(this.wingGroup);
    this.wingGroup = null;
  }

  private handleResize(): void {
    if (this.disposed) return;
    const width = Math.max(this.container.clientWidth, 1);
    const height = Math.max(this.container.clientHeight, 1);
    this.camera.aspect = width / height;
    this.camera.updateProjectionMatrix();
    this.renderer.setSize(width, height, false);
  }

  private startLoop(): void {
    const tick = () => {
      if (this.disposed) return;
      this.controls.update();
      this.renderer.render(this.scene, this.camera);
      this.rafId = window.requestAnimationFrame(tick);
    };
    this.rafId = window.requestAnimationFrame(tick);
  }

  public dispose(): void {
    this.disposed = true;
    if (this.rafId !== null) {
      window.cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
    this.resizeObserver.disconnect();
    this.clearWing();
    this.controls.dispose();
    this.renderer.dispose();
    if (this.renderer.domElement.parentNode === this.container) {
      this.container.removeChild(this.renderer.domElement);
    }
  }
}
