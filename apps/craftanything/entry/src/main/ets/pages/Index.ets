import ca from 'libcraftanything.so';

interface VersionInfo {
  ok: boolean;
  bridge: string;
  version: string;
  upstream_tag: string;
  upstream_commit: string;
  crates: string[];
}

interface TargetInfo {
  id: string;
  label: string;
  size: number;
  sha256?: string;
}

interface TargetsResp {
  ok: boolean;
  targets: TargetInfo[];
  wasm_canonical: string;
}

interface GlueInfo {
  wasm_references: string[];
  matched_imports: string[];
  mentions_instantiate: boolean;
}

interface ValidationInfo {
  valid: boolean;
  error: string | null;
  offset: number | null;
}

interface SectionInfo {
  id: number;
  name: string;
  offset: number;
  size: number;
}

interface ExportInfo {
  name: string;
  kind: string;
  index: number;
}

interface FuncInfo {
  index: number;
  signature: string;
  body_size: number;
  locals: number;
  exported_as: string[];
}

interface ReportLite {
  encoding?: string;
  version?: number;
  size?: number;
  types?: number;
  data_segments?: number;
  sections?: SectionInfo[];
  exports?: ExportInfo[];
  functions?: FuncInfo[];
  json_bytes?: number;
  data_offset?: number;
}

interface EvidenceRec {
  id: string;
  operation: string;
  summary: string;
  confidence: string;
  authority: string;
  carries_target_content: boolean;
}

interface FileItem {
  path: string;
  size: number;
  unpacked: boolean;
  executable: boolean;
  preview: string;
}

interface InspectResp {
  ok: boolean;
  error?: string;
  target: string;
  name: string;
  broken: boolean;
  size: number;
  human_size: string;
  sha256: string;
  parse_ok: boolean;
  report?: ReportLite;
  validation?: ValidationInfo;
  wat?: string;
  wat_truncated?: boolean;
  glue?: GlueInfo;
  glue_source?: string;
  files?: FileItem[];
  evidence: EvidenceRec;
  evidence_verified: boolean;
}

interface InspectReq {
  target: string;
}

@Entry
@Component
struct Index {
  @State versionLine: string = '';
  @State status: string = 'ready';
  @State targets: TargetInfo[] = [];
  @State selId: string = 'wasm';
  @State selLabel: string = 'WebAssembly demo module';
  @State metaLines: string[] = [];
  @State evId: string = '';
  @State evOp: string = '';
  @State evSummary: string = '';
  @State evConf: string = '';
  @State evAuth: string = '';
  @State evVerified: boolean = false;
  @State evContent: boolean = false;
  @State watText: string = '';
  @State watTruncated: boolean = false;
  @State glueRefs: string[] = [];
  @State glueMatched: string[] = [];
  @State glueInstantiate: boolean = false;
  @State files: FileItem[] = [];
  @State barNames: string[] = [];
  @State barSizes: number[] = [];
  @State evJsonText: string = '';

  private canvasReady: boolean = false;
  private settings: RenderingContextSettings = new RenderingContextSettings(true);
  private ctx: CanvasRenderingContext2D = new CanvasRenderingContext2D(this.settings);

  aboutToAppear(): void {
    try {
      const v = JSON.parse(ca.version()) as VersionInfo;
      this.versionLine = `${v.bridge} ${v.version} · upstream ${v.upstream_tag} @ ${v.upstream_commit.substring(0, 10)} (${v.crates.join(', ')})`;
    } catch (e) {
      this.versionLine = 'version query failed';
    }
    try {
      const t = JSON.parse(ca.targets()) as TargetsResp;
      this.targets = t.targets;
      this.status = `ready · canonical_json check: ${t.wasm_canonical}`;
    } catch (e) {
      this.status = 'targets failed';
    }
    this.inspectNow();
  }

  private inspectNow(): void {
    try {
      const req: InspectReq = { target: this.selId };
      const r = JSON.parse(ca.inspect(JSON.stringify(req))) as InspectResp;
      if (!r.ok) {
        this.status = 'inspect error: ' + (r.error !== undefined ? r.error : 'unknown');
        return;
      }
      const ev = r.evidence;
      this.evId = ev.id;
      this.evOp = ev.operation;
      this.evSummary = ev.summary;
      this.evConf = ev.confidence;
      this.evAuth = ev.authority;
      this.evVerified = r.evidence_verified;
      this.evContent = ev.carries_target_content;
      this.evJsonText = JSON.stringify(ev).substring(0, 900);

      const meta: string[] = [];
      meta.push(`target ${r.name} · ${r.human_size} (${r.size} bytes) · sha256 ${r.sha256.substring(0, 24)}…`);
      meta.push(`parser: ${r.parse_ok ? 'accepted' : 'rejected'}${r.broken ? ' (deliberately broken sample)' : ''} · evidence.verify()=${r.evidence_verified}`);
      if (r.validation !== undefined) {
        const v = r.validation;
        meta.push(`wasm validator: valid=${v.valid}${v.error !== null ? ' — ' + v.error : ''}${v.offset !== null ? ' @' + v.offset : ''}`);
      }
      const names: string[] = [];
      const sizes: number[] = [];
      const rep = r.report;
      if (rep !== undefined) {
        if (rep.encoding !== undefined) {
          meta.push(`module encoding=${rep.encoding} version=${rep.version} types=${rep.types} data_segments=${rep.data_segments}`);
          const secs = rep.sections;
          if (secs !== undefined) {
            meta.push(`sections: ${secs.length} · exports: ${(rep.exports !== undefined ? rep.exports.length : 0)} · functions: ${(rep.functions !== undefined ? rep.functions.length : 0)}`);
            for (let i = 0; i < secs.length && i < 12; i++) {
              names.push(secs[i].name.length > 0 ? secs[i].name : `sec${secs[i].id}`);
              sizes.push(secs[i].size);
            }
          }
        }
        if (rep.json_bytes !== undefined) {
          meta.push(`asar header JSON=${rep.json_bytes} bytes · data_offset=${rep.data_offset}`);
        }
      }
      this.metaLines = meta;

      // WAT (craft_wasm::to_wat through formats::wasm)
      let wat = '';
      if (r.wat !== undefined) {
        wat = r.wat;
      }
      this.watTruncated = r.wat_truncated === true;
      this.watText = wat.length > 3600 ? wat.substring(0, 3600) + '\n…' : wat;

      // JS glue scan (craft_wasm::scan_glue)
      const refs: string[] = [];
      const matched: string[] = [];
      let inst = false;
      const g = r.glue;
      if (g !== undefined) {
        for (let i = 0; i < g.wasm_references.length; i++) {
          refs.push(g.wasm_references[i]);
        }
        for (let i = 0; i < g.matched_imports.length; i++) {
          matched.push(g.matched_imports[i]);
        }
        inst = g.mentions_instantiate;
      }
      this.glueRefs = refs;
      this.glueMatched = matched;
      this.glueInstantiate = inst;

      // ASAR entries
      const fl: FileItem[] = [];
      if (r.files !== undefined) {
        for (let i = 0; i < r.files.length; i++) {
          fl.push(r.files[i]);
        }
      }
      this.files = fl;
      if (fl.length > 0 && names.length === 0) {
        for (let i = 0; i < fl.length && i < 12; i++) {
          names.push(fl[i].path);
          sizes.push(fl[i].size);
        }
      }
      this.barNames = names;
      this.barSizes = sizes;
      this.status = r.parse_ok ? 'inspect ok' : 'parser rejected the sample (error contract shown)';
      this.drawChart();
    } catch (e) {
      this.status = 'inspect call failed';
    }
  }

  private barColor(i: number): string {
    const m = i % 4;
    if (m === 0) {
      return '#38bdf8';
    }
    if (m === 1) {
      return '#a78bfa';
    }
    if (m === 2) {
      return '#f472b6';
    }
    return '#34d399';
  }

  private drawChart(): void {
    if (!this.canvasReady) {
      return;
    }
    try {
      const c = this.ctx;
      const cw = c.width;
      const ch = c.height;
      c.clearRect(0, 0, cw, ch);
      c.fillStyle = '#0f172a';
      c.fillRect(0, 0, cw, ch);
      let total = 0;
      for (let i = 0; i < this.barSizes.length; i++) {
        total += this.barSizes[i];
      }
      if (total <= 0) {
        c.fillStyle = '#94a3b8';
        c.font = '11px sans-serif';
        c.fillText('no parsed sections to draw', 10, ch / 2);
        return;
      }
      let x = 4;
      const usable = cw - 8;
      for (let i = 0; i < this.barSizes.length; i++) {
        const w = Math.max(2, this.barSizes[i] / total * usable);
        c.fillStyle = this.barColor(i);
        c.fillRect(x, 8, w, ch - 30);
        if (w > 34) {
          c.fillStyle = '#0f172a';
          c.font = '9px sans-serif';
          const nm = this.barNames[i];
          c.fillText(nm.length > 8 ? nm.substring(0, 8) : nm, x + 3, 22);
        }
        x += w;
        if (x > cw - 6) {
          break;
        }
      }
      c.fillStyle = '#cbd5e1';
      c.font = '9px sans-serif';
      c.fillText(`proportional byte map of ${this.barNames.length} parsed units (total ${total} bytes)`, 6, ch - 8);
    } catch (e) {
      this.status = 'chart draw failed';
    }
  }

  build() {
    Scroll() {
      Column({ space: 8 }) {
        Text('Craft Anything Core').fontSize(26).fontWeight(FontWeight.Bold).width('100%')
        Text('Target evidence bench · upstream craft-anything-formats + craft-anything-evidence').fontSize(11).fontColor('#475569').width('100%')
        Text(this.versionLine).fontSize(10).fontColor('#555555').width('100%')

        Text('Built-in targets (bytes authored in the bridge, parsed by upstream parsers)').fontSize(12).fontWeight(FontWeight.Medium).width('100%')
        Flex({ wrap: FlexWrap.Wrap }) {
          ForEach(this.targets, (t: TargetInfo) => {
            Button(t.label)
              .fontSize(10)
              .height(26)
              .margin({ right: 5, bottom: 5 })
              .padding({ left: 8, right: 8 })
              .backgroundColor(this.selId === t.id ? '#2563eb' : '#e2e8f0')
              .fontColor(this.selId === t.id ? '#ffffff' : '#1e293b')
              .onClick(() => {
                this.selId = t.id;
                this.selLabel = t.label;
                this.inspectNow();
              })
          })
        }.width('100%')
        Button('Inspect via upstream core').fontSize(12).height(32).backgroundColor('#059669').onClick(() => { this.inspectNow(); })
        Text(this.status).fontSize(11).fontColor('#0f766e').width('100%')

        // evidence card
        Text('Evidence record (craft_anything_evidence::EvidenceBuilder)').fontSize(12).fontWeight(FontWeight.Medium).width('100%')
        Column({ space: 3 }) {
          Text(`${this.evOp} · ${this.evConf} · ${this.evAuth} · verified=${this.evVerified} · carries_target_content=${this.evContent}`)
            .fontSize(10).fontColor('#1e293b').width('100%')
          Text(this.evId).fontSize(8).fontFamily('monospace').fontColor('#475569').width('100%')
          Text(this.evSummary).fontSize(11).fontColor('#111827').width('100%')
        }.width('100%').padding(8).backgroundColor('#f1f5f9').borderRadius(6)

        ForEach(this.metaLines, (line: string) => {
          Text(line).fontSize(10).fontColor('#334155').width('100%')
        })

        // parsed byte map
        Canvas(this.ctx)
          .width(340)
          .height(64)
          .backgroundColor('#0f172a')
          .borderRadius(6)
          .onReady(() => {
            this.canvasReady = true;
            this.drawChart();
          })

        // WAT listing
        if (this.watText.length > 0) {
          Text(`WAT listing (craft_wasm::to_wat)${this.watTruncated ? ' — truncated' : ''}`).fontSize(12).fontWeight(FontWeight.Medium).width('100%')
          Text(this.watText).fontSize(8).fontFamily('monospace').fontColor('#0f172a').width('100%').padding(6).backgroundColor('#eef2ff').borderRadius(6)
        }

        // glue scan
        if (this.glueRefs.length > 0 || this.glueMatched.length > 0 || this.glueInstantiate) {
          Text('JS glue scan (craft_wasm::scan_glue)').fontSize(12).fontWeight(FontWeight.Medium).width('100%')
          Text(`.wasm references: ${this.glueRefs.join(', ') || '(none)'} · matched imports: ${this.glueMatched.join(', ') || '(none)'} · mentions instantiate: ${this.glueInstantiate}`)
            .fontSize(10).fontColor('#334155').width('100%')
        }

        // ASAR entries
        if (this.files.length > 0) {
          Text(`ASAR entries (${this.files.length}) — asar::parse + asar::file_bytes`).fontSize(12).fontWeight(FontWeight.Medium).width('100%')
          ForEach(this.files, (f: FileItem) => {
            Column({ space: 2 }) {
              Text(`${f.path} · ${f.size} bytes${f.executable ? ' · executable' : ''}${f.unpacked ? ' · unpacked' : ''}`)
                .fontSize(10).fontWeight(FontWeight.Medium).fontColor('#111827').width('100%')
              Text(f.preview).fontSize(9).fontFamily('monospace').fontColor('#334155').width('100%')
            }.width('100%').padding(5).backgroundColor('#f8fafc').borderRadius(4)
          }, (f: FileItem) => `${f.path}-${f.size}`)
        }

        if (this.evJsonText.length > 0) {
          Text('Evidence JSON (prefix)').fontSize(11).fontWeight(FontWeight.Medium).width('100%')
          Text(this.evJsonText).fontSize(8).fontFamily('monospace').fontColor('#0f172a').width('100%').padding(6).backgroundColor('#f1f5f9').borderRadius(6)
        }

        Text('Limitation: ArkUI workbench driving the real upstream craft-anything-formats parsers and craft-anything-evidence records over built-in samples through C ABI -> NAPI. The desktop egui UI, AI planning/rebuild pipeline, disassembler, JS AST analysis and disk/network target access are not part of this port.')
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
