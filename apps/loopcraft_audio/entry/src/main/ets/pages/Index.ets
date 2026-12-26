import loopaudio from 'libloopcraft_audio.so';
import common from '@ohos.app.ability.common';

interface VersionInfo {
  ok: boolean;
  bridge: string;
  version: string;
  upstream_tag: string;
  upstream_commit: string;
  crates: string[];
}

interface ChannelInfo {
  id: number;
  name: string;
}

interface SavedInfo {
  path: string;
  error: string;
}

interface RenderResp {
  ok: boolean;
  error: string;
  tempo: number;
  swing: number;
  master_pitch: number;
  bars: number;
  channels: ChannelInfo[];
  ppq: number;
  step_ticks: number;
  pattern_ticks: number;
  end_ticks: number;
  step_count: number;
  step_on: boolean[][];
  sample_rate: number;
  frames: number;
  duration_secs: number;
  channels_rendered: number;
  peak: number;
  rms: number;
  lufs: number;
  env: number[];
  spectrum: number[];
  saved: SavedInfo;
}

interface RenderReq {
  tempo: number;
  swing: number;
  master_pitch: number;
  bars: number;
  sample_rate: number;
  grid: number[][];
  path: string;
}

interface RenderPcmReq {
  tempo: number;
  swing: number;
  master_pitch: number;
  bars: number;
  sample_rate: number;
  grid: number[][];
  pcm_path: string;
}

interface PcmResp {
  ok: boolean;
  error: string;
  pcm_path: string;
  channels_rendered: number;
  pcm_channels: number;
  sample_rate: number;
  frames: number;
  bytes: number;
  pcm_bytes: number;
  duration_secs: number;
  tempo: number;
  swing: number;
  master_pitch: number;
  bars: number;
  peak: number;
  rms: number;
}

interface AudioStartResp {
  ok: boolean;
  error?: string;
  state?: string;
  sample_rate?: number;
  channels?: number;
  total_frames?: number;
  pcm_bytes?: number;
  duration_secs?: number;
  pcm_path?: string;
  code?: number;
}

interface AudioStatusResp {
  ok: boolean;
  state: string;
  playing: boolean;
  device_frames: number;
  device_frames_available: boolean;
  callback_frames: number;
  callback_calls: number;
  frames_played: number;
  total_frames: number;
  loops: number;
  sample_rate: number;
  channels: number;
  pcm_path: string;
  error: string;
}

interface AudioStopResp {
  ok: boolean;
  state: string;
  callback_frames: number;
  loops: number;
}

interface Cell {
  r: number;
  c: number;
  vel: number;
}

@Entry
@Component
struct Index {
  @State versionLine: string = '';
  @State status: string = 'ready';
  @State tempo: number = 120;
  @State swing: number = 0;
  @State pitch: number = 0;
  @State bars: number = 1;
  @State cells: Cell[] = [];
  @State channelNames: string[] = ['Kick', 'Clap', 'Hat', 'Snare'];
  @State env: number[] = [];
  @State spec: number[] = [];
  @State peak: number = 0;
  @State rms: number = 0;
  @State lufs: number = -70;
  @State frames: number = 0;
  @State duration: number = 0;
  @State patternTicks: number = 0;
  @State engineOn: number = 0;
  @State playing: boolean = false;
  @State playStep: number = -1;

  @State audioState: string = 'stopped';
  @State audioPlaying: boolean = false;
  @State audioError: string = '';
  @State framesPlayed: number = 0;
  @State deviceFrames: number = 0;
  @State callbackFrames: number = 0;
  @State audioLoops: number = 0;
  @State audioTotalFrames: number = 0;
  @State pcmFrames: number = 0;
  @State pcmSampleRate: number = 0;
  @State pcmDuration: number = 0;
  @State pcmPeak: number = 0;
  @State pcmPath: string = '';

  private filesDir: string = '';
  private waveReady: boolean = false;
  private specReady: boolean = false;
  private timer: number = -1;
  private audioTimer: number = -1;
  private waveSettings: RenderingContextSettings = new RenderingContextSettings(true);
  private specSettings: RenderingContextSettings = new RenderingContextSettings(true);
  private waveCtx: CanvasRenderingContext2D = new CanvasRenderingContext2D(this.waveSettings);
  private specCtx: CanvasRenderingContext2D = new CanvasRenderingContext2D(this.specSettings);

  aboutToAppear(): void {
    try {
      const c = getContext(this) as common.UIAbilityContext;
      this.filesDir = c.filesDir;
    } catch (e) {
      this.filesDir = '';
    }
    try {
      const v = JSON.parse(loopaudio.version()) as VersionInfo;
      this.versionLine = `${v.bridge} ${v.version} · upstream ${v.upstream_tag} @ ${v.upstream_commit.substring(0, 10)} (${v.crates.join(', ')}) · OHAudio NDK`;
    } catch (e) {
      this.versionLine = 'version query failed';
    }
    this.audioTimer = setInterval(() => {
      this.pollAudio();
    }, 350);
    this.loadPreset('four');
  }

  aboutToDisappear(): void {
    this.stopPlay();
    if (this.audioTimer >= 0) {
      clearInterval(this.audioTimer);
      this.audioTimer = -1;
    }
  }

  private makePreset(kind: string): Cell[] {
    const out: Cell[] = [];
    for (let r = 0; r < 4; r++) {
      for (let c = 0; c < 16; c++) {
        let v = 0;
        if (kind === 'four') {
          if (r === 0 && c % 4 === 0) {
            v = 0.9;
          } else if (r === 1 && (c === 4 || c === 12)) {
            v = 0.75;
          } else if (r === 2 && c % 2 === 0) {
            v = c % 4 === 2 ? 0.6 : 0.4;
          } else if (r === 3 && (c === 7 || c === 15)) {
            v = 0.5;
          }
        } else if (kind === 'break') {
          if (r === 0 && (c === 0 || c === 6 || c === 10)) {
            v = 0.9;
          } else if (r === 1 && (c === 4 || c === 12)) {
            v = 0.85;
          } else if (r === 2 && (c === 2 || c === 5 || c === 8 || c === 11 || c === 14 || c === 15)) {
            v = 0.5;
          } else if (r === 3 && (c === 4 || c === 12)) {
            v = 0.8;
          }
        } else if (kind === 'clap') {
          if (r === 0 && (c === 4 || c === 12)) {
            v = 0.8;
          } else if (r === 1 && (c === 4 || c === 12)) {
            v = 0.95;
          } else if (r === 2 && c % 2 === 1) {
            v = 0.45;
          } else if (r === 3 && (c === 3 || c === 11)) {
            v = 0.55;
          }
        }
        const cell: Cell = { r: r, c: c, vel: v };
        out.push(cell);
      }
    }
    return out;
  }

  private loadPreset(kind: string): void {
    this.cells = this.makePreset(kind);
    this.renderNow();
    if (this.playing) {
      this.startPlay();
    }
  }

  private rowCells(r: number): Cell[] {
    const out: Cell[] = [];
    for (let i = 0; i < this.cells.length; i++) {
      if (this.cells[i].r === r) {
        out.push(this.cells[i]);
      }
    }
    return out;
  }

  private gridVel(): number[][] {
    const g: number[][] = [[], [], [], []];
    for (let r = 0; r < 4; r++) {
      for (let c = 0; c < 16; c++) {
        g[r].push(0);
      }
    }
    for (let i = 0; i < this.cells.length; i++) {
      const cell = this.cells[i];
      g[cell.r][cell.c] = cell.vel;
    }
    return g;
  }

  private toggleCell(r: number, c: number): void {
    const next: Cell[] = [];
    let changed = false;
    for (let i = 0; i < this.cells.length; i++) {
      const cell = this.cells[i];
      if (cell.r === r && cell.c === c) {
        let v = 0;
        if (cell.vel === 0) {
          v = 0.85;
        } else if (cell.vel > 0.6) {
          v = 0.45;
        } else {
          v = 0;
        }
        const nc: Cell = { r: r, c: c, vel: v };
        next.push(nc);
        changed = true;
      } else {
        next.push(cell);
      }
    }
    if (changed) {
      this.cells = next;
      this.renderNow();
      if (this.playing) {
        this.startPlay();
      }
    }
  }

  private cellColor(r: number, c: number, vel: number): string {
    if (this.playing && this.playStep === c) {
      return '#f59e0b';
    }
    if (vel > 0.6) {
      if (r === 0) {
        return '#a78bfa';
      }
      if (r === 1) {
        return '#f472b6';
      }
      if (r === 2) {
        return '#38bdf8';
      }
      return '#34d399';
    }
    if (vel > 0) {
      return '#64748b';
    }
    return '#e2e8f0';
  }

  private renderNow(): void {
    let path = '';
    this.callEngine(path, false);
  }

  private saveLoop(): void {
    const path = this.filesDir.length > 0 ? this.filesDir + '/loop.json' : '';
    this.callEngine(path, true);
  }

  private callEngine(path: string, reportSave: boolean): void {
    try {
      const req: RenderReq = {
        tempo: this.tempo,
        swing: this.swing,
        master_pitch: this.pitch,
        bars: this.bars,
        sample_rate: 16000,
        grid: this.gridVel(),
        path: path,
      };
      const r = JSON.parse(loopaudio.render(JSON.stringify(req))) as RenderResp;
      if (!r.ok) {
        this.status = 'render error: ' + r.error;
        return;
      }
      this.env = r.env;
      this.spec = r.spectrum;
      this.peak = r.peak;
      this.rms = r.rms;
      this.lufs = r.lufs;
      this.frames = r.frames;
      this.duration = r.duration_secs;
      this.patternTicks = r.pattern_ticks;
      const names: string[] = [];
      let on = 0;
      for (let i = 0; i < r.channels.length; i++) {
        names.push(r.channels[i].name);
      }
      for (let i = 0; i < r.step_on.length; i++) {
        for (let j = 0; j < r.step_on[i].length; j++) {
          if (r.step_on[i][j]) {
            on++;
          }
        }
      }
      this.channelNames = names;
      this.engineOn = on;
      this.status = `engine: ${r.frames} frames @${r.sample_rate}Hz (${r.duration_secs}s) · pattern ${r.pattern_ticks} ticks · peak ${r.peak} · rms ${r.rms} · ${r.lufs} LUFS · ${on} engine step-on`;
      if (reportSave) {
        if (r.saved.error.length > 0) {
          this.status = 'save error: ' + r.saved.error;
        } else if (r.saved.path.length > 0) {
          this.status = `saved pattern JSON → ${r.saved.path} · ${r.frames} frames, peak ${r.peak}`;
        } else {
          this.status = 'no filesDir available to save';
        }
      }
      this.drawWave();
      this.drawSpec();
    } catch (e) {
      this.status = 'render call failed';
    }
  }

  private pollAudio(): void {
    try {
      const s = JSON.parse(loopaudio.audioStatus()) as AudioStatusResp;
      if (!s.ok) {
        return;
      }
      this.audioState = s.state;
      this.audioPlaying = s.playing;
      this.framesPlayed = s.frames_played;
      this.deviceFrames = s.device_frames;
      this.callbackFrames = s.callback_frames;
      this.audioLoops = s.loops;
      this.audioTotalFrames = s.total_frames;
      this.audioError = s.error;
    } catch (e) {
      // ignore poll failure
    }
  }

  private startAudio(): void {
    if (this.filesDir.length === 0) {
      this.status = 'no filesDir available for PCM output';
      return;
    }
    try {
      loopaudio.audioStop();
      const pcmPath = this.filesDir + '/loop_pcm.s16';
      const req: RenderPcmReq = {
        tempo: this.tempo,
        swing: this.swing,
        master_pitch: this.pitch,
        bars: this.bars,
        sample_rate: 44100,
        grid: this.gridVel(),
        pcm_path: pcmPath,
      };
      const p = JSON.parse(loopaudio.renderPcm(JSON.stringify(req))) as PcmResp;
      if (!p.ok) {
        this.status = 'PCM render error: ' + p.error;
        this.audioState = 'error';
        this.audioError = p.error;
        this.audioPlaying = false;
        return;
      }
      this.pcmFrames = p.frames;
      this.pcmSampleRate = p.sample_rate;
      this.pcmDuration = p.duration_secs;
      this.pcmPeak = p.peak;
      this.pcmPath = p.pcm_path;
      const a = JSON.parse(loopaudio.audioStart(p.pcm_path, p.sample_rate)) as AudioStartResp;
      if (!a.ok) {
        const msg = a.error !== undefined ? a.error : 'audioStart failed';
        this.status = 'OHAudio start error: ' + msg;
        this.audioState = 'error';
        this.audioError = msg;
        this.audioPlaying = false;
        return;
      }
      this.audioState = a.state !== undefined ? a.state : 'playing';
      this.audioPlaying = true;
      this.audioError = '';
      this.framesPlayed = 0;
      this.deviceFrames = 0;
      this.callbackFrames = 0;
      this.audioLoops = 0;
      this.audioTotalFrames = a.total_frames !== undefined ? a.total_frames : p.frames;
      this.status = `OHAudio playing PCM → speaker: ${p.frames} frames @${p.sample_rate}Hz (${p.duration_secs.toFixed(2)}s, 2ch s16le), peak ${p.peak}`;
    } catch (e) {
      this.status = 'audioStart call failed';
      this.audioState = 'error';
      this.audioError = 'audioStart call failed';
    }
  }

  private stopAudio(): void {
    try {
      const r = JSON.parse(loopaudio.audioStop()) as AudioStopResp;
      if (r.ok) {
        this.audioState = r.state;
      }
    } catch (e) {
      // ignore
    }
    this.audioPlaying = false;
    this.framesPlayed = 0;
    this.deviceFrames = 0;
    this.callbackFrames = 0;
  }

  private stepMs(): number {
    const ms = Math.round(15000 / Math.max(20, this.tempo));
    return ms < 40 ? 40 : ms;
  }

  private startPlay(): void {
    this.stopPlayTimers();
    this.playing = true;
    this.playStep = 0;
    this.startAudio();
    this.timer = setInterval(() => {
      this.playStep = (this.playStep + 1) % 16;
      this.drawWave();
      this.drawSpec();
    }, this.stepMs());
  }

  private stopPlayTimers(): void {
    if (this.timer >= 0) {
      clearInterval(this.timer);
      this.timer = -1;
    }
  }

  private stopPlay(): void {
    this.stopPlayTimers();
    this.stopAudio();
    this.playing = false;
    this.playStep = -1;
    this.drawWave();
    this.drawSpec();
  }

  private audioLine(): string {
    if (this.audioPlaying) {
      return `播放中 (已播放 ${this.framesPlayed} 帧)`;
    }
    if (this.audioState === 'error' && this.audioError.length > 0) {
      return `错误: ${this.audioError}`;
    }
    return '已停止';
  }

  private drawWave(): void {
    if (!this.waveReady) {
      return;
    }
    try {
      const c = this.waveCtx;
      const cw = c.width;
      const ch = c.height;
      c.clearRect(0, 0, cw, ch);
      c.fillStyle = '#0f172a';
      c.fillRect(0, 0, cw, ch);
      c.strokeStyle = '#1e293b';
      c.lineWidth = 1;
      c.beginPath();
      c.moveTo(0, ch / 2);
      c.lineTo(cw, ch / 2);
      c.stroke();
      const n = this.env.length;
      if (n > 0) {
        const bw = cw / n;
        for (let i = 0; i < n; i++) {
          const v = Math.max(0, Math.min(1, this.env[i]));
          const h = Math.max(1, v * (ch - 10));
          c.fillStyle = '#a78bfa';
          c.fillRect(i * bw, (ch - h) / 2, Math.max(1, bw - 0.6), h);
        }
      }
      if (this.playing && this.playStep >= 0) {
        c.strokeStyle = '#f59e0b';
        c.lineWidth = 2;
        c.beginPath();
        const px = (this.playStep + 0.5) * cw / 16;
        c.moveTo(px, 0);
        c.lineTo(px, ch);
        c.stroke();
      }
    } catch (e) {
      this.status = 'wave draw failed';
    }
  }

  private drawSpec(): void {
    if (!this.specReady) {
      return;
    }
    try {
      const c = this.specCtx;
      const cw = c.width;
      const ch = c.height;
      c.clearRect(0, 0, cw, ch);
      c.fillStyle = '#0f172a';
      c.fillRect(0, 0, cw, ch);
      const n = this.spec.length;
      if (n > 0) {
        const bw = cw / n;
        for (let i = 0; i < n; i++) {
          const v = Math.max(0, Math.min(1, this.spec[i]));
          const h = Math.max(1, v * (ch - 8));
          c.fillStyle = i < n / 3 ? '#38bdf8' : (i < 2 * n / 3 ? '#818cf8' : '#c084fc');
          c.fillRect(i * bw + 0.5, ch - h, Math.max(1, bw - 1.5), h);
        }
      }
    } catch (e) {
      this.status = 'spectrum draw failed';
    }
  }

  build() {
    Scroll() {
      Column({ space: 8 }) {
        Text('LoopCraft Audio').fontSize(26).fontWeight(FontWeight.Bold).width('100%')
        Text('Step sequencer with real speaker output · upstream loopcraft-project, -dsp, -audio + OHAudio NDK (libohaudio.so)').fontSize(11).fontColor('#475569').width('100%')
        Text(this.versionLine).fontSize(10).fontColor('#555555').width('100%')
        Text(this.status).fontSize(10).fontColor('#7c3aed').width('100%')

        // speaker output driven by the OHAudio renderer
        Text('扬声器输出 (OpenHarmony OHAudio NDK)').fontSize(12).fontWeight(FontWeight.Medium).width('100%')
        Column({ space: 3 }) {
          Text(`扬声器输出状态: ${this.audioLine()}`)
            .fontSize(14).fontWeight(FontWeight.Bold).width('100%')
            .fontColor(this.audioPlaying ? '#059669' : (this.audioState === 'error' ? '#dc2626' : '#475569'))
          Text(`设备写入 ${this.deviceFrames} 帧 · 回调填充 ${this.callbackFrames} 帧 · 循环 ${this.audioLoops} 次 · 总 ${this.audioTotalFrames} 帧 @${this.pcmSampleRate} Hz`)
            .fontSize(10).fontColor('#334155').width('100%')
          Text(`PCM 块: ${this.pcmFrames} 帧 · ${this.pcmDuration.toFixed(2)} s · peak ${this.pcmPeak} · ${this.pcmPath}`)
            .fontSize(9).fontColor('#64748b').width('100%')
          if (this.audioError.length > 0) {
            Text(`OHAudio error: ${this.audioError}`).fontSize(10).fontColor('#b91c1c').width('100%')
          }
        }.width('100%').padding(8).backgroundColor('#ecfdf5').borderRadius(6)

        // 4 × 16 step grid
        Text(`Pattern grid (${this.tempo} BPM · bars ${this.bars} · engine step-on ${this.engineOn})`).fontSize(12).fontWeight(FontWeight.Medium).width('100%')
        Column({ space: 3 }) {
          ForEach([0, 1, 2, 3], (ri: number) => {
            Row({ space: 2 }) {
              Text(this.channelNames.length > ri ? this.channelNames[ri].substring(0, 4) : `ch${ri}`)
                .fontSize(10).fontColor('#334155').width(34)
              ForEach(this.rowCells(ri), (cell: Cell) => {
                Text('')
                  .width(15)
                  .height(24)
                  .backgroundColor(this.cellColor(cell.r, cell.c, cell.vel))
                  .borderRadius(3)
                  .onClick(() => { this.toggleCell(cell.r, cell.c); })
              }, (cell: Cell) => `${cell.r}-${cell.c}-${cell.vel}`)
            }
            .width('100%')
          })
        }.width('100%').padding(6).backgroundColor('#f1f5f9').borderRadius(6)

        Row({ space: 4 }) {
          Button('Four on floor').fontSize(10).height(28).backgroundColor('#7c3aed').onClick(() => { this.loadPreset('four'); })
          Button('Breakbeat').fontSize(10).height(28).backgroundColor('#7c3aed').onClick(() => { this.loadPreset('break'); })
          Button('Clap & hat').fontSize(10).height(28).backgroundColor('#7c3aed').onClick(() => { this.loadPreset('clap'); })
          Button('Clear').fontSize(10).height(28).backgroundColor('#6b7280').onClick(() => { this.loadPreset('empty'); })
        }.width('100%')

        // transport
        Row({ space: 6 }) {
          Button(this.playing ? 'Stop' : 'Play → Speaker').fontSize(12).height(34).backgroundColor(this.playing ? '#ef4444' : '#059669').onClick(() => {
            if (this.playing) {
              this.stopPlay();
            } else {
              this.startPlay();
            }
          })
          Button('Render again').fontSize(12).height(34).backgroundColor('#7c3aed').onClick(() => { this.renderNow(); })
          Button('Save loop.json').fontSize(12).height(34).backgroundColor('#2563eb').onClick(() => { this.saveLoop(); })
        }.width('100%')

        // parameters
        Row({ space: 6 }) {
          Text(`tempo ${this.tempo} BPM`).fontSize(11).width(108)
          Slider({ value: this.tempo, min: 50, max: 220, step: 1 }).layoutWeight(1).onChange((v: number) => {
            this.tempo = Math.round(v);
            this.renderNow();
            if (this.playing) {
              this.startPlay();
            }
          })
        }.width('100%')
        Row({ space: 6 }) {
          Text(`swing ${this.swing.toFixed(2)}`).fontSize(11).width(108)
          Slider({ value: this.swing, min: 0, max: 0.9, step: 0.05 }).layoutWeight(1).onChange((v: number) => {
            this.swing = Math.round(v * 100) / 100;
            this.renderNow();
            if (this.playing) {
              this.startPlay();
            }
          })
        }.width('100%')
        Row({ space: 6 }) {
          Text(`pitch ${this.pitch} ct`).fontSize(11).width(108)
          Slider({ value: this.pitch, min: -1200, max: 1200, step: 50 }).layoutWeight(1).onChange((v: number) => {
            this.pitch = Math.round(v);
            this.renderNow();
            if (this.playing) {
              this.startPlay();
            }
          })
        }.width('100%')
        Row({ space: 6 }) {
          Text('pattern bars').fontSize(11).width(80)
          Button('1 bar').fontSize(11).height(26).backgroundColor(this.bars === 1 ? '#8b5cf6' : '#e2e8f0').fontColor(this.bars === 1 ? '#ffffff' : '#1e293b').onClick(() => {
            this.bars = 1;
            this.renderNow();
            if (this.playing) {
              this.startPlay();
            }
          })
          Button('2 bars').fontSize(11).height(26).backgroundColor(this.bars === 2 ? '#8b5cf6' : '#e2e8f0').fontColor(this.bars === 2 ? '#ffffff' : '#1e293b').onClick(() => {
            this.bars = 2;
            this.renderNow();
            if (this.playing) {
              this.startPlay();
            }
          })
        }.width('100%')

        // rendered waveform envelope (offline buffer from loopcraft-audio)
        Text('Waveform envelope (offline render buffer, 120 peaks)').fontSize(12).fontWeight(FontWeight.Medium).width('100%')
        Canvas(this.waveCtx)
          .width(340)
          .height(120)
          .backgroundColor('#0f172a')
          .borderRadius(6)
          .onReady(() => {
            this.waveReady = true;
            this.drawWave();
          })

        Row({ space: 6 }) {
          Text(`frames ${this.frames} · ${this.duration.toFixed(2)}s · ticks ${this.patternTicks}`).fontSize(10).width(170)
          Text(`peak ${this.peak} · rms ${this.rms} · ${this.lufs} LUFS`).fontSize(10).layoutWeight(1)
        }.width('100%')

        // spectrum from loopcraft-dsp Fft
        Text('Spectrum (loopcraft-dsp Fft, 32 log bands, 1024-pt Hann window)').fontSize(12).fontWeight(FontWeight.Medium).width('100%')
        Canvas(this.specCtx)
          .width(340)
          .height(110)
          .backgroundColor('#0f172a')
          .borderRadius(6)
          .onReady(() => {
            this.specReady = true;
            this.drawSpec();
          })

        Text('限制：音频仅在 OpenHarmony 设备上通过系统 OHAudio 渲染器 (libohaudio.so, AUDIOSTREAM_USAGE_MUSIC, 44.1 kHz stereo s16le) 输出；当前环境未在真机验证。上游 egui 桌面 UI、音频文件、MIDI 端口与插件不在此移植内。')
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
