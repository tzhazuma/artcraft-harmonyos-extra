import sc from 'libstencilcraft.so';
import common from '@ohos.app.ability.common';

interface VersionInfo {
  ok: boolean;
  bridge: string;
  version: string;
  upstream_tag: string;
  upstream_commit: string;
  crates: string[];
}

interface ShapeRow {
  kind: string;
  x: number;
  y: number;
  w: number;
  h: number;
  rot: number;
  sides: number;
  inner: number;
  thickness: number;
}

interface Poly {
  closed: boolean;
  count: number;
  points: number[][];
}

interface ShapeOut {
  id: number;
  closed: boolean;
  area_mm2: number;
  bounds: number[] | null;
  polylines: Poly[];
}

interface KerfShape {
  id: number;
  polylines: Poly[];
}

interface KerfOut {
  ok: boolean;
  error: string;
  shape_count: number;
  point_count: number;
  has_export_kerf: boolean;
  shapes: KerfShape[];
}

interface TileRect {
  col: number;
  row: number;
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

interface TileOut {
  ok: boolean;
  error: string;
  cols: number;
  rows: number;
  tile_count: number;
  sheet_count: number;
  sheet_shapes: number[];
  tiles: TileRect[];
  past_board: number;
  warning: string | null;
}

interface BoardOut {
  w: number;
  h: number;
}

interface SceneResp {
  ok: boolean;
  error: string;
  valid: boolean;
  board: BoardOut;
  kerf_mm: number;
  join: string;
  miter_limit: number;
  shape_count: number;
  shapes: ShapeOut[];
  kerf: KerfOut;
  tile: TileOut;
  bounds: number[] | null;
  svg?: string;
  svg_bytes?: number;
  saved_path?: string;
  save_error?: string;
}

interface TileIn {
  sheet_w: number;
  sheet_h: number;
  overlap_mm: number;
  marks: boolean;
  scope: string;
}

interface SceneReq {
  board_w: number;
  board_h: number;
  shapes: ShapeRow[];
  kerf_mm: number;
  join: string;
  miter_limit: number;
  tile: TileIn;
  path?: string;
}

@Entry
@Component
struct Index {
  @State versionLine: string = '';
  @State status: string = 'ready';
  @State valid: boolean = true;
  @State errText: string = '';
  @State boardW: number = 200;
  @State boardH: number = 150;
  @State kerfMm: number = 0.4;
  @State join: string = 'round';
  @State miterLimit: number = 4;
  @State sheetW: number = 100;
  @State sheetH: number = 150;
  @State overlap: number = 5;
  @State marks: boolean = true;
  @State scope: string = 'page';
  @State showKerf: boolean = true;
  @State showTiles: boolean = true;
  @State shapes: ShapeRow[] = [];
  @State sel: number = 0;
  @State polyShapes: ShapeOut[] = [];
  @State kerfShapes: KerfShape[] = [];
  @State tiles: TileRect[] = [];
  @State kerfInfo: string = '';
  @State tileInfo: string = '';
  @State svgInfo: string = '';
  @State svgPreview: string = '';

  private filesDir: string = '';
  private canvasReady: boolean = false;
  private settings: RenderingContextSettings = new RenderingContextSettings(true);
  private ctx: CanvasRenderingContext2D = new CanvasRenderingContext2D(this.settings);

  aboutToAppear(): void {
    try {
      const c2 = getContext(this) as common.UIAbilityContext;
      this.filesDir = c2.filesDir;
    } catch (e) {
      this.filesDir = '';
    }
    try {
      const v = JSON.parse(sc.version()) as VersionInfo;
      this.versionLine = `${v.bridge} ${v.version} · upstream ${v.upstream_tag} @ ${v.upstream_commit.substring(0, 10)} (${v.crates.join(', ')})`;
    } catch (e) {
      this.versionLine = 'version query failed';
    }
    this.resetDemo();
  }

  private row(kind: string, x: number, y: number, w: number, h: number, rot: number, sides: number, inner: number, thickness: number): ShapeRow {
    const r: ShapeRow = { kind: kind, x: x, y: y, w: w, h: h, rot: rot, sides: sides, inner: inner, thickness: thickness };
    return r;
  }

  private resetDemo(): void {
    this.boardW = 200;
    this.boardH = 150;
    this.kerfMm = 0.4;
    this.shapes = [
      this.row('ring', 60, 60, 56, 56, 0, 6, 0.45, 9),
      this.row('star', 142, 56, 44, 44, 8, 5, 0.45, 6),
      this.row('rect', 62, 118, 54, 28, -8, 4, 0.5, 6),
      this.row('polygon', 142, 118, 40, 40, 15, 6, 0.5, 6),
    ];
    this.sel = 0;
    this.refresh();
  }

  private tileIn(): TileIn {
    const t: TileIn = { sheet_w: this.sheetW, sheet_h: this.sheetH, overlap_mm: this.overlap, marks: this.marks, scope: this.scope };
    return t;
  }

  private sceneJson(path: string): string {
    const req: SceneReq = {
      board_w: this.boardW,
      board_h: this.boardH,
      shapes: this.shapes,
      kerf_mm: this.kerfMm,
      join: this.join,
      miter_limit: this.miterLimit,
      tile: this.tileIn(),
    };
    if (path.length > 0) {
      req.path = path;
    }
    return JSON.stringify(req);
  }

  private refresh(): void {
    try {
      const r = JSON.parse(sc.scene(this.sceneJson(''))) as SceneResp;
      if (!r.ok) {
        this.status = 'scene error: ' + r.error;
        return;
      }
      this.valid = r.valid;
      this.errText = r.error;
      this.polyShapes = r.shapes;
      this.kerfShapes = r.kerf.shapes;
      this.tiles = r.tile.tiles;
      this.kerfInfo = r.kerf.ok
        ? `kerf offset: ${r.kerf.shape_count} shapes, ${r.kerf.point_count} contours, has_export_kerf=${r.kerf.has_export_kerf}`
        : `kerf offset failed: ${r.kerf.error}`;
      let ti = `tiling: ${r.tile.tile_count} tiles (${r.tile.cols}×${r.tile.rows}), ${r.tile.sheet_count} sheets`;
      if (!r.tile.ok && r.tile.error.length > 0) {
        ti += ` · ${r.tile.error}`;
      }
      if (r.tile.warning !== null && r.tile.warning.length > 0) {
        ti += ` · ${r.tile.warning}`;
      }
      this.tileInfo = ti;
      this.status = r.valid ? `scene valid · ${r.shape_count} shapes · board ${r.board.w}×${r.board.h} mm` : 'document invalid';
      this.draw();
    } catch (e) {
      this.status = 'scene call failed';
    }
  }

  private select(i: number): void {
    this.sel = i;
    this.draw();
  }

  private changeSel(field: string, v: number): void {
    if (this.sel < 0 || this.sel >= this.shapes.length) {
      return;
    }
    const cur = this.shapes[this.sel];
    const nxt = this.row(cur.kind, cur.x, cur.y, cur.w, cur.h, cur.rot, cur.sides, cur.inner, cur.thickness);
    if (field === 'x') {
      nxt.x = v;
    } else if (field === 'y') {
      nxt.y = v;
    } else if (field === 'w') {
      nxt.w = v;
    } else if (field === 'h') {
      nxt.h = v;
    } else if (field === 'rot') {
      nxt.rot = v;
    } else if (field === 'sides') {
      nxt.sides = Math.round(v);
    } else if (field === 'inner') {
      nxt.inner = v;
    } else if (field === 'thickness') {
      nxt.thickness = v;
    }
    const arr: ShapeRow[] = [];
    for (let i = 0; i < this.shapes.length; i++) {
      arr.push(i === this.sel ? nxt : this.shapes[i]);
    }
    this.shapes = arr;
    this.refresh();
  }

  private addShape(kind: string): void {
    const n = this.shapes.length;
    const x = 30 + (n % 4) * 42;
    const y = 35 + Math.floor(n / 4) * 40;
    const s = kind === 'star' ? 40 : (kind === 'ring' ? 46 : 44);
    const arr: ShapeRow[] = [];
    for (let i = 0; i < this.shapes.length; i++) {
      arr.push(this.shapes[i]);
    }
    arr.push(this.row(kind, x, y, s, s, 0, kind === 'star' ? 5 : 6, 0.45, kind === 'ring' ? 8 : 6));
    this.shapes = arr;
    this.sel = arr.length - 1;
    this.refresh();
  }

  private duplicateSel(): void {
    if (this.sel < 0 || this.sel >= this.shapes.length) {
      return;
    }
    const cur = this.shapes[this.sel];
    const arr: ShapeRow[] = [];
    for (let i = 0; i < this.shapes.length; i++) {
      arr.push(this.shapes[i]);
    }
    arr.push(this.row(cur.kind, cur.x + 10, cur.y + 10, cur.w, cur.h, cur.rot, cur.sides, cur.inner, cur.thickness));
    this.shapes = arr;
    this.sel = arr.length - 1;
    this.refresh();
  }

  private removeSel(): void {
    if (this.shapes.length === 0) {
      return;
    }
    const arr: ShapeRow[] = [];
    for (let i = 0; i < this.shapes.length; i++) {
      if (i !== this.sel) {
        arr.push(this.shapes[i]);
      }
    }
    this.shapes = arr;
    if (this.sel >= arr.length) {
      this.sel = arr.length - 1;
    }
    this.refresh();
  }

  private exportSvg(): void {
    try {
      const path = this.filesDir.length > 0 ? this.filesDir + '/stencil.svg' : '';
      const r = JSON.parse(sc.exportSvg(this.sceneJson(path))) as SceneResp;
      if (!r.ok) {
        this.svgInfo = 'export failed: ' + r.error;
        return;
      }
      const bytes = r.svg_bytes !== undefined ? r.svg_bytes : 0;
      const saved = r.saved_path !== undefined ? r.saved_path : '';
      const saveErr = r.save_error !== undefined ? r.save_error : '';
      this.svgInfo = `SVG from upstream flattened kerf geometry: ${bytes} bytes` + (saved.length > 0 ? ` · saved to ${saved}` : '') + (saveErr.length > 0 ? ` · save error: ${saveErr}` : '');
      const svg = r.svg !== undefined ? r.svg : '';
      this.svgPreview = svg.length > 700 ? svg.substring(0, 700) + '\n…' : svg;
    } catch (e) {
      this.svgInfo = 'export threw';
    }
  }

  private strokePoly(points: number[][], closed: boolean, color: string, width: number, ox: number, oy: number, s: number): void {
    if (points.length < 2) {
      return;
    }
    const c = this.ctx;
    c.strokeStyle = color;
    c.lineWidth = width;
    c.beginPath();
    for (let i = 0; i < points.length; i++) {
      const x = ox + points[i][0] * s;
      const y = oy + points[i][1] * s;
      if (i === 0) {
        c.moveTo(x, y);
      } else {
        c.lineTo(x, y);
      }
    }
    if (closed) {
      c.closePath();
    }
    c.stroke();
  }

  private fillPoly(points: number[][], color: string, ox: number, oy: number, s: number): void {
    if (points.length < 3) {
      return;
    }
    const c = this.ctx;
    c.fillStyle = color;
    c.beginPath();
    for (let i = 0; i < points.length; i++) {
      const x = ox + points[i][0] * s;
      const y = oy + points[i][1] * s;
      if (i === 0) {
        c.moveTo(x, y);
      } else {
        c.lineTo(x, y);
      }
    }
    c.closePath();
    c.fill();
  }

  private fit(): number[] {
    const c = this.ctx;
    const cw = c.width;
    const ch = c.height;
    const pad = 8;
    const sx = (cw - pad * 2) / this.boardW;
    const sy = (ch - pad * 2) / this.boardH;
    const s = sx < sy ? sx : sy;
    const ox = (cw - this.boardW * s) / 2;
    const oy = (ch - this.boardH * s) / 2;
    return [s, ox, oy];
  }

  private draw(): void {
    if (!this.canvasReady) {
      return;
    }
    try {
      const c = this.ctx;
      const cw = c.width;
      const ch = c.height;
      c.clearRect(0, 0, cw, ch);
      c.fillStyle = '#e2e8f0';
      c.fillRect(0, 0, cw, ch);
      const f = this.fit();
      const s = f[0];
      const ox = f[1];
      const oy = f[2];
      // artboard
      c.fillStyle = '#ffffff';
      c.fillRect(ox, oy, this.boardW * s, this.boardH * s);
      c.strokeStyle = '#94a3b8';
      c.lineWidth = 1;
      c.strokeRect(ox, oy, this.boardW * s, this.boardH * s);
      // 10 mm grid
      c.strokeStyle = '#eef2f7';
      c.lineWidth = 1;
      for (let gx = 10; gx < this.boardW; gx += 10) {
        c.beginPath();
        c.moveTo(ox + gx * s, oy);
        c.lineTo(ox + gx * s, oy + this.boardH * s);
        c.stroke();
      }
      for (let gy = 10; gy < this.boardH; gy += 10) {
        c.beginPath();
        c.moveTo(ox, oy + gy * s);
        c.lineTo(ox + this.boardW * s, oy + gy * s);
        c.stroke();
      }
      // tiles (upstream layout)
      if (this.showTiles && this.tiles.length > 0) {
        c.strokeStyle = '#0ea5e9';
        c.lineWidth = 1.2;
        c.setLineDash([4, 3]);
        for (let i = 0; i < this.tiles.length; i++) {
          const t = this.tiles[i];
          c.strokeRect(ox + t.x0 * s, oy + t.y0 * s, (t.x1 - t.x0) * s, (t.y1 - t.y0) * s);
        }
        c.setLineDash([]);
      }
      // original shapes from Document::push_shape + path_to_polylines
      for (let i = 0; i < this.polyShapes.length; i++) {
        const sh = this.polyShapes[i];
        const selected = i === this.sel;
        for (let p = 0; p < sh.polylines.length; p++) {
          const pl = sh.polylines[p];
          if (selected) {
            this.fillPoly(pl.points, 'rgba(147,197,253,0.45)', ox, oy, s);
          }
          this.strokePoly(pl.points, pl.closed, selected ? '#1d4ed8' : '#3b82f6', selected ? 2.4 : 1.4, ox, oy, s);
        }
      }
      // kerf-compensated contours from stencilcraft-kerf::apply_with
      if (this.showKerf) {
        for (let i = 0; i < this.kerfShapes.length; i++) {
          const ks = this.kerfShapes[i];
          for (let p = 0; p < ks.polylines.length; p++) {
            this.strokePoly(ks.polylines[p].points, ks.polylines[p].closed, '#dc2626', 1.8, ox, oy, s);
          }
        }
      }
    } catch (e) {
      this.status = 'draw failed';
    }
  }

  private hitAt(px: number, py: number): void {
    const f = this.fit();
    const s = f[0];
    const ox = f[1];
    const oy = f[2];
    const mx = (px - ox) / s;
    const my = (py - oy) / s;
    for (let i = this.polyShapes.length - 1; i >= 0; i--) {
      const b = this.polyShapes[i].bounds;
      if (b !== null && b.length === 4 && mx >= b[0] && mx <= b[2] && my >= b[1] && my <= b[3]) {
        this.sel = i;
        this.draw();
        return;
      }
    }
  }

  private joinBg(name: string): string {
    return this.join === name ? '#e8573f' : '#e2e8f0';
  }

  private joinFg(name: string): string {
    return this.join === name ? '#ffffff' : '#1e293b';
  }

  private scopeBg(name: string): string {
    return this.scope === name ? '#e8573f' : '#e2e8f0';
  }

  private scopeFg(name: string): string {
    return this.scope === name ? '#ffffff' : '#1e293b';
  }

  private kindBg(i: number): string {
    return i === this.sel ? '#dbeafe' : '#ffffff';
  }

  build() {
    Scroll() {
      Column({ space: 8 }) {
        Text('StencilCraft Core').fontSize(26).fontWeight(FontWeight.Bold).width('100%')
        Text('Stencil / cut-prep bench · upstream stencilcraft-geom, -doc, -kerf, -tiling').fontSize(11).fontColor('#475569').width('100%')
        Text(this.versionLine).fontSize(10).fontColor('#555555').width('100%')
        Text(this.status).fontSize(11).fontColor('#0f766e').width('100%')
        if (!this.valid && this.errText.length > 0) {
          Text('Document::validate → ' + this.errText).fontSize(10).fontColor('#b91c1c').width('100%')
        }

        Canvas(this.ctx)
          .width(340)
          .height(255)
          .backgroundColor('#e2e8f0')
          .borderRadius(6)
          .onReady(() => {
            this.canvasReady = true;
            this.draw();
          })
          .onTouch((event: TouchEvent) => {
            if (event.type === TouchType.Down && event.touches.length > 0) {
              this.hitAt(event.touches[0].x, event.touches[0].y);
            }
          })

        Text('blue: document shapes · red: kerf-compensated (stencilcraft-kerf) · dashed: tiles (stencilcraft-tiling)')
          .fontSize(9).fontColor('#64748b').width('100%')

        Row({ space: 4 }) {
          Button('Rect').fontSize(11).height(28).backgroundColor('#3b82f6').onClick(() => { this.addShape('rect'); })
          Button('Circle').fontSize(11).height(28).backgroundColor('#3b82f6').onClick(() => { this.addShape('circle'); })
          Button('Polygon').fontSize(11).height(28).backgroundColor('#3b82f6').onClick(() => { this.addShape('polygon'); })
          Button('Star').fontSize(11).height(28).backgroundColor('#3b82f6').onClick(() => { this.addShape('star'); })
          Button('Ring').fontSize(11).height(28).backgroundColor('#3b82f6').onClick(() => { this.addShape('ring'); })
        }.width('100%')
        Row({ space: 4 }) {
          Button('Duplicate').fontSize(11).height(28).backgroundColor('#6b7280').onClick(() => { this.duplicateSel(); })
          Button('Remove').fontSize(11).height(28).backgroundColor('#ef4444').onClick(() => { this.removeSel(); })
          Button('Reset demo').fontSize(11).height(28).backgroundColor('#6b7280').onClick(() => { this.resetDemo(); })
          Button('Export SVG').fontSize(11).height(28).backgroundColor('#059669').onClick(() => { this.exportSvg(); })
        }.width('100%')

        // shape list
        Text(`Shapes (${this.shapes.length})`).fontSize(13).fontWeight(FontWeight.Medium).width('100%')
        ForEach(this.shapes, (sr: ShapeRow, idx: number) => {
          Row({ space: 6 }) {
            Text(`${idx + 1}. ${sr.kind}`).fontSize(11).fontColor('#111827').layoutWeight(1)
            Text(`x${sr.x.toFixed(0)} y${sr.y.toFixed(0)} w${sr.w.toFixed(0)} r${sr.rot.toFixed(0)}`).fontSize(10).fontColor('#64748b')
          }
          .width('100%')
          .padding(5)
          .backgroundColor(this.kindBg(idx))
          .borderRadius(4)
          .onClick(() => { this.select(idx); })
        })

        if (this.sel >= 0 && this.sel < this.shapes.length) {
          Text(`Selected: ${this.shapes[this.sel].kind} #${this.sel + 1}`).fontSize(12).fontWeight(FontWeight.Medium).width('100%')
          Row({ space: 6 }) {
            Text(`x ${this.shapes[this.sel].x.toFixed(1)}`).fontSize(11).width(74)
            Slider({ value: this.shapes[this.sel].x, min: 0, max: this.boardW, step: 1 }).layoutWeight(1).onChange((v: number) => { this.changeSel('x', v); })
          }.width('100%')
          Row({ space: 6 }) {
            Text(`y ${this.shapes[this.sel].y.toFixed(1)}`).fontSize(11).width(74)
            Slider({ value: this.shapes[this.sel].y, min: 0, max: this.boardH, step: 1 }).layoutWeight(1).onChange((v: number) => { this.changeSel('y', v); })
          }.width('100%')
          Row({ space: 6 }) {
            Text(`size ${this.shapes[this.sel].w.toFixed(1)}`).fontSize(11).width(84)
            Slider({ value: this.shapes[this.sel].w, min: 8, max: 120, step: 1 }).layoutWeight(1).onChange((v: number) => { this.changeSel('w', v); })
          }.width('100%')
          Row({ space: 6 }) {
            Text(`height ${this.shapes[this.sel].h.toFixed(1)}`).fontSize(11).width(84)
            Slider({ value: this.shapes[this.sel].h, min: 8, max: 120, step: 1 }).layoutWeight(1).onChange((v: number) => { this.changeSel('h', v); })
          }.width('100%')
          Row({ space: 6 }) {
            Text(`rotation ${this.shapes[this.sel].rot.toFixed(0)}°`).fontSize(11).width(96)
            Slider({ value: this.shapes[this.sel].rot, min: -180, max: 180, step: 1 }).layoutWeight(1).onChange((v: number) => { this.changeSel('rot', v); })
          }.width('100%')
          if (this.shapes[this.sel].kind === 'star' || this.shapes[this.sel].kind === 'polygon') {
            Row({ space: 6 }) {
              Text(`sides ${this.shapes[this.sel].sides}`).fontSize(11).width(96)
              Slider({ value: this.shapes[this.sel].sides, min: 3, max: 12, step: 1 }).layoutWeight(1).onChange((v: number) => { this.changeSel('sides', v); })
            }.width('100%')
          }
          if (this.shapes[this.sel].kind === 'star') {
            Row({ space: 6 }) {
              Text(`inner ${this.shapes[this.sel].inner.toFixed(2)}`).fontSize(11).width(96)
              Slider({ value: this.shapes[this.sel].inner, min: 0.15, max: 0.9, step: 0.05 }).layoutWeight(1).onChange((v: number) => { this.changeSel('inner', v); })
            }.width('100%')
          }
          if (this.shapes[this.sel].kind === 'ring') {
            Row({ space: 6 }) {
              Text(`thickness ${this.shapes[this.sel].thickness.toFixed(1)}`).fontSize(11).width(104)
              Slider({ value: this.shapes[this.sel].thickness, min: 1, max: 30, step: 1 }).layoutWeight(1).onChange((v: number) => { this.changeSel('thickness', v); })
            }.width('100%')
          }
        }

        // board & kerf
        Text('Artboard & kerf compensation').fontSize(13).fontWeight(FontWeight.Medium).width('100%')
        Row({ space: 6 }) {
          Text(`board W ${this.boardW}`).fontSize(11).width(88)
          Slider({ value: this.boardW, min: 60, max: 400, step: 5 }).layoutWeight(1).onChange((v: number) => { this.boardW = v; this.refresh(); })
        }.width('100%')
        Row({ space: 6 }) {
          Text(`board H ${this.boardH}`).fontSize(11).width(88)
          Slider({ value: this.boardH, min: 60, max: 400, step: 5 }).layoutWeight(1).onChange((v: number) => { this.boardH = v; this.refresh(); })
        }.width('100%')
        Row({ space: 6 }) {
          Text(`kerf ${this.kerfMm.toFixed(2)} mm`).fontSize(11).width(104)
          Slider({ value: this.kerfMm, min: 0, max: 2, step: 0.05 }).layoutWeight(1).onChange((v: number) => { this.kerfMm = Math.round(v * 100) / 100; this.refresh(); })
        }.width('100%')
        Row({ space: 6 }) {
          Text('join').fontSize(11).width(32)
          Button('Miter').fontSize(11).height(26).backgroundColor(this.joinBg('miter')).fontColor(this.joinFg('miter')).onClick(() => { this.join = 'miter'; this.refresh(); })
          Button('Round').fontSize(11).height(26).backgroundColor(this.joinBg('round')).fontColor(this.joinFg('round')).onClick(() => { this.join = 'round'; this.refresh(); })
          Button('Bevel').fontSize(11).height(26).backgroundColor(this.joinBg('bevel')).fontColor(this.joinFg('bevel')).onClick(() => { this.join = 'bevel'; this.refresh(); })
        }.width('100%')
        Row({ space: 6 }) {
          Text(`miter limit ${this.miterLimit.toFixed(1)}`).fontSize(11).width(104)
          Slider({ value: this.miterLimit, min: 1, max: 10, step: 0.5 }).layoutWeight(1).onChange((v: number) => { this.miterLimit = v; this.refresh(); })
        }.width('100%')
        Text(this.kerfInfo).fontSize(10).fontColor('#7f1d1d').width('100%')

        // tiling
        Text('Sheet tiling (stencilcraft-tiling::tile_document_with)').fontSize(13).fontWeight(FontWeight.Medium).width('100%')
        Row({ space: 6 }) {
          Text(`sheet W ${this.sheetW}`).fontSize(11).width(88)
          Slider({ value: this.sheetW, min: 40, max: 400, step: 5 }).layoutWeight(1).onChange((v: number) => { this.sheetW = v; this.refresh(); })
        }.width('100%')
        Row({ space: 6 }) {
          Text(`sheet H ${this.sheetH}`).fontSize(11).width(88)
          Slider({ value: this.sheetH, min: 40, max: 400, step: 5 }).layoutWeight(1).onChange((v: number) => { this.sheetH = v; this.refresh(); })
        }.width('100%')
        Row({ space: 6 }) {
          Text(`overlap ${this.overlap} mm`).fontSize(11).width(100)
          Slider({ value: this.overlap, min: 0, max: 30, step: 1 }).layoutWeight(1).onChange((v: number) => { this.overlap = Math.round(v); this.refresh(); })
        }.width('100%')
        Row({ space: 6 }) {
          Text('scope').fontSize(11).width(40)
          Button('Page').fontSize(11).height(26).backgroundColor(this.scopeBg('page')).fontColor(this.scopeFg('page')).onClick(() => { this.scope = 'page'; this.refresh(); })
          Button('Artwork').fontSize(11).height(26).backgroundColor(this.scopeBg('artwork')).fontColor(this.scopeFg('artwork')).onClick(() => { this.scope = 'artwork'; this.refresh(); })
          Text('marks').fontSize(11).width(44)
          Toggle({ type: ToggleType.Switch, isOn: this.marks }).onChange((isOn: boolean) => { this.marks = isOn; this.refresh(); })
          Text('kerf').fontSize(11).width(36)
          Toggle({ type: ToggleType.Switch, isOn: this.showKerf }).onChange((isOn: boolean) => { this.showKerf = isOn; this.draw(); })
          Text('tiles').fontSize(11).width(36)
          Toggle({ type: ToggleType.Switch, isOn: this.showTiles }).onChange((isOn: boolean) => { this.showTiles = isOn; this.draw(); })
        }.width('100%')
        Text(this.tileInfo).fontSize(10).fontColor('#0c4a6e').width('100%')

        if (this.svgInfo.length > 0) {
          Text(this.svgInfo).fontSize(10).fontColor('#065f46').width('100%')
          Text(this.svgPreview).fontSize(8).fontFamily('monospace').fontColor('#0f172a').width('100%').padding(6).backgroundColor('#f1f5f9').borderRadius(6)
        }

        Text('Limitation: ArkUI workbench driving the real upstream stencilcraft crates (Document, path_to_polylines, kerf offsetting via vectorcraft-pathops, sheet tiling) through C ABI -> NAPI. SVG is assembled from the upstream flattened kerf contours; the desktop egui UI, laser/G-code machine output and raster tracing are not included.')
          .fontSize(10).fontColor('#64748b').width('100%')
      }
      .padding(12)
      .width('100%')
    }
    .width('100%')
    .height('100%')
    .backgroundColor('#f8fafc')
  }
}
