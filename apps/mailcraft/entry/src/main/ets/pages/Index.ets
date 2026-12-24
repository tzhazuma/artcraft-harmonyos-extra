import mc from 'libmailcraft.so';
import common from '@ohos.app.ability.common';

interface VersionInfo {
  ok: boolean;
  bridge: string;
  version: string;
  upstream_tag: string;
  upstream_commit: string;
  crates: string[];
}

interface Addr {
  name: string;
  email: string;
}

interface MailMessage {
  id: number;
  from: Addr;
  to: Addr[];
  subject: string;
  date: number;
  read: boolean;
  flag: string;
  importance: string;
  preview: string;
  attachments: number;
  raw: string;
}

interface SamplesResponse {
  ok: boolean;
  error?: string;
  messages: MailMessage[];
  count: number;
}

interface HeaderView {
  name: string;
  value: string;
}

interface AttachmentView {
  index: number;
  name: string;
  mime: string;
  size: number;
  inline: boolean;
  content_id: string;
  preview: string;
}

interface InspectResponse {
  ok: boolean;
  error?: string;
  from: Addr;
  to: Addr[];
  cc: Addr[];
  subject: string;
  date: number;
  message_id: string;
  headers: HeaderView[];
  body_text: string;
  body_html?: string;
  hidden_text: string;
  attachments: AttachmentView[];
  read: boolean;
  flag: string;
  importance: string;
  draft: boolean;
}

interface AttachmentResponse {
  ok: boolean;
  error?: string;
  path?: string;
  name?: string;
  mime?: string;
  size?: number;
}

interface ComposeResponse {
  ok: boolean;
  error?: string;
  eml?: string;
  size?: number;
  message_id?: string;
  subject?: string;
  attachments?: number;
  roundtrip_subject?: string;
  roundtrip_attachments?: number;
  roundtrip_body_chars?: number;
}

interface MatchResponse {
  ok: boolean;
  error?: string;
  hit: boolean;
  scope: string;
  detail?: string;
  snippet?: string;
}

interface SaveResponse {
  ok: boolean;
  error?: string;
  path?: string;
  bytes?: number;
}

@Entry
@Component
struct Index {
  @State versionLine: string = '';
  @State status: string = '';
  @State messages: MailMessage[] = [];
  @State hits: boolean[] = [];
  @State selected: number = 0;
  @State hasDetail: boolean = false;
  @State detail: InspectResponse | null = null;
  @State showRaw: boolean = false;
  @State detailTab: string = 'body';

  @State searchQuery: string = '';
  @State searchScope: string = 'all';
  @State hitCount: number = 0;

  @State composeOpen: boolean = false;
  @State composeTo: string = 'bob@example.org';
  @State composeCc: string = '';
  @State composeSubject: string = 'Hello from the MailCraft ArkUI workbench';
  @State composeBody: string = 'This message is composed by the upstream MailCraft RFC 5322 writer.';
  @State composeAttName: string = 'note.txt';
  @State composeEml: string = '';
  @State composeInfo: string = '';

  private filesDir: string = '';

  aboutToAppear(): void {
    try {
      const ctx = getContext(this) as common.UIAbilityContext;
      this.filesDir = ctx.filesDir;
    } catch (e) {
      this.filesDir = '';
    }
    try {
      const v = JSON.parse(mc.version()) as VersionInfo;
      this.versionLine = `${v.bridge} ${v.version} · upstream ${v.upstream_tag} (${v.crates.join(', ')})`;
    } catch (e) {
      this.versionLine = 'version query failed';
    }
    this.loadSamples();
  }

  loadSamples(): void {
    try {
      const r = JSON.parse(mc.samples()) as SamplesResponse;
      if (!r.ok) {
        this.status = 'samples error: ' + (r.error !== undefined ? r.error : '?');
        return;
      }
      this.messages = r.messages;
      this.hits = [];
      for (let i = 0; i < r.messages.length; i++) {
        this.hits.push(false);
      }
      this.hitCount = 0;
      this.status = `Loaded ${r.count} RFC 822 messages parsed and re-written by mailcraft-mime`;
      if (this.messages.length > 0) {
        this.selectMessage(0);
      }
    } catch (e) {
      this.status = 'samples parse failed';
    }
  }

  selectMessage(idx: number): void {
    if (idx < 0 || idx >= this.messages.length) {
      return;
    }
    this.selected = idx;
    try {
      const r = JSON.parse(mc.inspect(this.messages[idx].raw)) as InspectResponse;
      if (!r.ok) {
        this.status = 'inspect error: ' + (r.error !== undefined ? r.error : '?');
        return;
      }
      this.detail = r;
      this.hasDetail = true;
      this.detailTab = 'body';
      this.status = `Parsed message #${idx + 1}: ${r.headers.length} headers, ${r.attachments.length} attachment(s)`;
    } catch (e) {
      this.status = 'inspect failed';
    }
  }

  saveAttachment(index: number, name: string): void {
    if (this.detail === null) {
      return;
    }
    if (this.filesDir.length === 0) {
      this.status = 'filesDir unavailable; cannot save attachment';
      return;
    }
    let safe = name;
    for (let i = 0; i < safe.length; i++) {
      if (safe.charAt(i) === '/' || safe.charAt(i) === '\\') {
        safe = safe.substring(0, i) + '_' + safe.substring(i + 1);
      }
    }
    const path = this.filesDir + '/mc-' + index + '-' + safe;
    const raw = JSON.parse(mc.attachment(this.messages[this.selected].raw, index, path)) as AttachmentResponse;
    if (!raw.ok) {
      this.status = 'attachment error: ' + (raw.error !== undefined ? raw.error : '?');
      return;
    }
    this.status = `Decoded attachment "${raw.name}" (${raw.size} bytes, ${raw.mime}) -> ${raw.path}`;
  }

  runSearch(): void {
    const q = this.searchQuery;
    const scope = this.searchScope;
    let count = 0;
    const next: boolean[] = [];
    for (let i = 0; i < this.messages.length; i++) {
      try {
        const m = JSON.parse(mc.match(this.messages[i].raw, q, scope)) as MatchResponse;
        const hit = m.ok && m.hit;
        next.push(hit);
        if (hit) {
          count++;
        }
      } catch (e) {
        next.push(false);
      }
    }
    this.hits = next;
    this.hitCount = count;
    this.status = `Search "${q}" in ${scope}: ${count} of ${this.messages.length} message(s) match`;
  }

  clearSearch(): void {
    this.searchQuery = '';
    const next: boolean[] = [];
    for (let i = 0; i < this.messages.length; i++) {
      next.push(false);
    }
    this.hits = next;
    this.hitCount = 0;
    this.status = 'Search cleared';
  }

  compose(): void {
    try {
      const r = JSON.parse(mc.compose(this.composeTo, this.composeCc, this.composeSubject, this.composeBody, this.composeAttName, '')) as ComposeResponse;
      if (!r.ok) {
        this.status = 'compose error: ' + (r.error !== undefined ? r.error : '?');
        return;
      }
      this.composeEml = r.eml !== undefined ? r.eml : '';
      this.composeInfo = `${r.size} bytes · Message-ID <${r.message_id}> · ${r.attachments} attachment(s) · parsed back: subject="${r.roundtrip_subject}", attachments=${r.roundtrip_attachments}, body chars=${r.roundtrip_body_chars}`;
      let saved = '';
      if (this.filesDir.length > 0) {
        const sp = this.filesDir + '/mailcraft-composed.eml';
        const sr = JSON.parse(mc.saveText(sp, this.composeEml)) as SaveResponse;
        saved = sr.ok ? ` · saved to ${sr.path}` : ` · save failed: ${sr.error}`;
      }
      this.status = 'Composed .eml with mailcraft-mime' + saved;
      const m: MailMessage = {
        id: this.messages.length + 1,
        from: { name: 'Azuma', email: 'azuma@mailcraft.example' },
        to: [{ name: '', email: this.composeTo }],
        subject: r.subject !== undefined ? r.subject : this.composeSubject,
        date: Math.floor(Date.now() / 1000),
        read: true,
        flag: 'none',
        importance: 'normal',
        preview: this.composeBody,
        attachments: r.attachments !== undefined ? r.attachments : 0,
        raw: this.composeEml,
      };
      const copy: MailMessage[] = [];
      copy.push(m);
      for (let i = 0; i < this.messages.length; i++) {
        copy.push(this.messages[i]);
      }
      this.messages = copy;
      const nextHits: boolean[] = [];
      for (let i = 0; i < copy.length; i++) {
        nextHits.push(false);
      }
      this.hits = nextHits;
      this.selectMessage(0);
    } catch (e) {
      this.status = 'compose failed';
    }
  }

  dateText(ts: number): string {
    if (ts <= 0) {
      return 'no date';
    }
    const d = new Date(ts * 1000);
    return d.toISOString().substring(0, 16).replace('T', ' ');
  }

  initial(name: string): string {
    if (name.length > 0) {
      return name.substring(0, 1).toUpperCase();
    }
    return '@';
  }

  isScope(s: string): boolean {
    return this.searchScope === s;
  }

  build() {
    Scroll() {
      Column({ space: 8 }) {
        Text('MailCraft Core')
          .fontSize(26)
          .fontWeight(FontWeight.Bold)
          .width('100%')
        Text(this.versionLine)
          .fontSize(11)
          .fontColor('#555555')
          .width('100%')
        Text(this.status)
          .fontSize(12)
          .fontColor('#0f766e')
          .width('100%')

        // ---- search via mailcraft-mime parse + field match ----
        Row({ space: 6 }) {
          TextInput({ text: this.searchQuery, placeholder: 'search query' })
            .fontSize(13)
            .layoutWeight(1)
            .onChange((v: string) => { this.searchQuery = v; })
          Button('Search').fontSize(13).backgroundColor('#d97706').onClick(() => { this.runSearch(); })
          Button('Clear').fontSize(13).backgroundColor('#9ca3af').onClick(() => { this.clearSearch(); })
        }.width('100%')
        Row({ space: 6 }) {
          Button('All').fontSize(12).height(28).backgroundColor(this.isScope('all') ? '#2563eb' : '#9ca3af').onClick(() => { this.searchScope = 'all'; })
          Button('From').fontSize(12).height(28).backgroundColor(this.isScope('from') ? '#2563eb' : '#9ca3af').onClick(() => { this.searchScope = 'from'; })
          Button('Subject').fontSize(12).height(28).backgroundColor(this.isScope('subject') ? '#2563eb' : '#9ca3af').onClick(() => { this.searchScope = 'subject'; })
          Button('Body').fontSize(12).height(28).backgroundColor(this.isScope('body') ? '#2563eb' : '#9ca3af').onClick(() => { this.searchScope = 'body'; })
          Button('Attachment').fontSize(12).height(28).backgroundColor(this.isScope('attachment') ? '#2563eb' : '#9ca3af').onClick(() => { this.searchScope = 'attachment'; })
          Button('Unread').fontSize(12).height(28).backgroundColor(this.isScope('unread') ? '#2563eb' : '#9ca3af').onClick(() => { this.searchScope = 'unread'; })
        }.width('100%')
        if (this.hitCount > 0) {
          Text(`${this.hitCount} matching message(s) highlighted below`)
            .fontSize(11)
            .fontColor('#b45309')
            .width('100%')
        }

        Row({ space: 8 }) {
          Button('Sample inbox').fontSize(13).backgroundColor('#6b7280').onClick(() => { this.loadSamples(); })
          Button(this.composeOpen ? 'Hide compose' : 'Compose').fontSize(13).backgroundColor('#059669').onClick(() => { this.composeOpen = !this.composeOpen; })
        }.width('100%')

        // ---- message list (parsed by upstream mailcraft-mime) ----
        Text(`Mailbox (${this.messages.length} messages)`).fontSize(13).fontWeight(FontWeight.Medium).width('100%')
        ForEach(this.messages, (m: MailMessage, idx: number) => {
          Row({ space: 8 }) {
            Text(this.initial(m.from.name.length > 0 ? m.from.name : m.from.email))
              .fontSize(16)
              .fontWeight(FontWeight.Bold)
              .fontColor('#ffffff')
              .textAlign(TextAlign.Center)
              .width(34)
              .height(34)
              .borderRadius(17)
              .backgroundColor(m.read ? '#94a3b8' : '#0ea5e9')
            Column({ space: 2 }) {
              Row({ space: 6 }) {
                Text(m.from.name.length > 0 ? m.from.name : m.from.email)
                  .fontSize(13)
                  .fontWeight(m.read ? FontWeight.Normal : FontWeight.Bold)
                  .fontColor('#0f172a')
                  .layoutWeight(1)
                Text(this.dateText(m.date)).fontSize(10).fontColor('#64748b')
              }.width('100%')
              Text(m.subject)
                .fontSize(13)
                .fontWeight(m.read ? FontWeight.Normal : FontWeight.Bold)
                .fontColor('#1e293b')
                .maxLines(1)
                .textOverflow({ overflow: TextOverflow.Ellipsis })
                .width('100%')
              Text(m.preview)
                .fontSize(11)
                .fontColor('#64748b')
                .maxLines(1)
                .textOverflow({ overflow: TextOverflow.Ellipsis })
                .width('100%')
              Row({ space: 6 }) {
                if (m.attachments > 0) {
                  Text(`📎 ${m.attachments}`).fontSize(10).fontColor('#475569')
                }
                if (m.flag !== 'none') {
                  Text(m.flag).fontSize(10).fontColor('#dc2626')
                }
                if (m.importance !== 'normal') {
                  Text(m.importance).fontSize(10).fontColor('#b91c1c')
                }
                if (!m.read) {
                  Text('unread').fontSize(10).fontColor('#0284c7')
                }
                if (this.hits.length > idx && this.hits[idx]) {
                  Text('match').fontSize(10).fontColor('#b45309')
                }
              }.width('100%')
            }.layoutWeight(1)
          }
          .width('100%')
          .padding(8)
          .borderRadius(8)
          .backgroundColor(this.selected === idx ? '#dbeafe' : (this.hits.length > idx && this.hits[idx] ? '#fef3c7' : '#ffffff'))
          .border({ width: 1, color: this.selected === idx ? '#3b82f6' : '#e2e8f0' })
          .onClick(() => { this.selectMessage(idx); })
        }, (m: MailMessage) => `${m.id}-${m.subject}`)

        // ---- compose form (MailCraft writer) ----
        if (this.composeOpen) {
          Text('Compose (mailcraft-mime Message + write -> RFC 5322 .eml)').fontSize(13).fontWeight(FontWeight.Medium).width('100%')
          TextInput({ text: this.composeTo, placeholder: 'To (comma separated)' })
            .fontSize(13).width('100%').onChange((v: string) => { this.composeTo = v; })
          TextInput({ text: this.composeCc, placeholder: 'Cc (optional)' })
            .fontSize(13).width('100%').onChange((v: string) => { this.composeCc = v; })
          TextInput({ text: this.composeSubject, placeholder: 'Subject' })
            .fontSize(13).width('100%').onChange((v: string) => { this.composeSubject = v; })
          TextInput({ text: this.composeBody, placeholder: 'Body text' })
            .fontSize(13).width('100%').onChange((v: string) => { this.composeBody = v; })
          TextInput({ text: this.composeAttName, placeholder: 'Attachment name (empty = none)' })
            .fontSize(13).width('100%').onChange((v: string) => { this.composeAttName = v; })
          Button('Compose .eml').fontSize(13).backgroundColor('#059669').width('100%').onClick(() => { this.compose(); })
          if (this.composeInfo.length > 0) {
            Text(this.composeInfo).fontSize(11).fontColor('#334155').width('100%')
          }
          if (this.composeEml.length > 0) {
            Text(this.composeEml).fontSize(10).fontFamily('monospace').fontColor('#111827').width('100%').padding(8)
              .backgroundColor('#f1f5f9').borderRadius(6)
          }
        }

        // ---- selected message detail (parsed by mailcraft-mime) ----
        if (this.hasDetail && this.detail !== null) {
          Column({ space: 6 }) {
            Text(this.detail.subject).fontSize(17).fontWeight(FontWeight.Bold).width('100%')
            Text(`From: ${this.detail.from.name} <${this.detail.from.email}>`).fontSize(12).fontColor('#334155').width('100%')
            Text(`To: ${this.detail.to.map((a: Addr) => a.name.length > 0 ? `${a.name} <${a.email}>` : a.email).join(', ')}`)
              .fontSize(12).fontColor('#334155').width('100%')
            Text(`Date: ${this.dateText(this.detail.date)} · Message-ID: <${this.detail.message_id}>`).fontSize(11).fontColor('#64748b').width('100%')
            Row({ space: 6 }) {
              Button('Body').fontSize(12).height(28).backgroundColor(this.detailTab === 'body' ? '#2563eb' : '#9ca3af').onClick(() => { this.detailTab = 'body'; })
              Button('Headers').fontSize(12).height(28).backgroundColor(this.detailTab === 'headers' ? '#2563eb' : '#9ca3af').onClick(() => { this.detailTab = 'headers'; })
              Button('Raw MIME').fontSize(12).height(28).backgroundColor(this.detailTab === 'raw' ? '#2563eb' : '#9ca3af').onClick(() => { this.detailTab = 'raw'; })
            }.width('100%')
            if (this.detailTab === 'body') {
              Text(this.detail.body_text).fontSize(13).fontColor('#111827').width('100%').padding(8)
                .backgroundColor('#f8fafc').borderRadius(6)
              if (this.detail.hidden_text.length > 0) {
                Text(`Preheader: ${this.detail.hidden_text}`).fontSize(11).fontColor('#64748b').width('100%')
              }
              if (this.detail.attachments.length > 0) {
                Text(`Attachments (${this.detail.attachments.length})`).fontSize(12).fontWeight(FontWeight.Medium).width('100%')
                ForEach(this.detail.attachments, (a: AttachmentView) => {
                  Row({ space: 6 }) {
                    Column({ space: 2 }) {
                      Text(a.name).fontSize(12).fontColor('#0f172a')
                      Text(`${a.mime} · ${a.size} bytes${a.inline ? ' · inline' : ''}`).fontSize(10).fontColor('#64748b')
                    }.layoutWeight(1).alignItems(HorizontalAlign.Start)
                    Button('Save').fontSize(11).height(28).backgroundColor('#059669').onClick(() => { this.saveAttachment(a.index, a.name); })
                  }.width('100%').padding(6).backgroundColor('#ecfdf5').borderRadius(6)
                }, (a: AttachmentView) => `${a.index}-${a.name}`)
              }
            }
            if (this.detailTab === 'headers') {
              ForEach(this.detail.headers, (h: HeaderView, i: number) => {
                Text(`${h.name}: ${h.value}`).fontSize(11).fontFamily('monospace').fontColor('#111827').width('100%')
              }, (h: HeaderView, i: number) => `${i}-${h.name}`)
            }
            if (this.detailTab === 'raw') {
              Text(this.messages[this.selected].raw).fontSize(10).fontFamily('monospace').fontColor('#111827').width('100%').padding(8)
                .backgroundColor('#f1f5f9').borderRadius(6)
            }
          }
          .width('100%')
          .padding(10)
          .backgroundColor('#ffffff')
          .borderRadius(8)
          .border({ width: 1, color: '#cbd5e1' })
        }

        Text('Limitation: this ArkUI workbench drives the real upstream mailcraft-mime crate (parse, write, attachment decode, field search) through C ABI -> NAPI; the desktop egui UI is not included. Data stays in the ability filesDir.')
          .fontSize(11)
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
