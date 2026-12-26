import caai from 'libcraftanything_ai.so';
import common from '@ohos.app.ability.common';

interface VersionResp {
  ok: boolean;
  bridge: string;
  version: string;
  upstream_tag: string;
  upstream_commit: string;
  crates: string[];
  transport: string;
  ai_crate: string;
  pipeline: string;
}

interface ConfigReq {
  dir: string;
  name: string;
  kind: string;
  model: string;
  base_url: string;
  api_key: string;
}

interface SaveResp {
  ok: boolean;
  error?: string;
  name: string;
  kind: string;
  model: string;
  base_url: string;
  key_store: string;
  key_saved: boolean;
  key_hint: string;
  settings_path: string;
  keys_path: string;
}

interface NameReq {
  dir: string;
  name: string;
}

interface PromptReq {
  dir: string;
  name: string;
  prompt: string;
}

interface StartJobResp {
  ok: boolean;
  error?: string;
  started?: boolean;
  op?: string;
}

interface JobInfo {
  op: string;
  busy: boolean;
  done: boolean;
  elapsed_ms: number;
  seq: number;
  result: string;
  error: string;
}

interface TestOk {
  ok: boolean;
  error?: string;
  code?: string;
  remediation?: string | null;
  backend: string;
  model: string;
  latency_ms: number;
  reply: string;
}

interface ModelsResp {
  ok: boolean;
  error?: string;
  code?: string;
  remediation?: string | null;
  name: string;
  count: number;
  models: string[];
}

interface ReachEntry {
  name: string;
  ok: boolean;
  latency_ms: number | null;
  error: string;
}

interface ReachResp {
  ok: boolean;
  error?: string;
  count: number;
  entries: ReachEntry[];
}

interface TurnDoneInfo {
  backend: string;
  input_tokens: number;
  output_tokens: number;
  tokens_unknown: boolean;
  cost_usd: number | null;
  cost_is_estimate: boolean;
}

interface ToolEventInfo {
  state: string;
  call_id: string;
  tool: string;
  ok?: boolean;
  summary?: string;
  title?: string;
}

interface ChatInfo {
  ok: boolean;
  active: boolean;
  busy: boolean;
  backend: string;
  name: string;
  dir: string;
  model: string;
  prompt: string;
  reply: string;
  statuses: string[];
  tools: ToolEventInfo[];
  turn_done: TurnDoneInfo | null;
  error: string;
  remediation: string;
  elapsed_ms: number;
  turns: number;
  input_tokens: number;
  output_tokens: number;
  consent_refused: number;
  event_count: number;
}

interface PollResp {
  ok: boolean;
  job: JobInfo;
  chat: ChatInfo;
}

interface ChatMsg {
  id: number;
  role: string;
  text: string;
}

@Entry
@Component
struct Index {
  @State versionLine: string = '';
  @State transportLine: string = '';
  @State filesDir: string = '';

  @State name: string = 'MyAI';
  @State kind: string = 'openai';
  @State baseUrl: string = 'https://api.deepseek.com/v1';
  @State model: string = 'deepseek-chat';
  @State apiKey: string = '';
  @State configStatus: string = '尚未保存配置';
  @State jobStatus: string = 'idle';
  @State jobRunning: boolean = false;
  @State jobOp: string = '';
  @State jobElapsed: number = 0;

  @State testMeta: string = '';
  @State testReply: string = '';
  @State models: string[] = [];
  @State modelsShown: string[] = [];
  @State reachLines: string[] = [];

  @State messages: ChatMsg[] = [];
  @State prompt: string = '';
  @State waitingReply: boolean = false;
  @State chatBusy: boolean = false;
  @State chatReply: string = '';
  @State chatStatus: string = '';
  @State chatModel: string = '';
  @State chatElapsed: number = 0;
  @State chatTokens: string = '';
  @State chatToolsLine: string = '';
  @State chatError: string = '';
  @State chatErrorFix: string = '';

  private kindIds: string[] = ['openai', 'openai_compatible', 'anthropic', 'openrouter', 'gemini'];
  private pollTimer: number = -1;
  private lastJobSeq: number = -1;
  private nextMsgId: number = 1;

  aboutToAppear(): void {
    try {
      const c = getContext(this) as common.UIAbilityContext;
      this.filesDir = c.filesDir;
    } catch (e) {
      this.filesDir = '';
    }
    try {
      const v = JSON.parse(caai.version()) as VersionResp;
      this.versionLine = `${v.bridge} ${v.version} · upstream ${v.upstream_tag} @ ${v.upstream_commit.substring(0, 10)} (${v.ai_crate})`;
      this.transportLine = `${v.transport} · ${v.pipeline}`;
    } catch (e) {
      this.versionLine = 'version query failed';
    }
    const hello: ChatMsg = {
      id: this.nextMsgId++,
      role: 'system',
      text: 'Configure an online AI backend above (save config, test connection), then send a prompt. The app calls the real upstream craft-anything-ai pipeline (ureq + rustls HTTPS, AiHub agent loop). You supply your own API key.'
    };
    const list = this.messages.slice();
    list.push(hello);
    this.messages = list;
    this.pollTimer = setInterval(() => {
      this.pollTick();
    }, 350);
  }

  aboutToDisappear(): void {
    if (this.pollTimer >= 0) {
      clearInterval(this.pollTimer);
      this.pollTimer = -1;
    }
    try {
      caai.reset();
    } catch (e) {
      // ignore
    }
  }

  private errorLine(err: string, code: string, remediation: string): string {
    let s = err;
    if (code.length > 0) {
      s = `[${code}] ${s}`;
    }
    if (remediation.length > 0) {
      s = `${s} — ${remediation}`;
    }
    return s;
  }

  private appendMessage(role: string, text: string): void {
    const m: ChatMsg = { id: this.nextMsgId++, role: role, text: text };
    const next = this.messages.slice();
    next.push(m);
    this.messages = next;
  }

  private saveConfigNow(showStatus: boolean): boolean {
    if (this.filesDir.length === 0) {
      this.configStatus = 'filesDir unavailable';
      return false;
    }
    try {
      const req: ConfigReq = {
        dir: this.filesDir,
        name: this.name,
        kind: this.kind,
        model: this.model,
        base_url: this.baseUrl,
        api_key: this.apiKey,
      };
      const r = JSON.parse(caai.saveConfig(JSON.stringify(req))) as SaveResp;
      if (!r.ok) {
        const msg = r.error !== undefined ? r.error : 'unknown error';
        this.configStatus = '保存失败: ' + msg;
        return false;
      }
      if (showStatus) {
        this.configStatus = `已保存 ${r.name} [${r.kind}] model=${r.model} base=${r.base_url} · key_store=${r.key_store} key_saved=${r.key_saved} key=${r.key_hint} · ${r.settings_path}`;
      }
      return true;
    } catch (e) {
      this.configStatus = 'saveConfig call failed';
      return false;
    }
  }

  private launchJob(op: string, body: string): void {
    try {
      const r = JSON.parse(caai.startJob(op, body)) as StartJobResp;
      if (!r.ok) {
        const msg = r.error !== undefined ? r.error : 'unknown error';
        this.jobStatus = 'job rejected: ' + msg;
        if (op === 'prompt') {
          this.waitingReply = false;
          this.appendMessage('error', 'prompt not started: ' + msg);
        }
      } else {
        this.jobStatus = `job started: ${op}`;
      }
    } catch (e) {
      this.jobStatus = 'startJob call failed';
      if (op === 'prompt') {
        this.waitingReply = false;
      }
    }
  }

  private testBackend(): void {
    if (!this.saveConfigNow(true)) {
      return;
    }
    this.testMeta = '';
    this.testReply = '';
    this.jobStatus = '测试连接中（发送一个最小请求）…';
    const req: NameReq = { dir: this.filesDir, name: this.name };
    this.launchJob('test', JSON.stringify(req));
  }

  private listModels(): void {
    if (!this.saveConfigNow(true)) {
      return;
    }
    this.models = [];
    this.modelsShown = [];
    this.jobStatus = '拉取模型列表中…';
    const req: NameReq = { dir: this.filesDir, name: this.name };
    this.launchJob('models', JSON.stringify(req));
  }

  private checkReach(): void {
    if (!this.saveConfigNow(true)) {
      return;
    }
    this.reachLines = [];
    this.jobStatus = '检测后端连通性中…';
    const req: NameReq = { dir: this.filesDir, name: this.name };
    this.launchJob('reach', JSON.stringify(req));
  }

  private clearChat(): void {
    try {
      caai.reset();
    } catch (e) {
      // ignore
    }
    this.messages = [];
    this.chatReply = '';
    this.chatError = '';
    this.chatErrorFix = '';
    this.chatStatus = '';
    this.chatToolsLine = '';
    this.waitingReply = false;
    this.chatBusy = false;
  }

  private sendPrompt(): void {
    const text = this.prompt.trim();
    if (text.length === 0) {
      this.jobStatus = 'prompt is empty';
      return;
    }
    if (this.waitingReply || this.chatBusy) {
      this.jobStatus = 'the assistant is still answering';
      return;
    }
    if (this.filesDir.length === 0) {
      this.jobStatus = 'filesDir unavailable';
      return;
    }
    this.appendMessage('user', text);
    this.prompt = '';
    this.chatReply = '';
    this.chatError = '';
    this.chatErrorFix = '';
    this.chatStatus = '';
    this.chatToolsLine = '';
    this.waitingReply = true;
    const req: PromptReq = { dir: this.filesDir, name: this.name, prompt: text };
    this.launchJob('prompt', JSON.stringify(req));
  }

  private stopPrompt(): void {
    try {
      caai.stop();
    } catch (e) {
      // ignore
    }
    if (this.waitingReply) {
      this.waitingReply = false;
      this.appendMessage('assistant', '(stopped by user)');
    }
  }

  private handleJobResult(op: string, raw: string): void {
    if (op === 'test') {
      try {
        const r = JSON.parse(raw) as TestOk;
        if (r.ok) {
          this.testMeta = `${r.backend} · ${r.model} · ${r.latency_ms} ms`;
          this.testReply = r.reply;
          this.jobStatus = '连接成功：上游 AiHub::test_backend 收到模型回复';
        } else {
          const rem = r.remediation !== undefined && r.remediation !== null ? r.remediation : '';
          const code = r.code !== undefined ? r.code : '';
          const e = r.error !== undefined ? r.error : 'unknown error';
          this.testMeta = '';
          this.testReply = '';
          this.jobStatus = '连接失败: ' + this.errorLine(e, code, rem);
        }
      } catch (e) {
        this.jobStatus = 'bad test result JSON';
      }
      return;
    }
    if (op === 'models') {
      try {
        const r = JSON.parse(raw) as ModelsResp;
        if (r.ok) {
          this.models = r.models;
          this.modelsShown = r.models.slice(0, 40);
          this.jobStatus = `模型列表：${r.name} 返回 ${r.count} 个模型`;
        } else {
          const rem = r.remediation !== undefined && r.remediation !== null ? r.remediation : '';
          const code = r.code !== undefined ? r.code : '';
          const e = r.error !== undefined ? r.error : 'unknown error';
          this.models = [];
          this.modelsShown = [];
          this.jobStatus = '拉取模型列表失败: ' + this.errorLine(e, code, rem);
        }
      } catch (e) {
        this.jobStatus = 'bad models result JSON';
      }
      return;
    }
    if (op === 'reach') {
      try {
        const r = JSON.parse(raw) as ReachResp;
        if (r.ok) {
          const lines: string[] = [];
          for (let i = 0; i < r.entries.length; i++) {
            const en = r.entries[i];
            if (en.ok) {
              const ms = en.latency_ms !== null ? en.latency_ms : 0;
              lines.push(`${en.name}: 可达 (${ms} ms)`);
            } else {
              lines.push(`${en.name}: 不可达 — ${en.error}`);
            }
          }
          this.reachLines = lines;
          this.jobStatus = `连通性检测完成：${r.count} 个启用的后端`;
        } else {
          const e = r.error !== undefined ? r.error : 'unknown error';
          this.jobStatus = '连通性检测失败: ' + e;
        }
      } catch (e) {
        this.jobStatus = 'bad reachability result JSON';
      }
      return;
    }
    if (op === 'prompt') {
      try {
        const r = JSON.parse(raw) as StartJobResp;
        if (!r.ok) {
          const e = r.error !== undefined ? r.error : 'unknown error';
          this.jobStatus = 'prompt failed to start: ' + e;
          if (this.waitingReply) {
            this.waitingReply = false;
            this.appendMessage('error', 'AI error: ' + e);
          }
        }
      } catch (e) {
        this.jobStatus = 'bad prompt result JSON';
      }
      return;
    }
  }

  private pollTick(): void {
    if (this.filesDir.length === 0) {
      return;
    }
    try {
      const p = JSON.parse(caai.poll()) as PollResp;
      if (p.job !== undefined) {
        this.jobRunning = p.job.busy;
        this.jobElapsed = p.job.elapsed_ms;
        if (p.job.busy) {
          this.jobOp = p.job.op;
        }
        if (p.job.done && p.job.seq !== this.lastJobSeq) {
          this.lastJobSeq = p.job.seq;
          const op = p.job.op;
          if (p.job.result.length > 0) {
            this.handleJobResult(op, p.job.result);
          }
          if (p.job.error.length > 0) {
            this.jobStatus = 'job worker error: ' + p.job.error;
            if (op === 'prompt' && this.waitingReply) {
              this.waitingReply = false;
            }
          }
        }
      }
      if (p.chat !== undefined && p.chat.ok === true) {
        const c = p.chat;
        this.chatBusy = c.busy;
        this.chatReply = c.reply;
        this.chatElapsed = c.elapsed_ms;
        if (c.model.length > 0) {
          this.chatModel = c.model;
        }
        this.chatTokens = `${c.input_tokens} in / ${c.output_tokens} out · turns ${c.turns} · events ${c.event_count}`;
        if (c.statuses !== undefined && c.statuses.length > 0) {
          this.chatStatus = c.statuses[c.statuses.length - 1];
        }
        if (c.tools !== undefined && c.tools.length > 0) {
          const parts: string[] = [];
          const start = c.tools.length > 4 ? c.tools.length - 4 : 0;
          for (let i = start; i < c.tools.length; i++) {
            const t = c.tools[i];
            if (t.state === 'finished') {
              const s = t.summary !== undefined ? t.summary : '';
              parts.push(`${t.tool}: ${s}`);
            } else {
              parts.push(`${t.tool}: ${t.state}`);
            }
          }
          this.chatToolsLine = parts.join(' | ');
        }
        if (c.error.length > 0) {
          this.chatError = c.error;
          this.chatErrorFix = c.remediation;
        }
        if (this.waitingReply && c.active && !c.busy && (c.turn_done !== null || c.error.length > 0)) {
          this.waitingReply = false;
          if (c.error.length > 0) {
            this.appendMessage('error', this.errorLine(c.error, '', c.remediation));
          } else {
            const text = c.reply.length > 0 ? c.reply : '(the model returned no text)';
            this.appendMessage('assistant', text);
          }
          if (c.consent_refused > 0) {
            this.jobStatus = `已自动拒绝 ${c.consent_refused} 个需要交互确认的工具调用`;
          } else {
            this.jobStatus = 'assistant turn finished';
          }
        }
      }
    } catch (e) {
      this.jobStatus = 'poll failed';
    }
  }

  private roleColor(role: string): string {
    if (role === 'user') {
      return '#dbeafe';
    }
    if (role === 'assistant') {
      return '#ede9fe';
    }
    if (role === 'error') {
      return '#fee2e2';
    }
    return '#f1f5f9';
  }

  build() {
    Scroll() {
      Column({ space: 8 }) {
        Text('Craft Anything AI').fontSize(26).fontWeight(FontWeight.Bold).width('100%')
        Text('Online AI workbench · upstream craft-anything-ai (ureq + rustls HTTPS, AiHub agent loop)').fontSize(11).fontColor('#475569').width('100%')
        Text(this.versionLine).fontSize(10).fontColor('#555555').width('100%')
        Text(this.transportLine).fontSize(10).fontColor('#64748b').width('100%')
        Text(`filesDir: ${this.filesDir}`).fontSize(9).fontColor('#64748b').width('100%')

        // ---- backend configuration ----
        Text('在线 AI 后端配置（[[ai.backends]] / config.toml + ai-keys.toml）').fontSize(12).fontWeight(FontWeight.Medium).width('100%')
        Column({ space: 6 }) {
          TextInput({ placeholder: 'Backend name', text: this.name })
            .height(38).fontSize(12).width('100%')
            .onChange((v: string) => { this.name = v; })
          Flex({ wrap: FlexWrap.Wrap }) {
            ForEach(this.kindIds, (k: string) => {
              Button(k)
                .fontSize(10).height(26).margin({ right: 5, bottom: 4 }).padding({ left: 8, right: 8 })
                .backgroundColor(this.kind === k ? '#0284c7' : '#e2e8f0')
                .fontColor(this.kind === k ? '#ffffff' : '#1e293b')
                .onClick(() => { this.kind = k; })
            }, (k: string) => k)
          }.width('100%')
          TextInput({ placeholder: 'Base URL', text: this.baseUrl })
            .height(38).fontSize(12).width('100%')
            .onChange((v: string) => { this.baseUrl = v; })
          TextInput({ placeholder: 'Model', text: this.model })
            .height(38).fontSize(12).width('100%')
            .onChange((v: string) => { this.model = v; })
          TextInput({ placeholder: 'API Key (user supplied, stored in app filesDir/ai-keys.toml)', text: this.apiKey })
            .type(InputType.Password).height(38).fontSize(12).width('100%')
            .onChange((v: string) => { this.apiKey = v; })
          Flex({ wrap: FlexWrap.Wrap }) {
            Button('保存配置').fontSize(11).height(30).margin({ right: 6, bottom: 4 }).backgroundColor('#059669')
              .onClick(() => { this.saveConfigNow(true); })
            Button('测试连接').fontSize(11).height(30).margin({ right: 6, bottom: 4 }).backgroundColor('#0284c7')
              .onClick(() => { this.testBackend(); })
            Button('拉取模型列表').fontSize(11).height(30).margin({ right: 6, bottom: 4 }).backgroundColor('#7c3aed')
              .onClick(() => { this.listModels(); })
            Button('检测连通性').fontSize(11).height(30).margin({ right: 6, bottom: 4 }).backgroundColor('#0f766e')
              .onClick(() => { this.checkReach(); })
          }.width('100%')
        }.width('100%').padding(8).backgroundColor('#f1f5f9').borderRadius(6)

        Text(this.configStatus).fontSize(10).fontColor('#0f766e').width('100%')
        Text(`${this.jobStatus}${this.jobRunning ? ` · ${this.jobOp} 运行中 ${this.jobElapsed} ms` : ''}`).fontSize(10).fontColor('#7c3aed').width('100%')

        if (this.testMeta.length > 0) {
          Column({ space: 3 }) {
            Text(`连接测试结果 (AiHub::test_backend) · ${this.testMeta}`).fontSize(11).fontWeight(FontWeight.Medium).width('100%')
            Text(this.testReply.length > 0 ? this.testReply : '(empty reply)').fontSize(11).fontColor('#111827').width('100%')
          }.width('100%').padding(8).backgroundColor('#ecfdf5').borderRadius(6)
        }
        if (this.reachLines.length > 0) {
          Column({ space: 2 }) {
            Text('连通性检测 (AiHub::check_reachability)').fontSize(11).fontWeight(FontWeight.Medium).width('100%')
            ForEach(this.reachLines, (line: string) => {
              Text(line).fontSize(10).fontColor('#334155').width('100%')
            }, (line: string) => line)
          }.width('100%').padding(8).backgroundColor('#f0fdfa').borderRadius(6)
        }
        if (this.models.length > 0) {
          Column({ space: 4 }) {
            Text(`模型列表 (${this.models.length}, AiHub::list_models)`).fontSize(11).fontWeight(FontWeight.Medium).width('100%')
            Flex({ wrap: FlexWrap.Wrap }) {
              ForEach(this.modelsShown, (m: string) => {
                Text(m).fontSize(9).fontColor('#1e293b').padding({ left: 6, right: 6, top: 3, bottom: 3 })
                  .margin({ right: 4, bottom: 4 }).backgroundColor('#e0e7ff').borderRadius(4)
                  .onClick(() => { this.model = m; })
              }, (m: string) => m)
            }.width('100%')
            if (this.models.length > 40) {
              Text(`… 共 ${this.models.length} 个（点击模型名可填入 Model）`).fontSize(9).fontColor('#64748b').width('100%')
            }
          }.width('100%').padding(8).backgroundColor('#eef2ff').borderRadius(6)
        }

        // ---- conversation ----
        Text(`在线对话 (AiHub::start → ApiConversation agent loop${this.chatModel.length > 0 ? ' · ' + this.chatModel : ''})`).fontSize(12).fontWeight(FontWeight.Medium).width('100%')
        TextArea({ placeholder: '输入问题，调用真实在线模型（需要先保存有效后端与 API Key）…', text: this.prompt })
          .height(72).fontSize(12).width('100%')
          .onChange((v: string) => { this.prompt = v; })
        Row({ space: 6 }) {
          Button('发送').fontSize(12).height(32).backgroundColor('#0284c7').enabled(!this.waitingReply && !this.chatBusy)
            .onClick(() => { this.sendPrompt(); })
          Button('停止').fontSize(12).height(32).backgroundColor('#ef4444').enabled(this.waitingReply || this.chatBusy)
            .onClick(() => { this.stopPrompt(); })
          Button('清空对话').fontSize(12).height(32).backgroundColor('#64748b')
            .onClick(() => { this.clearChat(); })
        }.width('100%')

        if (this.chatBusy || this.chatElapsed > 0 || this.chatTokens.length > 0) {
          Text(`状态: ${this.chatBusy ? '等待/流式接收中' : 'idle'} · ${this.chatElapsed} ms · ${this.chatTokens}${this.chatStatus.length > 0 ? ' · ' + this.chatStatus : ''}`)
            .fontSize(10).fontColor('#475569').width('100%')
        }
        if (this.chatToolsLine.length > 0) {
          Text(`工具事件: ${this.chatToolsLine}`).fontSize(10).fontColor('#7c3aed').width('100%')
        }
        if (this.chatBusy && this.chatReply.length > 0) {
          Text(`流式回复: ${this.chatReply}`).fontSize(11).fontColor('#1e293b').width('100%').padding(8).backgroundColor('#f5f3ff').borderRadius(6)
        }
        if (this.chatError.length > 0) {
          Text(`最近错误: ${this.errorLine(this.chatError, '', this.chatErrorFix)}`).fontSize(10).fontColor('#b91c1c').width('100%').padding(6).backgroundColor('#fef2f2').borderRadius(6)
        }

        ForEach(this.messages, (m: ChatMsg) => {
          Column({ space: 2 }) {
            Text(m.role === 'user' ? '你' : (m.role === 'assistant' ? 'AI' : (m.role === 'error' ? '错误' : '说明')))
              .fontSize(9).fontColor('#475569').width('100%')
            Text(m.text).fontSize(11).fontColor('#111827').width('100%')
          }.width('100%').padding(8).backgroundColor(this.roleColor(m.role)).borderRadius(6)
        }, (m: ChatMsg) => `${m.id}`)

        Text('限制：需要用户自备 API Key；网络请求由上游 craft-anything-ai（ureq 3 + rustls + webpki-roots）发出，本应用不内置任何服务端或密钥。Agent 工具调用若需要交互式确认会被自动拒绝（仅保留对话与只读/内置工具）。未在真机验证。')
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
