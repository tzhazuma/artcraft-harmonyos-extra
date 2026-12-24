import pdf from 'libpdfcraft.so';
import common from '@ohos.app.ability.common';

interface VersionInfo {
  ok: boolean;
  bridge: string;
  version: string;
  upstream_tag: string;
  upstream_commit: string;
  crates: string[];
}

interface InfoDict {
  title: string;
  author: string;
  producer: string;
}

interface ObjectsInfo {
  reachable: number;
  trailer_keys: string[];
}

interface PageSummary {
  index: number;
  label: string;
  width: number;
  height: number;
  rotation: number;
  crop: number[];
  content_bytes: number;
  text_runs: number;
  draw_ops: number;
  text: string;
  text_chars: number;
}

interface OutlineItem {
  title: string;
  page: number;
  depth: number;
  has_children: boolean;
}

interface FontItem {
  resource: string;
  subtype: string;
  base_font: string;
  encoding: string;
  to_unicode: boolean;
  page: number;
}

interface Analysis {
  ok: boolean;
  error?: string;
  name: string;
  bytes: number;
  pages: PageSummary[];
  page_count: number;
  outline: OutlineItem[];
  outline_count: number;
  fonts: FontItem[];
  font_count: number;
  text_total_chars: number;
  text_runs: number;
  draw_ops: number;
  info: InfoDict;
  objects: ObjectsInfo;
  created_from_form?: boolean;
  added_page?: number;
}

interface TextRun {
  x: number;
  y: number;
  size: number;
  font: string;
  text: string;
  color: number[];
}

interface DrawShape {
  kind: string;
  x: number;
  y: number;
  w?: number;
  h?: number;
  x2?: number;
  y2?: number;
  color: number[];
  line_width: number;
}

interface PageDetail {
  ok: boolean;
  error?: string;
  index: number;
  width: number;
  height: number;
  rotation: number;
  crop: number[];
  texts: TextRun[];
  shapes: DrawShape[];
  text_lines: number;
  content_bytes: number;
}

interface SearchHit {
  page: number;
  offset: number;
  line: string;
  match_start: number;
  match_len: number;
}

interface SearchResult {
  ok: boolean;
  error?: string;
  query: string;
  hits: SearchHit[];
  count: number;
}

interface SaveResponse {
  ok: boolean;
  error?: string;
  path?: string;
  bytes?: number;
  name?: string;
}

@Entry
@Component
struct Index {
  @State versionLine: string = '';
  @State status: string = '';
  @State docName: string = '';
  @State docBytes: number = 0;
  @State pageCount: number = 0;
  @State pages: PageSummary[] = [];
  @State bookmarks: OutlineItem[] = [];
  @State fonts: FontItem[] = [];
  @State reachable: number = 0;
  @State trailerKeys: string = '';
  @State textTotal: number = 0;
  @State textRuns: number = 0;
  @State drawOps: number = 0;
  @State infoTitle: string = '';
  @State infoAuthor: string = '';
  @State infoProducer: string = '';
  @State currentPage: number = 0;
  @State pageW: number = 612;
  @State pageH: number = 792;
  @State pageRotation: number = 0;
  @State pageLines: number = 0;
  @State pageText: string = '';
  @State tab: string = 'preview';
  @State hits: SearchHit[] = [];
  @State searchQuery: string = '';
  @State searchInfo: string = '';
  @State createTitle: string = 'My OpenHarmony Note';
  @State createAuthor: string = 'Azuma';
  @State createBody: string = 'This PDF is authored by the PDFCraft core bridge running on OpenHarmony.\n\nParagraphs are wrapped and written into real PDF content streams; then the bytes are parsed back with Document::open.';
  @State addPageText: string = 'Added Page\nThis page was appended to the loaded document.';

  private filesDir: string = '';
  private canvasReady: boolean = false;
  private pageDetail: PageDetail | null = null;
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
      const v = JSON.parse(pdf.version()) as VersionInfo;
      this.versionLine = `${v.bridge} ${v.version} · upstream ${v.upstream_tag} (${v.crates.join(', ')})`;
    } catch (e) {
      this.versionLine = 'version query failed';
    }
    this.loadDemo(0);
  }

  applyAnalysis(raw: string, note: string): void {
    try {
      const a = JSON.parse(raw) as Analysis;
      if (!a.ok) {
        this.status = 'error: ' + (a.error !== undefined ? a.error : '?');
        return;
      }
      this.docName = a.name;
      this.docBytes = a.bytes;
      this.pageCount = a.page_count;
      this.pages = a.pages;
      this.bookmarks = a.outline;
      this.fonts = a.fonts;
      this.reachable = a.objects.reachable;
      this.trailerKeys = a.objects.trailer_keys.join(', ');
      this.textTotal = a.text_total_chars;
      this.textRuns = a.text_runs;
      this.drawOps = a.draw_ops;
      this.infoTitle = a.info.title;
      this.infoAuthor = a.info.author;
      this.infoProducer = a.info.producer;
      this.hits = [];
      this.searchInfo = '';
      this.status = note + ` · ${a.page_count} pages, ${a.outline_count} bookmarks, ${a.font_count} font resources, ${a.objects.reachable} reachable objects, ${a.bytes} bytes`;
      this.selectPage(0);
    } catch (e) {
      this.status = 'analysis parse failed';
    }
  }

  loadDemo(kind: number): void {
    this.applyAnalysis(pdf.demo(kind), kind === 0 ? 'Authored + re-parsed "PDFCraft Field Guide"' : 'Authored + re-parsed "Quarterly Report"');
  }

  selectPage(i: number): void {
    if (i < 0 || i >= this.pages.length) {
      return;
    }
    this.currentPage = i;
    try {
      const d = JSON.parse(pdf.page(i)) as PageDetail;
      if (!d.ok) {
        this.status = 'page error: ' + (d.error !== undefined ? d.error : '?');
        return;
      }
      this.pageDetail = d;
      this.pageW = d.width > 0 ? d.width : 612;
      this.pageH = d.height > 0 ? d.height : 792;
      this.pageRotation = d.rotation;
      this.pageLines = d.text_lines;
      this.pageText = this.pages.length > i ? this.pages[i].text : '';
      this.draw();
    } catch (e) {
      this.status = 'page parse failed';
    }
  }

  runSearch(): void {
    const r = JSON.parse(pdf.search(this.searchQuery)) as SearchResult;
    if (!r.ok) {
      this.status = 'search error: ' + (r.error !== undefined ? r.error : '?');
      return;
    }
    this.hits = r.hits;
    this.searchInfo = `"${r.query}": ${r.count} hit(s) across ${this.pageCount} page(s)`;
    this.tab = 'search';
    if (r.hits.length > 0) {
      this.selectPage(r.hits[0].page);
    }
  }

  createDoc(): void {
    this.applyAnalysis(pdf.create(this.createTitle, this.createAuthor, this.createBody), 'Authored new PDF from the form (write_full + Document::open)');
  }

  addPage(): void {
    const before = this.pageCount;
    this.applyAnalysis(pdf.addPage(this.addPageText), `Appended page ${before + 1} (Document::add + /Pages Kids/Count + write_full)`);
  }

  saveDoc(): void {
    if (this.filesDir.length === 0) {
      this.status = 'filesDir unavailable; cannot save';
      return;
    }
    const name = this.docName.length > 0 ? this.docName : 'document';
    const path = this.filesDir + '/pdfcraft-' + name + '.pdf';
    const sr = JSON.parse(pdf.save(path)) as SaveResponse;
    if (!sr.ok) {
      this.status = 'save error: ' + (sr.error !== undefined ? sr.error : '?');
      return;
    }
    this.status = `Saved ${sr.bytes} bytes to ${sr.path}`;
  }

  loadFile(): void {
    if (this.filesDir.length === 0) {
      this.status = 'filesDir unavailable; cannot load';
      return;
    }
    const name = this.docName.length > 0 ? this.docName : 'document';
    const path = this.filesDir + '/pdfcraft-' + name + '.pdf';
    this.applyAnalysis(pdf.load(path), `Loaded ${path} with Document::open`);
  }

  rgbCss(c: number[]): string {
    if (c.length < 3) {
      return '#000000';
    }
    const hx = (v: number): string => {
      const n = Math.max(0, Math.min(255, Math.round(v * 255)));
      const s = n.toString(16);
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
      c.fillStyle = '#334155';
      c.fillRect(0, 0, cw, ch);
      const d = this.pageDetail;
      if (d === null) {
        return;
      }
      const s = Math.min(cw / this.pageW, ch / this.pageH);
      const ox = (cw - this.pageW * s) / 2;
      const oy = (ch - this.pageH * s) / 2;
      c.fillStyle = '#ffffff';
      c.fillRect(ox, oy, this.pageW * s, this.pageH * s);
      // clip to page
      c.save();
      c.beginPath();
      c.rect(ox, oy, this.pageW * s, this.pageH * s);
      c.clip();
      for (let i = 0; i < d.shapes.length; i++) {
        const sh = d.shapes[i];
        c.fillStyle = this.rgbCss(sh.color);
        c.strokeStyle = this.rgbCss(sh.color);
        c.lineWidth = Math.max(0.5, sh.line_width * s);
        if (sh.kind === 'rect-fill') {
          c.fillRect(ox + sh.x * s, oy + sh.y * s, (sh.w !== undefined ? sh.w : 0) * s, (sh.h !== undefined ? sh.h : 0) * s);
        } else if (sh.kind === 'rect-stroke') {
          c.strokeRect(ox + sh.x * s, oy + sh.y * s, (sh.w !== undefined ? sh.w : 0) * s, (sh.h !== undefined ? sh.h : 0) * s);
        } else if (sh.kind === 'line') {
          c.beginPath();
          c.moveTo(ox + sh.x * s, oy + sh.y * s);
          c.lineTo(ox + (sh.x2 !== undefined ? sh.x2 : sh.x) * s, oy + (sh.y2 !== undefined ? sh.y2 : sh.y) * s);
          c.stroke();
        }
      }
      for (let i = 0; i < d.texts.length; i++) {
        const t = d.texts[i];
        c.fillStyle = this.rgbCss(t.color);
        const fs = Math.max(3, t.size * s);
        c.font = `${fs}px sans-serif`;
        c.fillText(t.text, ox + t.x * s, oy + t.y * s);
      }
      c.restore();
      // page frame
      c.strokeStyle = '#94a3b8';
      c.lineWidth = 1;
      c.strokeRect(ox, oy, this.pageW * s, this.pageH * s);
    } catch (e) {
      // canvas not ready
    }
  }

  isTab(t: string): boolean {
    return this.tab === t;
  }

  isPage(i: number): boolean {
    return this.currentPage === i;
  }

  build() {
    Scroll() {
      Column({ space: 8 }) {
        Text('PDFCraft Core')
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

        Row({ space: 6 }) {
          Button('Field guide').fontSize(11).height(28).backgroundColor('#2563eb').onClick(() => { this.loadDemo(0); })
          Button('Report').fontSize(11).height(28).backgroundColor('#2563eb').onClick(() => { this.loadDemo(1); })
          Button('Save .pdf').fontSize(11).height(28).backgroundColor('#059669').onClick(() => { this.saveDoc(); })
          Button('Load .pdf').fontSize(11).height(28).backgroundColor('#059669').onClick(() => { this.loadFile(); })
        }.width('100%')

        Flex({ wrap: FlexWrap.Wrap }) {
          Text(`${this.pageCount} pages`).fontSize(11).fontColor('#0f172a').margin({ right: 10 })
          Text(`${this.destOutline()} bookmarks`).fontSize(11).fontColor('#0f172a').margin({ right: 10 })
          Text(`${this.fonts.length} fonts`).fontSize(11).fontColor('#0f172a').margin({ right: 10 })
          Text(`${this.reachable} objects`).fontSize(11).fontColor('#0f172a').margin({ right: 10 })
          Text(`${this.textTotal} chars`).fontSize(11).fontColor('#0f172a').margin({ right: 10 })
          Text(`${this.docBytes} bytes`).fontSize(11).fontColor('#0f172a')
        }.width('100%')

        // page strip
        Scroll() {
          Row({ space: 6 }) {
            ForEach(this.pages, (p: PageSummary, i: number) => {
              Column({ space: 2 }) {
                Text(p.label).fontSize(16).fontWeight(FontWeight.Bold).fontColor('#1e293b')
                Text(`${Math.round(p.width)}×${Math.round(p.height)}`).fontSize(8).fontColor('#64748b')
                Text(`${p.text_chars} ch`).fontSize(8).fontColor('#64748b')
              }
              .width(64)
              .height(64)
              .justifyContent(FlexAlign.Center)
              .backgroundColor('#ffffff')
              .borderRadius(6)
              .border({ width: this.isPage(i) ? 2 : 1, color: this.isPage(i) ? '#2563eb' : '#94a3b8' })
              .onClick(() => { this.selectPage(i); })
            }, (p: PageSummary, i: number) => `${p.index}-${p.text_chars}`)
          }
        }
        .scrollable(ScrollDirection.Horizontal)
        .width('100%')
        .height(70)

        // tabs
        Row({ space: 6 }) {
          Button('Preview').fontSize(11).height(28).backgroundColor(this.isTab('preview') ? '#2563eb' : '#9ca3af').onClick(() => { this.tab = 'preview'; this.draw(); })
          Button('Text').fontSize(11).height(28).backgroundColor(this.isTab('text') ? '#2563eb' : '#9ca3af').onClick(() => { this.tab = 'text'; })
          Button('Outline').fontSize(11).height(28).backgroundColor(this.isTab('outline') ? '#2563eb' : '#9ca3af').onClick(() => { this.tab = 'outline'; })
          Button('Fonts').fontSize(11).height(28).backgroundColor(this.isTab('fonts') ? '#2563eb' : '#9ca3af').onClick(() => { this.tab = 'fonts'; })
          Button('Objects').fontSize(11).height(28).backgroundColor(this.isTab('objects') ? '#2563eb' : '#9ca3af').onClick(() => { this.tab = 'objects'; })
          Button('Search').fontSize(11).height(28).backgroundColor(this.isTab('search') ? '#2563eb' : '#9ca3af').onClick(() => { this.tab = 'search'; })
        }.width('100%')

        if (this.tab === 'preview') {
          Canvas(this.ctx)
            .width(340)
            .height(440)
            .backgroundColor('#334155')
            .borderRadius(6)
            .onReady(() => {
              this.canvasReady = true;
              this.draw();
            })
          Text(`Page ${this.currentPage + 1}: ${Math.round(this.pageW)}×${Math.round(this.pageH)} pt · rotation ${this.pageRotation}° · ${this.pageLines} text lines`)
            .fontSize(11).fontColor('#334155').width('100%')
        }

        if (this.tab === 'text') {
          Text(`Extracted text (page ${this.currentPage + 1}) — content-stream tokenizer over decoded /Contents`).fontSize(12).fontWeight(FontWeight.Medium).width('100%')
          Text(this.pageText).fontSize(11).fontColor('#111827').width('100%').padding(8).backgroundColor('#ffffff').borderRadius(6)
        }

        if (this.tab === 'outline') {
          Text(`Outlines (/Outlines bookmark tree, ${this.bookmarks.length} entries)`).fontSize(12).fontWeight(FontWeight.Medium).width('100%')
          ForEach(this.bookmarks, (o: OutlineItem, i: number) => {
            Row({ space: 6 }) {
              Text(o.depth > 0 ? '  ↳ ' + o.title : o.title).fontSize(12).fontColor('#0f172a').layoutWeight(1)
              Text(o.page >= 0 ? `p.${o.page + 1}` : 'no dest').fontSize(10).fontColor('#64748b')
            }
            .width('100%')
            .padding(6)
            .backgroundColor('#ffffff')
            .borderRadius(6)
            .onClick(() => {
              if (o.page >= 0) {
                this.selectPage(o.page);
                this.tab = 'preview';
              }
            })
          }, (o: OutlineItem, i: number) => `${i}-${o.title}`)
        }

        if (this.tab === 'fonts') {
          Text(`Font resources (/Resources /Font per page, ${this.fonts.length} entries)`).fontSize(12).fontWeight(FontWeight.Medium).width('100%')
          ForEach(this.fonts, (f: FontItem, i: number) => {
            Column({ space: 2 }) {
              Text(`${f.resource}: ${f.base_font}`).fontSize(12).fontColor('#0f172a').width('100%')
              Text(`page ${f.page + 1} · ${f.subtype} · encoding ${f.encoding.length > 0 ? f.encoding : '(none)'}${f.to_unicode ? ' · ToUnicode' : ''}`).fontSize(10).fontColor('#64748b').width('100%')
            }
            .width('100%')
            .padding(6)
            .backgroundColor('#ffffff')
            .borderRadius(6)
          }, (f: FontItem, i: number) => `${i}-${f.resource}`)
        }

        if (this.tab === 'objects') {
          Text('Document object graph (craft-pdf cos layer)').fontSize(12).fontWeight(FontWeight.Medium).width('100%')
          Text(`name: ${this.docName}\nfile bytes: ${this.docBytes}\nreachable objects: ${this.reachable}\ntrailer keys: ${this.trailerKeys}\ntext runs: ${this.textRuns}\ndraw ops: ${this.drawOps}\nInfo /Title: ${this.infoTitle}\nInfo /Author: ${this.infoAuthor}\nInfo /Producer: ${this.infoProducer}`)
            .fontSize(11).fontColor('#111827').width('100%').padding(8).backgroundColor('#ffffff').borderRadius(6)
        }

        if (this.tab === 'search') {
          Row({ space: 6 }) {
            TextInput({ text: this.searchQuery, placeholder: 'search text across pages' }).fontSize(13).layoutWeight(1)
              .onChange((v: string) => { this.searchQuery = v; })
            Button('Find').fontSize(12).height(30).backgroundColor('#d97706').onClick(() => { this.runSearch(); })
          }.width('100%')
          Text(this.searchInfo).fontSize(11).fontColor('#b45309').width('100%')
          ForEach(this.hits, (h: SearchHit, i: number) => {
            Column({ space: 2 }) {
              Text(`page ${h.page + 1} · offset ${h.offset} · ${h.match_len} chars`).fontSize(10).fontColor('#b45309').width('100%')
              Text(h.line).fontSize(11).fontColor('#111827').width('100%')
            }
            .width('100%')
            .padding(6)
            .backgroundColor('#fffbeb')
            .borderRadius(6)
            .onClick(() => { this.selectPage(h.page); this.tab = 'preview'; })
          }, (h: SearchHit, i: number) => `${i}-${h.page}-${h.offset}`)
        }

        // authoring
        Text('Create a new PDF (Document::new_empty + font objects + content streams + write_full)').fontSize(12).fontWeight(FontWeight.Medium).width('100%')
        TextInput({ text: this.createTitle, placeholder: 'title' }).fontSize(12).width('100%').onChange((v: string) => { this.createTitle = v; })
        TextInput({ text: this.createAuthor, placeholder: 'author' }).fontSize(12).width('100%').onChange((v: string) => { this.createAuthor = v; })
        TextInput({ text: this.createBody, placeholder: 'body text (blank line separates paragraphs)' }).fontSize(12).width('100%').onChange((v: string) => { this.createBody = v; })
        Row({ space: 8 }) {
          Button('Create PDF').fontSize(12).height(30).backgroundColor('#7c3aed').onClick(() => { this.createDoc(); })
          Button('Add page').fontSize(12).height(30).backgroundColor('#7c3aed').onClick(() => { this.addPage(); })
        }.width('100%')
        TextInput({ text: this.addPageText, placeholder: 'text for appended page' }).fontSize(12).width('100%').onChange((v: string) => { this.addPageText = v; })

        Text('Limitation: this ArkUI workbench drives the real pdfcraft-cos object layer and pdfcraft-model page tree through C ABI -> NAPI; text extraction uses a single-byte (WinAnsi) content-stream interpreter, so CID/ToUnicode fonts show raw bytes; the egui desktop UI is not included. Files stay in the ability filesDir.')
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

  destOutline(): number {
    return this.bookmarks.length;
  }
}
