import wc from 'libwordcraft.so';
import common from '@ohos.app.ability.common';

interface VersionInfo {
  ok: boolean;
  bridge: string;
  version: string;
  upstream_tag: string;
  upstream_commit: string;
  crates: string[];
}

interface GalleryStyle {
  id: string;
  name: string;
}

interface BlockView {
  index: number;
  kind: string;
  style: string;
  style_name: string;
  align: string;
  text: string;
  words: number;
  chars: number;
  runs: number;
  bold: number;
  italic: number;
  underline: number;
  heading: boolean;
  level: number;
  row_count?: number;
  cols?: number;
}

interface Outline {
  blocks: BlockView[];
  block_count: number;
  paragraph_count: number;
  word_count: number;
  chars: number;
  chars_no_spaces: number;
  gallery: GalleryStyle[];
}

interface DocResponse {
  ok: boolean;
  error?: string;
  doc?: string;
  outline?: Outline;
}

interface SearchMatch {
  block: number;
  start: number;
  end: number;
  text: string;
  word_index: number;
}

interface SearchResponse {
  ok: boolean;
  error?: string;
  query: string;
  count: number;
  matches: SearchMatch[];
}

interface SaveResponse {
  ok: boolean;
  error?: string;
  path?: string;
  bytes?: number;
  words?: number;
}

@Entry
@Component
struct Index {
  @State versionLine: string = '';
  @State docJson: string = '';
  @State blocks: BlockView[] = [];
  @State gallery: GalleryStyle[] = [];
  @State selected: number = 0;
  @State rev: number = 0;
  @State status: string = '';
  @State totalWords: number = 0;
  @State totalChars: number = 0;
  @State totalCharsNoSpaces: number = 0;
  @State paragraphCount: number = 0;
  @State blockCount: number = 0;

  @State insertKind: string = 'para';
  @State insertText: string = '';
  @State searchQuery: string = '';
  @State matches: SearchMatch[] = [];

  private filesDir: string = '';
  private docFile: string = 'wordcraft-document.json';

  aboutToAppear(): void {
    try {
      const ctx = getContext(this) as common.UIAbilityContext;
      this.filesDir = ctx.filesDir;
    } catch (e) {
      this.filesDir = '';
    }
    try {
      const v = JSON.parse(wc.version()) as VersionInfo;
      this.versionLine = `${v.bridge} ${v.version} · upstream ${v.upstream_tag} (${v.crates.join(', ')})`;
    } catch (e) {
      this.versionLine = 'version query failed';
    }
    this.newDoc();
  }

  applyResponse(raw: string): void {
    const r = JSON.parse(raw) as DocResponse;
    if (!r.ok) {
      this.status = 'error: ' + (r.error !== undefined ? r.error : '?');
      return;
    }
    if (r.doc !== undefined) {
      this.docJson = r.doc;
    }
    const o = r.outline;
    if (o !== undefined) {
      this.blocks = o.blocks;
      this.gallery = o.gallery;
      this.totalWords = o.word_count;
      this.totalChars = o.chars;
      this.totalCharsNoSpaces = o.chars_no_spaces;
      this.paragraphCount = o.paragraph_count;
      this.blockCount = o.block_count;
      if (this.selected >= this.blocks.length) {
        this.selected = Math.max(0, this.blocks.length - 1);
      }
      this.rev = this.rev + 1;
    }
  }

  newDoc(): void {
    try {
      this.selected = 0;
      this.matches = [];
      this.searchQuery = '';
      this.status = 'new sample document from the Rust core';
      this.applyResponse(wc.newDoc());
    } catch (e) {
      this.status = 'NAPI newDoc failed';
    }
  }

  currentBlock(): BlockView | undefined {
    if (this.selected >= 0 && this.selected < this.blocks.length) {
      return this.blocks[this.selected];
    }
    return undefined;
  }

  setStyle(styleId: string): void {
    try {
      this.status = `set style ${styleId} on block ${this.selected}`;
      this.applyResponse(wc.setStyle(this.docJson, this.selected, styleId));
    } catch (e) {
      this.status = 'NAPI setStyle failed';
    }
  }

  toggleFormat(bold: number, italic: number, underline: number): void {
    try {
      this.applyResponse(wc.format(this.docJson, this.selected, bold, italic, underline));
    } catch (e) {
      this.status = 'NAPI format failed';
    }
  }

  setAlign(align: string): void {
    try {
      this.applyResponse(wc.align(this.docJson, this.selected, align));
    } catch (e) {
      this.status = 'NAPI align failed';
    }
  }

  insertBlock(): void {
    try {
      let text = this.insertText;
      if (text.length === 0) {
        if (this.insertKind === 'table') {
          text = 'Feature|Upstream API;Outline|Document::para_paths;Search|Paragraph::plain_text';
        } else {
          text = 'New paragraph from the ArkUI editor';
        }
      }
      const at = Math.min(this.blocks.length, this.selected + 1);
      const r = JSON.parse(wc.insert(this.docJson, at, this.insertKind, text)) as DocResponse;
      this.applyResponse(JSON.stringify(r));
      if (r.ok) {
        this.selected = at;
        this.insertText = '';
        this.status = `inserted ${this.insertKind} at block ${at}`;
      }
    } catch (e) {
      this.status = 'NAPI insert failed';
    }
  }

  deleteBlock(index: number): void {
    try {
      const r = JSON.parse(wc.deleteBlock(this.docJson, index)) as DocResponse;
      this.applyResponse(JSON.stringify(r));
      if (r.ok) {
        this.status = `removed block ${index}`;
      }
    } catch (e) {
      this.status = 'NAPI delete failed';
    }
  }

  refreshOutline(): void {
    try {
      this.applyResponse(wc.outline(this.docJson));
    } catch (e) {
      this.status = 'NAPI outline failed';
    }
  }

  runSearch(): void {
    try {
      const r = JSON.parse(wc.search(this.docJson, this.searchQuery)) as SearchResponse;
      if (!r.ok) {
        this.status = 'search error: ' + (r.error !== undefined ? r.error : '?');
        return;
      }
      this.matches = r.matches;
      this.status = `${r.count} match(es) for "${r.query}"`;
      this.rev = this.rev + 1;
    } catch (e) {
      this.status = 'NAPI search failed';
    }
  }

  clearSearch(): void {
    this.searchQuery = '';
    this.matches = [];
    this.status = 'search cleared';
    this.rev = this.rev + 1;
  }

  matchCountFor(index: number): number {
    let n = 0;
    for (let i = 0; i < this.matches.length; i++) {
      if (this.matches[i].block === index) {
        n = n + 1;
      }
    }
    return n;
  }

  previewText(item: BlockView): string {
    if (item.kind === 'table') {
      return `[Table ${item.row_count ?? 0}×${item.cols ?? 0}] ${item.text}`;
    }
    return item.text.length > 0 ? item.text : '(empty paragraph)';
  }

  snippet(m: SearchMatch): string {
    const b = this.blockText(m.block);
    const from = Math.max(0, m.start - 18);
    const to = Math.min(b.length, m.end + 18);
    const head = from > 0 ? '…' : '';
    const tail = to < b.length ? '…' : '';
    return head + b.substring(from, to) + tail;
  }

  blockText(index: number): string {
    if (index >= 0 && index < this.blocks.length) {
      return this.blocks[index].text;
    }
    return '';
  }

  saveDoc(): void {
    if (this.filesDir.length === 0) {
      this.status = 'filesDir unavailable; cannot save';
      return;
    }
    try {
      const path = this.filesDir + '/' + this.docFile;
      const r = JSON.parse(wc.save(this.docJson, path)) as SaveResponse;
      if (r.ok) {
        this.status = `saved ${r.bytes ?? 0} bytes to ${path}`;
      } else {
        this.status = 'save error: ' + (r.error !== undefined ? r.error : '?');
      }
    } catch (e) {
      this.status = 'NAPI save failed';
    }
  }

  loadDoc(): void {
    if (this.filesDir.length === 0) {
      this.status = 'filesDir unavailable; cannot load';
      return;
    }
    try {
      const path = this.filesDir + '/' + this.docFile;
      const r = JSON.parse(wc.load(path)) as DocResponse;
      if (r.ok) {
        this.applyResponse(JSON.stringify(r));
        this.matches = [];
        this.selected = 0;
        this.status = `loaded document from ${path}`;
      } else {
        this.status = 'load error: ' + (r.error !== undefined ? r.error : '?');
      }
    } catch (e) {
      this.status = 'NAPI load failed';
    }
  }

  isBoldOn(): boolean {
    const b = this.currentBlock();
    return b !== undefined && b.bold === 1;
  }

  isItalicOn(): boolean {
    const b = this.currentBlock();
    return b !== undefined && b.italic === 1;
  }

  isUnderlineOn(): boolean {
    const b = this.currentBlock();
    return b !== undefined && b.underline === 1;
  }

  isAlignOn(a: string): boolean {
    const b = this.currentBlock();
    return b !== undefined && b.align === a;
  }

  isStyleOn(id: string): boolean {
    const b = this.currentBlock();
    return b !== undefined && b.style === id;
  }

  blockBorderColor(item: BlockView): string {
    if (item.index === this.selected) {
      return '#2563eb';
    }
    if (this.matchCountFor(item.index) > 0) {
      return '#f59e0b';
    }
    return '#e5e7eb';
  }

  blockBgColor(item: BlockView): string {
    if (item.index === this.selected) {
      return '#eff6ff';
    }
    if (this.matchCountFor(item.index) > 0) {
      return '#fffbeb';
    }
    return '#ffffff';
  }

  build() {
    Scroll() {
      Column({ space: 8 }) {
        Text('WordCraft Core')
          .fontSize(26)
          .fontWeight(FontWeight.Bold)
          .width('100%')
        Text(this.versionLine)
          .fontSize(11)
          .fontColor('#555555')
          .width('100%')

        // document statistics from Document::word_count / count_chars
        Flex({ wrap: FlexWrap.Wrap }) {
          Text(`${this.totalWords} words`).fontSize(12).fontColor('#0f172a').margin({ right: 10 })
          Text(`${this.totalChars} chars`).fontSize(12).fontColor('#0f172a').margin({ right: 10 })
          Text(`${this.totalCharsNoSpaces} no-space`).fontSize(12).fontColor('#0f172a').margin({ right: 10 })
          Text(`${this.paragraphCount} paragraphs`).fontSize(12).fontColor('#0f172a').margin({ right: 10 })
          Text(`${this.blockCount} blocks`).fontSize(12).fontColor('#0f172a')
        }.width('100%')

        Row({ space: 8 }) {
          Button('New doc').fontSize(13).onClick(() => { this.newDoc(); })
          Button('Refresh').fontSize(13).backgroundColor('#6b7280').onClick(() => { this.refreshOutline(); })
          Button('Save').fontSize(13).backgroundColor('#059669').onClick(() => { this.saveDoc(); })
          Button('Load').fontSize(13).backgroundColor('#059669').onClick(() => { this.loadDoc(); })
        }.width('100%')

        Text(`Selected block: #${this.selected}`)
          .fontSize(13)
          .fontWeight(FontWeight.Medium)
          .width('100%')

        // paragraph styles from the document's style sheet (StyleSheet::get validation in Rust)
        Text('Paragraph style (Document::format_paragraphs / style id)').fontSize(12).fontColor('#374151').width('100%')
        Flex({ wrap: FlexWrap.Wrap }) {
          ForEach(this.gallery, (g: GalleryStyle) => {
            Button(g.name)
              .fontSize(12)
              .height(30)
              .margin({ right: 6, bottom: 4 })
              .backgroundColor(this.isStyleOn(g.id) ? '#2563eb' : '#9ca3af')
              .onClick(() => { this.setStyle(g.id); })
          }, (g: GalleryStyle) => g.id)
        }.width('100%')

        // character formatting via Document::format_range
        Text('Character formatting (Document::format_range on the selected paragraph)').fontSize(12).fontColor('#374151').width('100%')
        Row({ space: 8 }) {
          Button('Bold').fontSize(13).fontWeight(FontWeight.Bold)
            .backgroundColor(this.isBoldOn() ? '#2563eb' : '#9ca3af')
            .onClick(() => { this.toggleFormat(this.isBoldOn() ? 0 : 1, -1, -1); })
          Button('Italic').fontSize(13).fontStyle(FontStyle.Italic)
            .backgroundColor(this.isItalicOn() ? '#2563eb' : '#9ca3af')
            .onClick(() => { this.toggleFormat(-1, this.isItalicOn() ? 0 : 1, -1); })
          Button('Underline').fontSize(13)
            .backgroundColor(this.isUnderlineOn() ? '#2563eb' : '#9ca3af')
            .onClick(() => { this.toggleFormat(-1, -1, this.isUnderlineOn() ? 0 : 1); })
        }.width('100%')

        Row({ space: 6 }) {
          Button('Left').fontSize(12).height(28).backgroundColor(this.isAlignOn('left') ? '#2563eb' : '#9ca3af')
            .onClick(() => { this.setAlign('left'); })
          Button('Center').fontSize(12).height(28).backgroundColor(this.isAlignOn('center') ? '#2563eb' : '#9ca3af')
            .onClick(() => { this.setAlign('center'); })
          Button('Right').fontSize(12).height(28).backgroundColor(this.isAlignOn('right') ? '#2563eb' : '#9ca3af')
            .onClick(() => { this.setAlign('right'); })
          Button('Justify').fontSize(12).height(28).backgroundColor(this.isAlignOn('justify') ? '#2563eb' : '#9ca3af')
            .onClick(() => { this.setAlign('justify'); })
        }.width('100%')

        // insert blocks through Document::insert_block
        Text('Insert block after selection (Document::insert_block)').fontSize(12).fontColor('#374151').width('100%')
        Row({ space: 6 }) {
          Button('Para').fontSize(12).height(28).backgroundColor(this.insertKind === 'para' ? '#2563eb' : '#9ca3af')
            .onClick(() => { this.insertKind = 'para'; })
          Button('H1').fontSize(12).height(28).backgroundColor(this.insertKind === 'heading1' ? '#2563eb' : '#9ca3af')
            .onClick(() => { this.insertKind = 'heading1'; })
          Button('H2').fontSize(12).height(28).backgroundColor(this.insertKind === 'heading2' ? '#2563eb' : '#9ca3af')
            .onClick(() => { this.insertKind = 'heading2'; })
          Button('Quote').fontSize(12).height(28).backgroundColor(this.insertKind === 'quote' ? '#2563eb' : '#9ca3af')
            .onClick(() => { this.insertKind = 'quote'; })
          Button('Table').fontSize(12).height(28).backgroundColor(this.insertKind === 'table' ? '#2563eb' : '#9ca3af')
            .onClick(() => { this.insertKind = 'table'; })
        }.width('100%')
        Row({ space: 8 }) {
          TextInput({ text: this.insertText, placeholder: 'text (table: a|b;c|d)' })
            .fontSize(13)
            .layoutWeight(1)
            .onChange((v: string) => { this.insertText = v; })
          Button('Insert').fontSize(13).onClick(() => { this.insertBlock(); })
        }.width('100%')

        // search in document (wc_search -> Paragraph::plain_text byte offsets)
        Row({ space: 8 }) {
          TextInput({ text: this.searchQuery, placeholder: 'search in document' })
            .fontSize(13)
            .layoutWeight(1)
            .onChange((v: string) => { this.searchQuery = v; })
          Button('Search').fontSize(13).backgroundColor('#d97706').onClick(() => { this.runSearch(); })
          Button('Clear').fontSize(13).backgroundColor('#9ca3af').onClick(() => { this.clearSearch(); })
        }.width('100%')

        if (this.matches.length > 0) {
          Column({ space: 4 }) {
            ForEach(this.matches, (m: SearchMatch, i: number) => {
              Text(`¶${m.block} @${m.start}-${m.end} “${m.text}”  ${this.snippet(m)}`)
                .fontSize(12)
                .fontColor('#92400e')
                .width('100%')
                .onClick(() => { this.selected = m.block; this.rev = this.rev + 1; })
            }, (m: SearchMatch, i: number) => `${this.rev}-m-${i}`)
          }.width('100%').padding(8).backgroundColor('#fef3c7').borderRadius(8)
        }

        Text(this.status).fontSize(12).fontColor('#1d4ed8').width('100%')

        // outline list (one card per Document body block)
        Column({ space: 6 }) {
          ForEach(this.blocks, (item: BlockView, idx: number) => {
            Row({ space: 8 }) {
              Column({ space: 2 }) {
                Row({ space: 6 }) {
                  Text(`#${item.index}`).fontSize(11).fontColor('#6b7280')
                  Text(item.style_name).fontSize(11).fontColor('#7c3aed')
                  if (item.kind === 'table') {
                    Text('TABLE').fontSize(10).fontColor('#ffffff').backgroundColor('#0f766e').padding({ left: 4, right: 4 })
                  }
                  if (item.heading) {
                    Text(`H${item.level}`).fontSize(10).fontColor('#ffffff').backgroundColor('#1d4ed8').padding({ left: 4, right: 4 })
                  }
                  Text(`${item.words}w/${item.chars}c`).fontSize(11).fontColor('#6b7280')
                  if (this.matchCountFor(item.index) > 0) {
                    Text(`${this.matchCountFor(item.index)} match`).fontSize(10).fontColor('#ffffff').backgroundColor('#d97706').padding({ left: 4, right: 4 })
                  }
                }
                Text(this.previewText(item))
                  .fontSize(item.heading ? 16 : 13)
                  .fontWeight(item.bold === 1 ? FontWeight.Bold : (item.heading ? FontWeight.Medium : FontWeight.Normal))
                  .fontStyle(item.italic === 1 ? FontStyle.Italic : FontStyle.Normal)
                  .decoration({ type: item.underline === 1 ? TextDecorationType.Underline : TextDecorationType.None })
                  .textAlign(item.align === 'center' ? TextAlign.Center : (item.align === 'right' ? TextAlign.End : TextAlign.Start))
                  .width('100%')
                  .maxLines(4)
              }.layoutWeight(1).alignItems(HorizontalAlign.Start)
              Button('Del').fontSize(11).height(26).backgroundColor('#dc2626')
                .onClick(() => { this.deleteBlock(item.index); })
            }
            .width('100%')
            .padding(8)
            .borderRadius(8)
            .border({ width: item.index === this.selected ? 2 : 1, color: this.blockBorderColor(item) })
            .backgroundColor(this.blockBgColor(item))
            .onClick(() => { this.selected = item.index; this.rev = this.rev + 1; })
          }, (item: BlockView, idx: number) => `${this.rev}-${idx}`)
        }.width('100%')

        Text('Limitation: this ArkUI page drives the real wordcraft-doc model (insert/format/search/save); the upstream egui desktop UI is not included. Save/load uses the ability filesDir as JSON.')
          .fontSize(11)
          .fontColor('#6b7280')
          .width('100%')
      }
      .padding(16)
      .width('100%')
    }
    .width('100%')
    .height('100%')
    .backgroundColor('#ffffff')
  }
}
