# DESIGN.md — Vortra (v3.8)

> **定位與規範**：本文件與選配視覺參考原型 `vortra_workbench_prototype.html`（v3.8）共同定義 **Vortra** 的前端視覺系統與 3D 互動設計契約（Phase 1 本地 Web 應用 → Phase 2 共享核心＋Tauri 桌面薄殼）。全案採用去識別化公開範例機型 **Aero-200 Trainer**。

## 1. Visual Direction & Surface Mode

- **Surface Mode**：`Operate`（工程級固定翼 CAE 工作台：精準、低噪、高對比、以 3D 機體為主角）。
- **Aesthetic Anchor / Theme Override**：**Cool Blue-Slate Industrial + Studio Calm**（Refinement：`quieter + distill + polish`，延續深藍灰 `#101319` + 單一鈷藍強調色 `#3B82F6`，對齊已簽核之 16:9 `Design` 極簡態 Visual North Star）。
- **Default Theme & Density**：`data-theme="dark"`、`data-density="compact"`、`data-mode="design"`。
- **Atmosphere Scales（1–10）**：`Density 4`（`Design` 態）/ `7`（`Analyze` 態）/ `5`（`Bench` 態）、`Variance 3`（精密工具對齊，無花俏不對稱）、`Motion 3`（`150ms ease-out` 克制微互動）。
- **Design POV**：以「Simple to start, deep when you need it」為核心原則——預設 `Design` 態將 **≥75% 畫面留給全出血 3D 畫布**，透過輕毛玻璃浮動 HUD（`blur(14px)` + `1px` 冷灰細框、零重陰影）與三態漸進揭露（`Design` / `Analyze` / `Bench`），讓設計師在低噪建模與高密度工程分析之間無縫切換。
- **功能防火牆（Non-Goals）**：明確排除 3D 列印切件與卡榫檢查、塗裝貼花（Livery）、內建 3D 飛行模擬／閉迴路 HIL、閉源雲端機庫與連網授權檢查。

## 2. Semantic Color Tokens (14 Canonical Variables)

所有元件嚴格使用下列 14 個語意變數（禁止硬編碼 Hex 或混用冷／暖灰溫，禁止純黑 `#000000` 暗色畫布）：

```css
:root, [data-theme="dark"] {
  --bg-canvas: #101319;
  --bg-surface: rgba(19, 23, 31, 0.78);
  --bg-elevated: rgba(30, 36, 48, 0.90);
  --text-primary: #E8ECF4;
  --text-secondary: #A0AAB8;
  --text-muted: #6E7A8C;
  --border-subtle: rgba(148, 163, 184, 0.14);
  --border-strong: rgba(148, 163, 184, 0.30);
  --accent-primary: #3B82F6;
  --accent-contrast: #FFFFFF;
  --status-ok: #22C55E;
  --status-warn: #F59E0B;
  --status-danger: #EF4444;
  --status-info: #38BDF8;
}

[data-theme="light"] {
  --bg-canvas: #F4F6F9;
  --bg-surface: rgba(255, 255, 255, 0.88);
  --bg-elevated: #FFFFFF;
  --text-primary: #0F172A;
  --text-secondary: #475569;
  --text-muted: #64748B;
  --border-subtle: rgba(15, 23, 42, 0.12);
  --border-strong: rgba(15, 23, 42, 0.26);
  --accent-primary: #2563EB;
  --accent-contrast: #FFFFFF;
  --status-ok: #15803D;
  --status-warn: #B45309;
  --status-danger: #B91C1C;
  --status-info: #0369A1;
}

@media print {
  :root, [data-theme="dark"], [data-theme="light"] {
    --bg-canvas: #FFFFFF;
    --bg-surface: #FFFFFF;
    --bg-elevated: #F8FAFC;
    --text-primary: #0F172A;
    --text-secondary: #334155;
    --text-muted: #64748B;
    --border-subtle: #CBD5E1;
    --border-strong: #64748B;
    --accent-primary: #1D4ED8;
    --accent-contrast: #FFFFFF;
    --status-ok: #15803D;
    --status-warn: #B45309;
    --status-danger: #B91C1C;
    --status-info: #0369A1;
  }
}
```

- **標準工程熱圖色階**：`#1D4ED8 → #38BDF8 → #22C55E → #F59E0B → #EF4444`。

## 3. Typography & ZH-TW Rules

- **Sans Stack**：`"Inter", "Segoe UI", -apple-system, BlinkMacSystemFont, "PingFang TC", "Noto Sans TC", "Microsoft JhengHei", sans-serif`（Windows 優先 `Segoe UI` 再回退 `Microsoft JhengHei`）。
- **Mono Stack**：`"JetBrains Mono", "Cascadia Code", Consolas, "SFMono-Regular", Menlo, monospace`。
- **Scale & Weights**：中文嚴格鎖定原生 `400` / `700` 字重（避開 Windows `Microsoft JhengHei` 在 `500/600` 失效問題）；正文 `line-height: 1.5–1.6`、標題 `1.25`；中文絕不加 `tracking-wider` 以上字距；所有數值、遙測、KPI 與表格一律套用 `font-variant-numeric: tabular-nums`。

## 4. Layout, Grid & Progressive Disclosure (`Design` / `Analyze` / `Bench`)

- **Base Step**：`4px`（`compact` 工作台）/ `8px`（`editorial` 報告預覽）。
- **三態漸進揭露矩陣（根節點 `data-mode="design|analyze|bench"` 控制）**：

| 區域 | `Design`（預設啟動，≥75% 3D 畫布） | `Analyze`（工程分析態） | `Bench`（舵面除錯態） |
| :--- | :--- | :--- | :--- |
| **左上區** | 單行 `Vortra · FILE / Undo / Redo / Tech CAD ↔ PBR` | 展開完整 3D 工具列（拉取／反查／剖面／翼肋／流線／三視圖） | 單行指令條 + `FRD` 座標提示 |
| **頂部中區** | 三態模式膠囊 + **1 顆 Gate 摘要膠囊**（點擊展開 6 KPI） | 三態模式膠囊 + **6 顆 KPI 條** + 越界／Fillet 徽章 | 三態模式膠囊 + 唯讀求解狀態徽章 |
| **右上與右側** | 僅留極簡 **ViewCube**（收起遙測、色階與右側抽屜） | ViewCube + 即時遙測卡 + 熱圖色階 + 右側分析抽屜 | 僅留極簡 ViewCube |
| **底部區** | 單行 **Body Pills**（Hover 高亮 3D；點選展開屬性＋Per-Component Aero） | 雙層 Dock（SIM 列 + `Thick-Panel Solve` + Body Pills） | 底部 **Mode 2 雙虛擬搖桿 Test Bench 控台** |

- **窄視口斷點（`<=980px`）**：所有包含 `<pre>` 或寬表格的 Grid 軌道強制使用 `minmax(0, 1fr)` + `min-width: 0`；頂部中區與底部 Dock 自動縮減內距並允許橫向捲動，嚴禁重疊裁切。
- **`FILE` 選單構型預留**：內含 **Starter Archetypes `[Phase 2+ Preview]`**（`Conventional [Active]` / `Glider` / `Twin-Boom` / `Flying Wing (BWB)`，不含 VTOL；未實作構型須回傳 `NotImplementedError`）。

## 5. Elevation, Borders & Dual-Mode 3D Rendering

- **Border Grammar**：統一 `1px solid var(--border-subtle)`，互動焦點或活躍狀態升級為 `1px solid var(--border-strong)` 或 `var(--accent-primary)`；HUD 圓角上限 `6px`（膠囊按鈕 `4px`）。
- **Shadow Policy**：毛玻璃 HUD 採 `backdrop-filter: blur(14px)` + 極低噪 `0 4px 16px rgba(0, 0, 0, 0.28)`；嚴禁 `shadow-xl` 或霓虹光暈，嚴禁卡片套卡片。
- **雙模 3D 渲染管線（WebGL2 基線，WebGPU 可選）**：
  - **模式 A：`Tech CAD`（預設建模與分析）**：冷灰藍均勻著色 + `1px` 特徵邊線（`EdgesGeometry`）+ 細格線，將注意力留給幾何與 $C_p$／應力熱圖。
  - **模式 B：`Studio PBR`（展示與去背截圖）**：三點棚燈 + 接觸投影 + SSAO + 程序化航太材質（3K CFRP、6061-T6 Al、Balsa-Glass、LW-PLA），並提供 **3 組一鍵棚燈預設**：`Soft Studio`（柔和棚燈）、`Rim Dramatic`（高反差輪廓光）、`Daylight Hangar`（冷白機庫天光）。

## 6. Core Components, Direct Handles, Per-Component Aero & Test Bench

1. **Viewport Direct Handle 與雙層越界護欄 `[Phase 1B]`**：
   - 開放 **翼展（`wing.span_m`）、上反角（`wing.dihedral_deg`）、小翼傾角（`winglet.cant_deg`）** 三組 Handle。
   - **專注拖曳與軸向導引**：Hover 時於 3D 畫布繪製虛線軸向導軌／角度弧線；拖曳啟動時於 `#stage` 掛載 `.is-dragging-handle`，將非相關 HUD 淡化至 `opacity: 0.25`（`pointer-events: none`）；支援 `Shift` 精細步進（`0.01 m` / `0.5°`）與雙擊 Handle 鍵盤直接輸入。
   - **雙層越界護欄（Zero Silent Clamp）**：奇異點（`span <= 0`、`chord <= 0`、自交）回傳 `SINGULARITY_REJECTED` 並保留最後合法 `revision_id`；常規包線外數值（如 `dihedral > 15°`、`AR > 25`、`cant > 90°`）**一律原值寫入 `float64` SSOT**，數值泡泡轉琥珀框標 `OOB` 並掛載頂部 `OUT_OF_ENVELOPE_WARN`。
   - **雙管線與 Fillet 降級**：Drag-Time 60fps 預覽（`[Fast Est.]`）→ Mouse-Up 非同步帶單調遞增 `revision_id` 觸發 OpenCASCADE B-Rep 重建（`Job Cancel` 丟棄過期回應）；翼身導圓狀態機 `SKIPPED_DRAGGING → PENDING → APPLIED | FALLBACK_SHARP_JUNCTION`，失敗降級無導圓水密銳邊並亮黃燈寫入 `AuditWarning`。
2. **Per-Component Aero 浮動卡片 `[Phase 1B]`**：
   - Hover 底部 Body Pill 時 3D 對應構件同步高亮；點擊展開卡片含 **設定覆寫區**（翼型、`include_in_aero`、`transition_mode`，標註 `Inherited` / `Overridden` 與一鍵 `Reset`）與 **唯讀貢獻區**（$C_L$ 佔比、$C_{D,i}$ / $C_{D,0}$、局部 $Re_{\text{MAC}}$；$< 5 \times 10^5$ 亮黃燈）。
3. **Test Bench Mode 2 雙虛擬搖桿控台 `[Phase 2]`**：
   - 採 **Mode 2 雙軸 2D Pad**（左：油門 $Y$ 保持位置／方向舵 $X$ 自動回中；右：升降舵 $Y$／副翼 $X$ 均自動回中）搭配 `ARM` 安全開關、精簡 `tabular-nums` 讀數與一鍵歸零。
   - 強制標註「**運動學／準穩態除錯疊層（非閉迴路飛控／HIL）**」，嚴守 **FRD 右手座標系**（$+X$ 前、$+Y$ 右、$+Z$ 下），且操作搖桿**絕不覆寫或清除**頂部 `[Panel Verified]` 求解徽章。
4. **物理視覺化誠實邊界與匯出管線**：
   - 未求解前禁止渲染假 $C_p$ 或假 `von Mises` 雲圖；`MODAL` `[Phase 3]` 嚴禁以低頻機翼一階彎曲模態設定 ArduPlane `INS_HNTCH_FREQ`（須由推進轉速估算並明示飛測 FFT 校準）。
   - 匯出管線：`STEP`/`STL`/`.dat`/ArduPlane `.param` `[Phase 1]`、白底正交工程三視圖 PNG/SVG `[Phase 1]`、Alpha 透明去背 3D PNG `[Phase 1]`、300-DPI 學術圖表與證據包 `[Phase 1]`、2D `DXF` 翼肋展開 `[Phase 3]`。
5. **必要互動狀態**：所有按鈕、輸入框、搖桿與抽屜須完整支援 `default` / `hover` / `focus-visible` / `active` / `disabled` / `empty` / `loading` / `error`，狀態徽章必配文字或幾何符號（絕不純靠顏色區分）。

## 7. Motion & Accessibility Floor

- **Micro-interactions**：面板收放、HUD 淡化與按鈕回饋統一 `150ms ease-out`；遵守 `@media (prefers-reduced-motion: reduce)` 關閉過渡動畫與 3D 流線粒子。
- **A11y & 鍵盤**：所有互動元素具備可見 `focus-visible` 鈷藍外框；全域 `Ctrl+Z` / `Ctrl+Y` 於焦點在 `INPUT`/`TEXTAREA`/`SELECT` 時自動讓位；互動 SVG 須採 `role="group"` + 子節點 `role="button"`；前後端狀態所有權分離（前端 `Zustand` 維護 Session-local Undo/Redo，顯式鎖定才寫入後端 Immutable DB）。

## 8. Anti-Patterns (Project-Specific Do-Nots)

- 禁止使用 Emoji 充當 UI 按鈕圖示（一律使用單色幾何符號或乾淨 inline SVG）。
- 禁止在元件中硬編碼 Hex 色碼、使用純黑 `#000000` 畫布或混用暖灰色階。
- 禁止在滑桿或搖桿的 `input`/`pointermove` 事件內重寫父層 `innerHTML`（避免中斷 Pointer Capture 與 History 提交）。
- 禁止未經 `escapeHtml()` 直接將動態檔名或使用者輸入寫入 `innerHTML`；禁止在 `requestAnimationFrame` 迴圈內無條件重設 `canvas.width`/`canvas.height`。
- 實作技術堆疊已定案採 `React + TypeScript + Vite + Zustand + 原生模組化 Three.js + 原生 SVG / ECharts`；避免在元件層硬綁 React reconciler 至 60fps `pointermove` 3D 拖曳路徑。

## 9. Page & Surface Overrides

- **主工作台（`data-mode="design|analyze|bench"`）**：`data-density="compact"`、`data-theme="dark"`，全螢幕 `100vw × 100vh` 不可捲動畫布。
- **白底論文預覽與工程三視圖 Modal / `@media print`**：自動切換至白底高對比列印色票（Section 2 `@media print` 全組 14 變數重置），並對寬 SVG 套用 `min-width: 0` 防止 A4 裁切。
- **副螢幕獨立分析視窗 `[Phase 2 Tauri]`**：與右側抽屜共用 `data-role` 元件渲染邏輯（禁止重複全域 `id`）；若採 Win11 透明毛玻璃殼層，必配 `html, body { background: transparent; }` 與 Rust 注入之 `data-vibrancy="acrylic|mica|solid"` 降級屬性。
