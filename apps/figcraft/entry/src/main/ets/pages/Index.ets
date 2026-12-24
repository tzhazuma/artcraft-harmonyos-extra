import fig from 'libfigcraft.so';
import common from '@ohos.app.ability.common';

interface VersionInfo {
  ok: boolean;
  bridge: string;
  version: string;
  upstream_tag: string;
  upstream_commit: string;
  crates: string[];
}

interface PageInfo {
  id: number;
  name: string;
  width: number;
  height: number;
}

interface LayoutInfo {
  mode: string;
  gap: number;
  padding: number[];
}

interface SceneNode {
  id: number;
  name: string;
  kind: string;
  parent: number | null;
  children: number[];
  x: number;
  y: number;
  w: number;
  h: number;
  rot: number;
  opacity: number;
  visible: boolean;
  fill: number[];
  corner: number;
  text: string;
  is_frame: boolean;
  is_text: boolean;
  layout: LayoutInfo | null;
  sizing: string[];
}

interface SceneResponse {
  ok: boolean;
  error?: string;
  page: PageInfo;
  nodes: SceneNode[];
  node_count: number;
  created?: number;
}

interface JsonResponse {
  ok: boolean;
  error?: string;
  json?: string;
  bytes?: number;
  nodes?: number;
}

interface SaveResponse {
  ok: boolean;
  error?: string;
  path?: string;
  bytes?: number;
  nodes?: number;
}

@Entry
@Component
struct Index {
  @State versionLine: string = '';
  @State status: string = '';
  @State nodes: SceneNode[] = [];
  @State pageW: number = 800;
  @State pageH: number = 640;
  @State nodeCount: number = 0;
  @State selectedId: number = -1;
  @State selName: string = '';
  @State selKind: string = '';
  @State selX: number = 0;
  @State selY: number = 0;
  @State selW: number = 0;
  @State selH: number = 0;
  @State selOpacity: number = 1;
  @State selCorner: number = 0;
  @State selRed: number = 0;
  @State selGreen: number = 0;
  @State selBlue: number = 0;
  @State selText: string = '';
  @State selLayoutMode: string = 'none';
  @State selGap: number = 10;
  @State selPad: number = 10;
  @State selSizingH: string = 'fixed';
  @State selSizingV: string = 'fixed';
  @State newX: string = '120';
  @State newY: string = '120';
  @State newW: string = '180';
  @State newH: string = '100';
  @State newText: string = 'New layer';
  @State addKind: string = 'rect';
  @State exportPreview: string = '';

  private filesDir: string = '';
  private canvasReady: boolean = false;
  private settings: RenderingContextSettings = new RenderingContextSettings(true);
  private ctx: CanvasRenderingContext2D = new CanvasRenderingContext2D(this.settings);

  aboutToAppear(): void {
    try {
      const ctx = getContext(this) as common.UIAbilityContext;
      this.filesDir = ctx.filesDir;
    } catch (e) {
      this.filesDir = '';
    }
    try {
      const v = JSON.parse(fig.version()) as VersionInfo;
      this.versionLine = `${v.bridge} ${v.version} · upstream ${v.upstream_tag} (${v.crates.join(', ')})`;
    } catch (e) {
      this.versionLine = 'version query failed';
    }
    this.resetDemo();
  }

  applyScene(raw: string): void {
    try {
      const r = JSON.parse(raw) as SceneResponse;
      if (!r.ok) {
        this.status = 'error: ' + (r.error !== undefined ? r.error : '?');
        return;
      }
      this.pageW = r.page.width > 0 ? r.page.width : 800;
      this.pageH = r.page.height > 0 ? r.page.height : 640;
      this.nodes = r.nodes;
      this.nodeCount = r.node_count;
      if (r.created !== undefined) {
        this.selectedId = r.created;
      }
      this.refreshSelected();
      this.draw();
    } catch (e) {
      this.status = 'scene parse failed';
    }
  }

  refreshSelected(): void {
    let found: SceneNode | null = null;
    for (let i = 0; i < this.nodes.length; i++) {
      if (this.nodes[i].id === this.selectedId) {
        found = this.nodes[i];
        break;
      }
    }
    if (found === null) {
      this.selName = '';
      this.selKind = '';
      this.selText = '';
      this.selLayoutMode = 'none';
      return;
    }
    const n = found;
    this.selName = n.name;
    this.selKind = n.kind;
    this.selX = Math.round(n.x);
    this.selY = Math.round(n.y);
    this.selW = Math.round(n.w);
    this.selH = Math.round(n.h);
    this.selOpacity = Math.round(n.opacity * 100) / 100;
    this.selCorner = n.corner < 0 ? 0 : Math.round(n.corner);
    this.selRed = n.fill.length > 0 ? n.fill[0] : 0;
    this.selGreen = n.fill.length > 0 ? n.fill[1] : 0;
    this.selBlue = n.fill.length > 0 ? n.fill[2] : 0;
    this.selText = n.text;
    this.selLayoutMode = n.layout !== null ? n.layout.mode : 'none';
    this.selGap = n.layout !== null ? Math.round(n.layout.gap) : 10;
    this.selPad = n.layout !== null ? Math.round(n.layout.padding[0]) : 10;
    this.selSizingH = n.sizing.length > 0 ? n.sizing[0] : 'fixed';
    this.selSizingV = n.sizing.length > 1 ? n.sizing[1] : 'fixed';
  }

  resetDemo(): void {
    const raw: string = fig.reset();
    this.applyScene(raw);
    this.status = 'Demo scene built with figcraft-doc and reflowed by figcraft-layout::layout_page';
  }

  addNode(): void {
    let parent: number = -1;
    if (this.selectedId >= 0 && this.selKind === 'frame') {
      parent = this.selectedId;
    }
    const name = this.addKind === 'text' ? this.newText : this.newText;
    const raw: string = fig.add(parent, this.addKind, name, Number.parseFloat(this.newX), Number.parseFloat(this.newY), Number.parseFloat(this.newW), Number.parseFloat(this.newH));
    this.applyScene(raw);
    this.status = `Added ${this.addKind} node ${this.selName} (document::create)` + (parent >= 0 ? ' inside the selected frame' : ' on the page');
  }

  applyGeomAndStyle(): void {
    if (this.selectedId < 0) {
      return;
    }
    let raw: string = fig.setGeom(this.selectedId, this.selX, this.selY, this.selW, this.selH);
    raw = fig.setStyle(this.selectedId, this.selOpacity, this.selCorner, this.selRed, this.selGreen, this.selBlue);
    this.applyScene(raw);
    this.status = `Updated geometry/style of ${this.selName} and re-ran layout_page`;
  }

  applyLayout(): void {
    if (this.selectedId < 0) {
      return;
    }
    if (this.selLayoutMode === 'none') {
      this.applyScene(fig.setLayout(this.selectedId, 0, 'h', this.selGap, this.selPad));
      this.status = `Removed auto layout from ${this.selName}`;
      return;
    }
    const raw: string = fig.setLayout(this.selectedId, 1, this.selLayoutMode, this.selGap, this.selPad);
    this.applyScene(raw);
    this.status = `Auto layout (${this.selLayoutMode}, gap ${this.selGap}, padding ${this.selPad}) applied to ${this.selName} via figcraft-layout::layout_page`;
  }

  applySizing(): void {
    if (this.selectedId < 0) {
      return;
    }
    const raw: string = fig.setSizing(this.selectedId, this.selSizingH, this.selSizingV);
    this.applyScene(raw);
    this.status = `Child sizing of ${this.selName}: ${this.selSizingH}/${this.selSizingV} (reflowed)`;
  }

  applyText(): void {
    if (this.selectedId < 0 || this.selKind !== 'text') {
      this.status = 'Select a text node to edit its characters';
      return;
    }
    const raw: string = fig.setText(this.selectedId, this.selText);
    this.applyScene(raw);
    this.status = `Text node ${this.selName} updated`;
  }

  deleteSelected(): void {
    if (this.selectedId < 0) {
      return;
    }
    const nm = this.selName;
    this.selectedId = -1;
    this.applyScene(fig.deleteNode(this.selIdCache));
    this.status = `Removed ${nm}`;
  }

  private selIdCache: number = -1;

  saveDoc(): void {
    if (this.filesDir.length === 0) {
      this.status = 'filesDir unavailable; cannot save';
      return;
    }
    const path = this.filesDir + '/figcraft-scene.json';
    const sr = JSON.parse(fig.save(path)) as SaveResponse;
    if (!sr.ok) {
      this.status = 'save error: ' + (sr.error !== undefined ? sr.error : '?');
      return;
    }
    this.status = `Saved ${sr.nodes} nodes (${sr.bytes} bytes JSON) to ${sr.path}`;
  }

  loadDoc(): void {
    const path = this.filesDir + '/figcraft-scene.json';
    this.applyScene(fig.load(path));
    this.status = `Loaded document from ${path}`;
  }

  exportDoc(): void {
    const r = JSON.parse(fig.exportJson()) as JsonResponse;
    if (!r.ok) {
      this.status = 'export error: ' + (r.error !== undefined ? r.error : '?');
      return;
    }
    const json = r.json !== undefined ? r.json : '';
    this.exportPreview = json.length > 900 ? json.substring(0, 900) + '\n…' : json;
    this.status = `JSON export: ${r.bytes} bytes, ${r.nodes} nodes (Document is Serialize via serde)`;
  }

  hex2(v: number): string {
    const s = Math.round(v).toString(16);
    return s.length < 2 ? '0' + s : s;
  }

  rgbCss(c: number[]): string {
    if (c.length < 4) {
      return '#94a3b8';
    }
    return '#' + this.hex2(c[0]) + this.hex2(c[1]) + this.hex2(c[2]);
  }

  draw(): void {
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
      const sx = cw / this.pageW;
      const sy = ch / this.pageH;
      const s = sx < sy ? sx : sy;
      const ox = (cw - this.pageW * s) / 2;
      const oy = (ch - this.pageH * s) / 2;
      // page
      c.fillStyle = '#f8fafc';
      c.fillRect(ox, oy, this.pageW * s, this.pageH * s);
      for (let i = 0; i < this.nodes.length; i++) {
        const n = this.nodes[i];
        if (!n.visible) {
          continue;
        }
        const x = ox + n.x * s;
        const y = oy + n.y * s;
        const w = n.w * s;
        const h = n.h * s;
        const alpha = Math.max(0, Math.min(1, n.opacity));
        c.globalAlpha = alpha;
        if (n.kind === 'text') {
          const css = this.rgbCss(n.fill);
          c.fillStyle = css;
          c.font = `${Math.max(9, Math.round(n.h * s * 0.62))}px sans-serif`;
          let label = n.text;
          if (label.length > 34) {
            label = label.substring(0, 34) + '…';
          }
          c.fillText(label, x, y + h * 0.72);
        } else if (n.kind === 'ellipse') {
          c.fillStyle = this.rgbCss(n.fill);
          c.beginPath();
          c.save();
          c.translate(x + w / 2, y + h / 2);
          c.scale(1, h > 0 ? h / w : 1);
          c.arc(0, 0, w / 2, 0, Math.PI * 2);
          c.restore();
          c.fill();
        } else if (n.kind === 'frame' || n.kind === 'group' || n.kind === 'component') {
          c.fillStyle = this.rgbCss(n.fill);
          c.fillRect(x, y, w, h);
          c.strokeStyle = '#94a3b8';
          c.lineWidth = 1;
          c.strokeRect(x, y, w, h);
        } else if (n.kind === 'line') {
          c.strokeStyle = this.rgbCss(n.fill);
          c.lineWidth = 2;
          c.beginPath();
          c.moveTo(x, y);
          c.lineTo(x + w, y + h);
          c.stroke();
        } else {
          c.fillStyle = this.rgbCss(n.fill);
          c.fillRect(x, y, w, h);
        }
        if (n.id === this.selectedId) {
          c.globalAlpha = 1;
          c.strokeStyle = '#2563eb';
          c.lineWidth = 2;
          c.strokeRect(x - 1, y - 1, w + 2, h + 2);
        }
      }
      c.globalAlpha = 1;
    } catch (e) {
      // canvas not ready
    }
  }

  hitAt(px: number, py: number): void {
    if (!this.canvasReady) {
      return;
    }
    const c = this.ctx;
    const cw = c.width;
    const ch = c.height;
    const sx = cw / this.pageW;
    const sy = ch / this.pageH;
    const s = sx < sy ? sx : sy;
    const ox = (cw - this.pageW * s) / 2;
    const oy = (ch - this.pageH * s) / 2;
    const gx = (px - ox) / s;
    const gy = (py - oy) / s;
    let hit = -1;
    for (let i = this.nodes.length - 1; i >= 0; i--) {
      const n = this.nodes[i];
      if (!n.visible) {
        continue;
      }
      if (gx >= n.x && gx <= n.x + n.w && gy >= n.y && gy <= n.y + n.h) {
        hit = n.id;
        break;
      }
    }
    if (hit >= 0) {
      this.selectedId = hit;
      this.refreshSelected();
      this.draw();
      this.status = `Selected ${this.selName} (${this.selKind}) at ${Math.round(gx)},${Math.round(gy)}`;
    }
  }

  modeBtn(mode: string): string {
    return this.selLayoutMode === mode ? '#2563eb' : '#9ca3af';
  }

  sizeBtn(mode: string, which: string): string {
    const cur = which === 'h' ? this.selSizingH : this.selSizingV;
    return cur === mode ? '#2563eb' : '#9ca3af';
  }

  build() {
    Scroll() {
      Column({ space: 8 }) {
        Text('FigCraft Core')
          .fontSize(26)
          .fontWeight(FontWeight.Bold)
          .width('100%')
        Text(this.versionLine)
          .fontSize(10)
          .fontColor('#555555')
          .width('100%')
        Text(this.status)
          .fontSize(11)
          .fontColor('#0f766e')
          .width('100%')
        Text(`Document: ${this.nodeCount} nodes · page ${this.pageW}×${this.pageH}`)
          .fontSize(11)
          .fontColor('#334155')
          .width('100%')

        Canvas(this.ctx)
          .width(340)
          .height(272)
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

        Row({ space: 8 }) {
          Button('Reset demo').fontSize(12).height(30).backgroundColor('#6b7280').onClick(() => { this.resetDemo(); })
          Button('Save').fontSize(12).height(30).backgroundColor('#059669').onClick(() => { this.saveDoc(); })
          Button('Load').fontSize(12).height(30).backgroundColor('#059669').onClick(() => { this.loadDoc(); })
          Button('Export JSON').fontSize(12).height(30).backgroundColor('#7c3aed').onClick(() => { this.exportDoc(); })
        }.width('100%')

        if (this.exportPreview.length > 0) {
          Text(this.exportPreview).fontSize(9).fontFamily('monospace').fontColor('#111827').width('100%').padding(6)
            .backgroundColor('#f1f5f9').borderRadius(6)
        }

        // layer list from real Document nodes (tree pre-order)
        Text(`Layers (${this.nodes.length})`).fontSize(13).fontWeight(FontWeight.Medium).width('100%')
        ForEach(this.nodes, (n: SceneNode) => {
          Row({ space: 6 }) {
            Text(n.kind).fontSize(10).fontColor('#ffffff').backgroundColor('#64748b').padding({ left: 4, right: 4 }).borderRadius(3)
            Text(n.name).fontSize(12).fontColor('#0f172a').layoutWeight(1).maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
            Text(`${Math.round(n.x)},${Math.round(n.y)} ${Math.round(n.w)}×${Math.round(n.h)}`).fontSize(10).fontColor('#64748b')
            if (n.layout !== null) {
              Text(n.layout!.mode).fontSize(10).fontColor('#7c3aed')
            }
          }
          .width('100%')
          .padding(6)
          .borderRadius(6)
          .backgroundColor(this.selectedId === n.id ? '#dbeafe' : '#ffffff')
          .border({ width: 1, color: this.selectedId === n.id ? '#3b82f6' : '#e2e8f0' })
          .onClick(() => {
            this.selectedId = n.id;
            this.refreshSelected();
            this.draw();
          })
        }, (n: SceneNode) => `${n.id}-${n.name}`)

        // selected node properties
        if (this.selectedId >= 0) {
          Text(`Selected: ${this.selName} (${this.selKind})`).fontSize(13).fontWeight(FontWeight.Medium).width('100%')
          Row({ space: 4 }) {
            Text('x').fontSize(11).width(16)
            TextInput({ text: `${this.selX}`, placeholder: 'x' }).fontSize(12).layoutWeight(1).type(InputType.Number)
              .onChange((v: string) => { this.selX = Number.parseFloat(v); })
            Text('y').fontSize(11).width(16)
            TextInput({ text: `${this.selY}`, placeholder: 'y' }).fontSize(12).layoutWeight(1).type(InputType.Number)
              .onChange((v: string) => { this.selY = Number.parseFloat(v); })
          }.width('100%')
          Row({ space: 4 }) {
            Text('w').fontSize(11).width(16)
            TextInput({ text: `${this.selW}`, placeholder: 'w' }).fontSize(12).layoutWeight(1).type(InputType.Number)
              .onChange((v: string) => { this.selW = Number.parseFloat(v); })
            Text('h').fontSize(11).width(16)
            TextInput({ text: `${this.selH}`, placeholder: 'h' }).fontSize(12).layoutWeight(1).type(InputType.Number)
              .onChange((v: string) => { this.selH = Number.parseFloat(v); })
          }.width('100%')
          Row({ space: 6 }) {
            Text(`opacity ${this.selOpacity}`).fontSize(11).width(90)
            Slider({ value: this.selOpacity * 100, min: 0, max: 100, step: 5 }).layoutWeight(1)
              .onChange((v: number) => { this.selOpacity = v / 100; })
          }.width('100%')
          Row({ space: 6 }) {
            Text(`corner ${this.selCorner}`).fontSize(11).width(90)
            Slider({ value: this.selCorner, min: 0, max: 80, step: 2 }).layoutWeight(1)
              .onChange((v: number) => { this.selCorner = v; })
          }.width('100%')
          Row({ space: 4 }) {
            Text('R').fontSize(11).width(14)
            TextInput({ text: `${this.selRed}`, placeholder: 'r' }).fontSize(12).layoutWeight(1).type(InputType.Number)
              .onChange((v: string) => { this.selRed = Number.parseInt(v); })
            Text('G').fontSize(11).width(14)
            TextInput({ text: `${this.selGreen}`, placeholder: 'g' }).fontSize(12).layoutWeight(1).type(InputType.Number)
              .onChange((v: string) => { this.selGreen = Number.parseInt(v); })
            Text('B').fontSize(11).width(14)
            TextInput({ text: `${this.selBlue}`, placeholder: 'b' }).fontSize(12).layoutWeight(1).type(InputType.Number)
              .onChange((v: string) => { this.selBlue = Number.parseInt(v); })
          }.width('100%')
          Row({ space: 8 }) {
            Button('Apply geometry + style').fontSize(12).height(30).onClick(() => { this.applyGeomAndStyle(); })
            Button('Delete').fontSize(12).height(30).backgroundColor('#dc2626').onClick(() => { this.selIdCache = this.selectedId; this.deleteSelected(); })
          }.width('100%')

          if (this.selKind === 'text') {
            Row({ space: 6 }) {
              TextInput({ text: this.selText, placeholder: 'text characters' }).fontSize(12).layoutWeight(1)
                .onChange((v: string) => { this.selText = v; })
              Button('Set text').fontSize(12).height(30).onClick(() => { this.applyText(); })
            }.width('100%')
          }

          // auto layout (Figma-style) through figcraft-layout
          Text('Auto layout (Node.layout + figcraft-layout::layout_page)').fontSize(12).fontWeight(FontWeight.Medium).width('100%')
          Row({ space: 6 }) {
            Button('None').fontSize(11).height(28).backgroundColor(this.modeBtn('none')).onClick(() => { this.selLayoutMode = 'none'; })
            Button('Horizontal').fontSize(11).height(28).backgroundColor(this.modeBtn('h')).onClick(() => { this.selLayoutMode = 'h'; })
            Button('Vertical').fontSize(11).height(28).backgroundColor(this.modeBtn('v')).onClick(() => { this.selLayoutMode = 'v'; })
            Button('Grid').fontSize(11).height(28).backgroundColor(this.modeBtn('grid')).onClick(() => { this.selLayoutMode = 'grid'; })
          }.width('100%')
          Row({ space: 6 }) {
            Text(`gap ${this.selGap}`).fontSize(11).width(80)
            Slider({ value: this.selGap, min: 0, max: 60, step: 2 }).layoutWeight(1)
              .onChange((v: number) => { this.selGap = v; })
          }.width('100%')
          Row({ space: 6 }) {
            Text(`padding ${this.selPad}`).fontSize(11).width(80)
            Slider({ value: this.selPad, min: 0, max: 40, step: 2 }).layoutWeight(1)
              .onChange((v: number) => { this.selPad = v; })
          }.width('100%')
          Row({ space: 8 }) {
            Button('Apply layout').fontSize(12).height(30).backgroundColor('#7c3aed').onClick(() => { this.applyLayout(); })
            Button('Reflow all').fontSize(12).height(30).backgroundColor('#6b7280').onClick(() => { this.applyScene(fig.layout()); this.status = 'Relayout via layout_page'; })
          }.width('100%')

          // child sizing (Fill/Hug/Fixed) for auto layout children
          Text('Child sizing (ChildLayout: Fixed / Hug / Fill)').fontSize(12).fontWeight(FontWeight.Medium).width('100%')
          Row({ space: 6 }) {
            Button('H:Fixed').fontSize(11).height(26).backgroundColor(this.sizeBtn('fixed', 'h')).onClick(() => { this.selSizingH = 'fixed'; })
            Button('H:Hug').fontSize(11).height(26).backgroundColor(this.sizeBtn('hug', 'h')).onClick(() => { this.selSizingH = 'hug'; })
            Button('H:Fill').fontSize(11).height(26).backgroundColor(this.sizeBtn('fill', 'h')).onClick(() => { this.selSizingH = 'fill'; })
            Button('V:Fixed').fontSize(11).height(26).backgroundColor(this.sizeBtn('fixed', 'v')).onClick(() => { this.selSizingV = 'fixed'; })
            Button('V:Hug').fontSize(11).height(26).backgroundColor(this.sizeBtn('hug', 'v')).onClick(() => { this.selSizingV = 'hug'; })
            Button('V:Fill').fontSize(11).height(26).backgroundColor(this.sizeBtn('fill', 'v')).onClick(() => { this.selSizingV = 'fill'; })
          }.width('100%')
          Button('Apply sizing').fontSize(12).height(30).backgroundColor('#7c3aed').onClick(() => { this.applySizing(); })
        }

        // add layer
        Text('Add layer (Document::create, parent = selected frame or page)').fontSize(12).fontWeight(FontWeight.Medium).width('100%')
        Row({ space: 6 }) {
          Button('Rect').fontSize(11).height(28).backgroundColor(this.addKind === 'rect' ? '#2563eb' : '#9ca3af').onClick(() => { this.addKind = 'rect'; })
          Button('Ellipse').fontSize(11).height(28).backgroundColor(this.addKind === 'ellipse' ? '#2563eb' : '#9ca3af').onClick(() => { this.addKind = 'ellipse'; })
          Button('Text').fontSize(11).height(28).backgroundColor(this.addKind === 'text' ? '#2563eb' : '#9ca3af').onClick(() => { this.addKind = 'text'; })
          Button('Frame').fontSize(11).height(28).backgroundColor(this.addKind === 'frame' ? '#2563eb' : '#9ca3af').onClick(() => { this.addKind = 'frame'; })
          Button('Star').fontSize(11).height(28).backgroundColor(this.addKind === 'star' ? '#2563eb' : '#9ca3af').onClick(() => { this.addKind = 'star'; })
        }.width('100%')
        Row({ space: 4 }) {
          TextInput({ text: this.newX, placeholder: 'x' }).fontSize(12).layoutWeight(1).type(InputType.Number).onChange((v: string) => { this.newX = v; })
          TextInput({ text: this.newY, placeholder: 'y' }).fontSize(12).layoutWeight(1).type(InputType.Number).onChange((v: string) => { this.newY = v; })
          TextInput({ text: this.newW, placeholder: 'w' }).fontSize(12).layoutWeight(1).type(InputType.Number).onChange((v: string) => { this.newW = v; })
          TextInput({ text: this.newH, placeholder: 'h' }).fontSize(12).layoutWeight(1).type(InputType.Number).onChange((v: string) => { this.newH = v; })
        }.width('100%')
        Row({ space: 6 }) {
          TextInput({ text: this.newText, placeholder: 'name / text' }).fontSize(12).layoutWeight(1).onChange((v: string) => { this.newText = v; })
          Button('Add').fontSize(12).height(30).backgroundColor('#2563eb').onClick(() => { this.addNode(); })
        }.width('100%')

        Text('Limitation: this ArkUI workbench drives the real upstream figcraft-doc scene graph, figcraft-color paints and figcraft-layout auto layout through C ABI -> NAPI; the egui desktop canvas is not included. Save/load uses the ability filesDir as JSON.')
          .fontSize(10)
          .fontColor('#64748b')
          .width('100%')
      }
      .padding(12)
      .width('100%')
    }
    .width('100%')
    .height('100%')
    .backgroundColor('#f1f5f9')
  }
}
