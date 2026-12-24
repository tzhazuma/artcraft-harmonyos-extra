import dkc from 'libdeckcraft.so';
import common from '@ohos.app.ability.common';

interface VersionInfo {
  ok: boolean;
  bridge: string;
  version: string;
  upstream_tag: string;
  upstream_commit: string;
  crates: string[];
}

interface RunView {
  text: string;
  size: number;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  color: number[];
}

interface ParaView {
  level: number;
  text: string;
  runs: RunView[];
}

interface ShapeView {
  id: number;
  name: string;
  kind: string;
  geom: string;
  x: number;
  y: number;
  w: number;
  h: number;
  rot: number;
  placeholder: string | null;
  is_title: boolean;
  fill: number[] | null;
  text: string;
  paragraphs: ParaView[];
  text_box: boolean;
  hidden: boolean;
}

interface SlideView {
  index: number;
  id: number;
  name: string;
  layout: string;
  title: string;
  background: string;
  hidden: boolean;
  shapes: ShapeView[];
}

interface ThemeView {
  name: string;
  colors: string[];
}

interface SizeView {
  w: number;
  h: number;
}

interface DeckScene {
  ok: boolean;
  error?: string;
  theme: ThemeView;
  slide_size: SizeView;
  slides: SlideView[];
  slide_count: number;
  current?: number;
  shape_id?: number;
  palette?: string;
}

interface SaveResponse {
  ok: boolean;
  error?: string;
  path?: string;
  bytes?: number;
  slides?: number;
}

@Entry
@Component
struct Index {
  @State versionLine: string = '';
  @State status: string = '';
  @State slides: SlideView[] = [];
  @State curShapes: ShapeView[] = [];
  @State current: number = 0;
  @State slideW: number = 960;
  @State slideH: number = 540;
  @State themeName: string = '';
  @State themeColors: string[] = [];
  @State slideCount: number = 0;
  @State selectedShapeId: number = -1;
  @State selText: string = '';
  @State selSize: number = 24;
  @State selBold: boolean = false;
  @State selItalic: boolean = false;
  @State selUnderline: boolean = false;
  @State newShapeText: string = 'New text';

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
      const v = JSON.parse(dkc.version()) as VersionInfo;
      this.versionLine = `${v.bridge} ${v.version} · upstream ${v.upstream_tag} (${v.crates.join(', ')})`;
    } catch (e) {
      this.versionLine = 'version query failed';
    }
    this.resetDeck();
  }

  applyScene(raw: string): void {
    try {
      const r = JSON.parse(raw) as DeckScene;
      if (!r.ok) {
        this.status = 'error: ' + (r.error !== undefined ? r.error : '?');
        return;
      }
      this.slides = r.slides;
      this.slideCount = r.slide_count;
      this.slideW = r.slide_size.w > 0 ? r.slide_size.w : 960;
      this.slideH = r.slide_size.h > 0 ? r.slide_size.h : 540;
      this.themeName = r.theme.name;
      this.themeColors = r.theme.colors;
      if (r.current !== undefined) {
        this.current = r.current;
      }
      if (this.current >= this.slides.length) {
        this.current = this.slides.length - 1;
      }
      this.curShapes = this.slides.length > 0 ? this.slides[this.current].shapes : [];
      if (r.shape_id !== undefined) {
        this.selectedShapeId = r.shape_id;
      }
      this.refreshSelected();
      this.draw();
    } catch (e) {
      this.status = 'scene parse failed';
    }
  }

  curSlide(): SlideView | null {
    if (this.current < 0 || this.current >= this.slides.length) {
      return null;
    }
    return this.slides[this.current];
  }

  selectedShape(): ShapeView | null {
    const s = this.curSlide();
    if (s === null) {
      return null;
    }
    for (let i = 0; i < s.shapes.length; i++) {
      if (s.shapes[i].id === this.selectedShapeId) {
        return s.shapes[i];
      }
    }
    return null;
  }

  refreshSelected(): void {
    const sh = this.selectedShape();
    if (sh === null) {
      this.selText = '';
      this.selSize = 24;
      this.selBold = false;
      this.selItalic = false;
      this.selUnderline = false;
      return;
    }
    this.selText = sh.text;
    if (sh.paragraphs.length > 0 && sh.paragraphs[0].runs.length > 0) {
      const r = sh.paragraphs[0].runs[0];
      this.selSize = Math.round(r.size);
      this.selBold = r.bold;
      this.selItalic = r.italic;
      this.selUnderline = r.underline;
    } else {
      this.selSize = 24;
      this.selBold = false;
      this.selItalic = false;
      this.selUnderline = false;
    }
  }

  resetDeck(): void {
    this.selectedShapeId = -1;
    this.current = 0;
    this.applyScene(dkc.reset());
    this.status = 'Demo deck built with deckcraft-model defaults (master, layouts, theme, 3 slides)';
  }

  addSlide(layout: string): void {
    this.selectedShapeId = -1;
    this.applyScene(dkc.addSlide(layout));
    this.status = `Added ${layout} slide via defaults::new_slide (${this.slideCount} slides)`;
  }

  dupSlide(): void {
    this.selectedShapeId = -1;
    this.applyScene(dkc.dupSlide(this.current));
    this.status = `Duplicated slide ${this.current + 1} (fresh SlideId + shape ids)`;
  }

  delSlide(): void {
    this.selectedShapeId = -1;
    this.applyScene(dkc.delSlide(this.current));
    this.status = `Deleted slide; ${this.slideCount} remain`;
  }

  moveSlide(delta: number): void {
    this.selectedShapeId = -1;
    this.applyScene(dkc.moveSlide(this.current, delta));
    this.status = `Moved slide to position ${this.current + 1}`;
  }

  addShape(kind: string): void {
    const text = kind === 'text' ? (this.newShapeText.length > 0 ? this.newShapeText : 'Text') : '';
    if (kind === 'text') {
      this.applyScene(dkc.addShape(this.current, 'rect', 80, 100, 420, 80, 0, 0, 0, text));
    } else if (kind === 'ellipse') {
      this.applyScene(dkc.addShape(this.current, 'ellipse', 500, 110, 220, 160, 237, 125, 49, ''));
    } else if (kind === 'roundrect') {
      this.applyScene(dkc.addShape(this.current, 'roundrect', 120, 280, 320, 140, 68, 114, 196, ''));
    } else {
      this.applyScene(dkc.addShape(this.current, 'rect', 120, 280, 320, 140, 112, 173, 71, ''));
    }
    this.status = `Added ${kind} shape to slide ${this.current + 1} through deckcraft-model::Shape`;
  }

  applyText(): void {
    if (this.selectedShapeId < 0) {
      this.status = 'Select a shape first';
      return;
    }
    this.applyScene(dkc.setText(this.current, this.selectedShapeId, this.selText));
    this.status = 'Text replaced with edit::replace_text (keeps first run formatting)';
  }

  applyStyle(bold: boolean, italic: boolean, underline: boolean): void {
    if (this.selectedShapeId < 0) {
      this.status = 'Select a shape first';
      return;
    }
    this.selBold = bold;
    this.selItalic = italic;
    this.selUnderline = underline;
    let r = 255;
    let g = 255;
    let b = 255;
    const sh = this.selectedShape();
    if (sh !== null && sh.paragraphs.length > 0 && sh.paragraphs[0].runs.length > 0) {
      const c = sh.paragraphs[0].runs[0].color;
      if (c.length >= 3) {
        r = c[0];
        g = c[1];
        b = c[2];
      }
    }
    this.applyScene(dkc.styleText(this.current, this.selectedShapeId, this.selSize, bold ? 1 : 0, italic ? 1 : 0, underline ? 1 : 0, r, g, b));
    this.status = 'Formatted all runs with edit::format_all (size/bold/italic/underline/fill)';
  }

  applyColor(r: number, g: number, b: number): void {
    if (this.selectedShapeId < 0) {
      this.status = 'Select a shape first';
      return;
    }
    this.applyScene(dkc.styleText(this.current, this.selectedShapeId, this.selSize, this.selBold ? 1 : 0, this.selItalic ? 1 : 0, this.selUnderline ? 1 : 0, r, g, b));
    this.status = `Text colour set to rgb(${r},${g},${b})`;
  }

  applySize(): void {
    if (this.selectedShapeId < 0) {
      return;
    }
    this.applyStyle(this.selBold, this.selItalic, this.selUnderline);
  }

  setTheme(name: string): void {
    this.applyScene(dkc.setTheme(name));
    this.status = `Theme switched to ${this.themeName} via Master.theme (ColorScheme)`;
  }

  saveDeck(): void {
    if (this.filesDir.length === 0) {
      this.status = 'filesDir unavailable; cannot save';
      return;
    }
    const path = this.filesDir + '/deckcraft-presentation.json';
    const sr = JSON.parse(dkc.save(path)) as SaveResponse;
    if (!sr.ok) {
      this.status = 'save error: ' + (sr.error !== undefined ? sr.error : '?');
      return;
    }
    this.status = `Saved ${sr.slides} slides (${sr.bytes} bytes JSON) to ${sr.path}`;
  }

  loadDeck(): void {
    const path = this.filesDir + '/deckcraft-presentation.json';
    this.selectedShapeId = -1;
    this.applyScene(dkc.load(path));
    this.status = `Loaded presentation from ${path}`;
  }

  cssFromArr(c: number[]): string {
    if (c.length < 3) {
      return '#94a3b8';
    }
    const hx = (v: number): string => {
      const s = Math.round(v).toString(16);
      return s.length < 2 ? '0' + s : s;
    };
    return '#' + hx(c[0]) + hx(c[1]) + hx(c[2]);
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
      c.fillStyle = '#1e293b';
      c.fillRect(0, 0, cw, ch);
      const s = cw / this.slideW;
      const slide = this.curSlide();
      if (slide === null) {
        return;
      }
      c.fillStyle = '#' + slide.background;
      c.fillRect(0, 0, this.slideW * s, this.slideH * s);
      for (let i = 0; i < slide.shapes.length; i++) {
        const sh = slide.shapes[i];
        if (sh.hidden) {
          continue;
        }
        const x = sh.x * s;
        const y = sh.y * s;
        const w = sh.w * s;
        const h = sh.h * s;
        if (sh.fill !== null && sh.fill.length >= 3) {
          const fc = this.cssFromArr(sh.fill);
          c.fillStyle = fc;
          if (sh.kind === 'ellipse') {
            c.beginPath();
            c.save();
            c.translate(x + w / 2, y + h / 2);
            c.scale(1, h > 0 ? h / w : 1);
            c.arc(0, 0, w / 2, 0, Math.PI * 2);
            c.restore();
            c.fill();
          } else {
            c.fillRect(x, y, w, h);
          }
        }
        if (sh.paragraphs.length > 0 && sh.text.length > 0) {
          let ty = y + h * 0.22 + 4;
          const maxChars = Math.max(12, Math.floor(sh.w / 9.5));
          for (let p = 0; p < sh.paragraphs.length; p++) {
            const para = sh.paragraphs[p];
            if (para.runs.length === 0) {
              ty = ty + 16 * s;
              continue;
            }
            const run = para.runs[0];
            const fs = Math.max(8, run.size * s);
            c.font = `${run.bold ? 'bold ' : ''}${fs}px sans-serif`;
            c.fillStyle = this.cssFromArr(run.color);
            const raw = para.text;
            const lines: string[] = raw.split('\n');
            for (let li = 0; li < lines.length; li++) {
              const line = lines[li];
              let start = 0;
              while (start < line.length) {
                const chunk = line.substring(start, start + maxChars);
                c.fillText(chunk, x + 4, ty);
                ty = ty + fs * 1.28;
                start = start + maxChars;
              }
              if (line.length === 0) {
                ty = ty + fs * 1.28;
              }
            }
          }
        }
        if (sh.id === this.selectedShapeId) {
          c.strokeStyle = '#2563eb';
          c.lineWidth = 2;
          c.strokeRect(x - 1, y - 1, w + 2, h + 2);
        }
      }
    } catch (e) {
      // canvas not ready
    }
  }

  hitAt(px: number, py: number): void {
    if (!this.canvasReady) {
      return;
    }
    const c = this.ctx;
    const s = c.width / this.slideW;
    const gx = px / s;
    const gy = py / s;
    const slide = this.curSlide();
    if (slide === null) {
      return;
    }
    let hit = -1;
    for (let i = slide.shapes.length - 1; i >= 0; i--) {
      const sh = slide.shapes[i];
      if (sh.hidden) {
        continue;
      }
      if (gx >= sh.x && gx <= sh.x + sh.w && gy >= sh.y && gy <= sh.y + sh.h) {
        hit = sh.id;
        break;
      }
    }
    this.selectedShapeId = hit;
    this.refreshSelected();
    this.draw();
    if (hit >= 0) {
      const sh = this.selectedShape();
      this.status = sh !== null ? `Selected "${sh.name}" (${sh.kind}${sh.placeholder !== null ? ', placeholder ' + sh.placeholder : ''})` : 'Selected';
    }
  }

  isTheme(n: string): boolean {
    return this.themeName === n;
  }

  isSlide(i: number): boolean {
    return this.current === i;
  }

  build() {
    Scroll() {
      Column({ space: 8 }) {
        Text('DeckCraft Core')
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

        // slide thumbnails
        Scroll() {
          Row({ space: 6 }) {
            ForEach(this.slides, (s: SlideView, i: number) => {
              Column({ space: 2 }) {
                Text(`${i + 1}`).fontSize(16).fontWeight(FontWeight.Bold).fontColor('#1e293b')
                Text(s.title.length > 0 ? s.title : s.name)
                  .fontSize(9)
                  .fontColor('#475569')
                  .maxLines(2)
                  .textOverflow({ overflow: TextOverflow.Ellipsis })
                  .width(64)
                Text(s.layout).fontSize(8).fontColor('#64748b')
              }
              .width(74)
              .height(74)
              .justifyContent(FlexAlign.Center)
              .backgroundColor('#' + s.background)
              .borderRadius(6)
              .border({ width: this.isSlide(i) ? 2 : 1, color: this.isSlide(i) ? '#2563eb' : '#94a3b8' })
              .onClick(() => {
                this.current = i;
                this.curShapes = this.slides[i].shapes;
                this.selectedShapeId = -1;
                this.refreshSelected();
                this.draw();
              })
            }, (s: SlideView, i: number) => `${s.id}-${i}`)
          }
        }
        .scrollable(ScrollDirection.Horizontal)
        .width('100%')
        .height(82)

        // current slide canvas
        Canvas(this.ctx)
          .width(340)
          .height(191)
          .backgroundColor('#1e293b')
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

        Row({ space: 6 }) {
          Button('+ Slide').fontSize(11).height(28).backgroundColor('#2563eb').onClick(() => { this.addSlide('content'); })
          Button('+ Title').fontSize(11).height(28).backgroundColor('#2563eb').onClick(() => { this.addSlide('title'); })
          Button('Dup').fontSize(11).height(28).backgroundColor('#7c3aed').onClick(() => { this.dupSlide(); })
          Button('Del').fontSize(11).height(28).backgroundColor('#dc2626').onClick(() => { this.delSlide(); })
          Button('◀').fontSize(11).height(28).backgroundColor('#6b7280').onClick(() => { this.moveSlide(-1); })
          Button('▶').fontSize(11).height(28).backgroundColor('#6b7280').onClick(() => { this.moveSlide(1); })
        }.width('100%')

        Row({ space: 6 }) {
          Button('Reset').fontSize(11).height(28).backgroundColor('#6b7280').onClick(() => { this.resetDeck(); })
          Button('Save').fontSize(11).height(28).backgroundColor('#059669').onClick(() => { this.saveDeck(); })
          Button('Load').fontSize(11).height(28).backgroundColor('#059669').onClick(() => { this.loadDeck(); })
          Text(`${this.slideCount} slides · theme ${this.themeName}`).fontSize(10).fontColor('#334155').layoutWeight(1)
        }.width('100%')

        // theme palettes (Master.theme ColorScheme)
        Text('Theme (Master.theme.colors — 12 scheme slots)').fontSize(12).fontWeight(FontWeight.Medium).width('100%')
        Row({ space: 6 }) {
          Button('Default').fontSize(11).height(28).backgroundColor(this.isTheme('Default') || this.isTheme('Office Theme') ? '#2563eb' : '#9ca3af').onClick(() => { this.setTheme('Default'); })
          Button('Aurora').fontSize(11).height(28).backgroundColor(this.isTheme('Aurora') ? '#2563eb' : '#9ca3af').onClick(() => { this.setTheme('Aurora'); })
          Button('Sunrise').fontSize(11).height(28).backgroundColor(this.isTheme('Sunrise') ? '#2563eb' : '#9ca3af').onClick(() => { this.setTheme('Sunrise'); })
          Button('Mono').fontSize(11).height(28).backgroundColor(this.isTheme('Mono') ? '#2563eb' : '#9ca3af').onClick(() => { this.setTheme('Mono'); })
        }.width('100%')
        Row({ space: 3 }) {
          ForEach(this.themeColors, (col: string, i: number) => {
            Column().width(24).height(18).backgroundColor('#' + col).borderRadius(3).border({ width: 1, color: '#cbd5e1' })
          }, (col: string, i: number) => `${i}-${col}`)
        }.width('100%')

        // shape list of the current slide
        if (this.curShapes.length >= 0) {
          Text(`Shapes on slide ${this.current + 1} (${this.curShapes.length})`).fontSize(12).fontWeight(FontWeight.Medium).width('100%')
          ForEach(this.curShapes, (sh: ShapeView) => {
            Row({ space: 6 }) {
              Text(sh.kind).fontSize(10).fontColor('#ffffff').backgroundColor('#64748b').padding({ left: 4, right: 4 }).borderRadius(3)
              Text(sh.name).fontSize(12).fontColor('#0f172a').layoutWeight(1).maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
              if (sh.placeholder !== null) {
                Text(sh.placeholder!).fontSize(9).fontColor('#7c3aed')
              }
              Text(sh.text.length > 0 ? sh.text.substring(0, 16) : '(empty)').fontSize(10).fontColor('#64748b').maxLines(1).width(90)
            }
            .width('100%')
            .padding(6)
            .borderRadius(6)
            .backgroundColor(this.selectedShapeId === sh.id ? '#dbeafe' : '#ffffff')
            .border({ width: 1, color: this.selectedShapeId === sh.id ? '#3b82f6' : '#e2e8f0' })
            .onClick(() => {
              this.selectedShapeId = sh.id;
              this.refreshSelected();
              this.draw();
            })
          }, (sh: ShapeView) => `${sh.id}`)
        }

        // add shapes
        Text('Add shape to current slide (deckcraft-model::Shape)').fontSize(12).fontWeight(FontWeight.Medium).width('100%')
        Row({ space: 6 }) {
          Button('Rect').fontSize(11).height(28).onClick(() => { this.addShape('rect'); })
          Button('RoundRect').fontSize(11).height(28).onClick(() => { this.addShape('roundrect'); })
          Button('Ellipse').fontSize(11).height(28).onClick(() => { this.addShape('ellipse'); })
          Button('Text box').fontSize(11).height(28).onClick(() => { this.addShape('text'); })
        }.width('100%')
        TextInput({ text: this.newShapeText, placeholder: 'new text box content' }).fontSize(12).width('100%')
          .onChange((v: string) => { this.newShapeText = v; })

        // selected shape editor
        if (this.selectedShapeId >= 0) {
          Text(`Edit shape (id ${this.selectedShapeId})`).fontSize(12).fontWeight(FontWeight.Medium).width('100%')
          Row({ space: 6 }) {
            TextInput({ text: this.selText, placeholder: 'shape text' }).fontSize(12).layoutWeight(1)
              .onChange((v: string) => { this.selText = v; })
            Button('Set text').fontSize(11).height(30).backgroundColor('#2563eb').onClick(() => { this.applyText(); })
          }.width('100%')
          Row({ space: 6 }) {
            Text(`size ${this.selSize}`).fontSize(11).width(70)
            Slider({ value: this.selSize, min: 10, max: 72, step: 2 }).layoutWeight(1)
              .onChange((v: number) => { this.selSize = v; })
            Button('Apply').fontSize(11).height(28).backgroundColor('#7c3aed').onClick(() => { this.applySize(); })
          }.width('100%')
          Row({ space: 6 }) {
            Button('B').fontSize(12).height(28).backgroundColor(this.selBold ? '#2563eb' : '#9ca3af').onClick(() => { this.applyStyle(!this.selBold, this.selItalic, this.selUnderline); })
            Button('I').fontSize(12).height(28).backgroundColor(this.selItalic ? '#2563eb' : '#9ca3af').onClick(() => { this.applyStyle(this.selBold, !this.selItalic, this.selUnderline); })
            Button('U').fontSize(12).height(28).backgroundColor(this.selUnderline ? '#2563eb' : '#9ca3af').onClick(() => { this.applyStyle(this.selBold, this.selItalic, !this.selUnderline); })
            Button('White').fontSize(11).height(28).backgroundColor('#e2e8f0').fontColor('#0f172a').onClick(() => { this.applyColor(255, 255, 255); })
            Button('Ink').fontSize(11).height(28).backgroundColor('#1e293b').onClick(() => { this.applyColor(15, 23, 42); })
            Button('Accent').fontSize(11).height(28).backgroundColor('#7c3aed').onClick(() => { this.applyColor(124, 58, 237); })
          }.width('100%')
        }

        Text('Limitation: this ArkUI workbench drives the real upstream deckcraft-model (Presentation, Master/Theme, Slide, Shape, TextBody, resolve inheritance, edit text ops) through C ABI -> NAPI; the egui desktop editor is not included. Save/load uses the ability filesDir as JSON.')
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
