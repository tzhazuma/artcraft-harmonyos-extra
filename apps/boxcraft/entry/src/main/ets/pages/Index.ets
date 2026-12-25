import box from 'libboxcraft.so';
import common from '@ohos.app.ability.common';

interface VersionInfo {
  ok: boolean;
  bridge: string;
  version: string;
  upstream_tag: string;
  upstream_commit: string;
  crates: string[];
}

interface Choice {
  value: string;
  label: string;
}

interface Choices {
  ok: boolean;
  networks: Choice[];
  architectures: Choice[];
  firmwares: Choice[];
  displays: Choice[];
  secure_boots: Choice[];
  disk_controllers: Choice[];
  clocks: Choice[];
  guest_resets: Choice[];
  boot_menus: Choice[];
  boot_orders: Choice[];
  vram_choices_mib: number[];
  max_auto_snapshots: number;
  max_network_delay_ms: number;
}

interface ProcIn {
  sockets: number;
  threads: number;
}

interface Cfg {
  name: string;
  guest: string;
  cpus: number;
  memory_mib: number;
  disk_gib: number;
  network: string;
  architecture: string;
  firmware: string;
  display: string;
  auto_snapshots: number;
  tpm: boolean;
  secure_boot: string;
  sound: boolean;
  microphone: boolean;
  balloon: boolean;
  overcommit: boolean;
  watchdog: boolean;
  rng: boolean;
  autostart: boolean;
  monitors: number;
  vram_mib: number | null;
  processor: ProcIn;
  cpu_affinity: string;
  network_delay_ms: number;
  idle_pause_minutes: number | null;
  notes: string;
  group: string;
}

interface Derived {
  legacy_pc: boolean;
  agent_channel: boolean;
  agent_by_default: boolean;
  balloon_floor_mib: number;
  data_disk_limit: number;
  cpu_affinity_text: string;
  virtualization_exposed: boolean;
  cpu_priority_nice: number | null;
  network_label: string;
  architecture_label: string;
  firmware_label: string;
  display_label: string;
  cpu_model_label: string;
  network_card_device: string;
  secure_boot_label: string;
  clock_label: string;
}

interface ExistingInfo {
  count: number;
  has_name: boolean;
  free_name: string;
}

interface EvalResp {
  ok: boolean;
  error: string;
  valid: boolean;
  firmware_ok: boolean;
  firmware_error: string;
  library_valid: boolean;
  library_error: string;
  existing: ExistingInfo;
  derived: Derived;
  utc_label: string;
  seconds: number;
}

interface EvalReq {
  config: Cfg;
  host_allows: boolean;
  existing_names: string[];
  seconds: number;
}

interface SnapShot {
  guest: string;
  cpus: number;
  memory_mib: number;
  network: string;
  display: string;
  watchdog: boolean;
}

interface SnapReq {
  mode: string;
  config: Cfg;
  snapshot: SnapShot | null;
}

interface SnapResp {
  ok: boolean;
  error: string;
  mode: string;
  valid: boolean;
  firmware_ok: boolean;
  snapshot: SnapShot;
  config: Cfg;
}

interface LibConfigs {
  configs: Cfg[];
  created: number[];
}

interface LibMachine {
  id: string;
  name: string;
  guest: string;
  memory_mib: number;
  cpus: number;
  created_label: string | null;
  data_disk_limit: number;
  legacy_pc: boolean;
}

interface LibResp {
  ok: boolean;
  error: string;
  count: number;
  valid: boolean;
  machines: LibMachine[];
}

@Entry
@Component
struct Index {
  @State versionLine: string = '';
  @State status: string = 'ready';
  @State name: string = 'OpenHarmony Build VM';
  @State guest: string = 'Linux';
  @State cpus: number = 4;
  @State mem: number = 4096;
  @State disk: number = 40;
  @State network: string = 'nat';
  @State arch: string = 'x86_64';
  @State firmware: string = 'uefi';
  @State display: string = 'virtio';
  @State secureBoot: string = 'off';
  @State autoSnaps: number = 2;
  @State sockets: number = 1;
  @State threads: number = 1;
  @State tpm: boolean = true;
  @State sound: boolean = false;
  @State mic: boolean = false;
  @State balloon: boolean = true;
  @State overcommit: boolean = false;
  @State watchdog: boolean = true;
  @State rng: boolean = true;
  @State autostart: boolean = false;
  @State hostAllows: boolean = true;
  @State affinity: string = '0-3';
  @State netDelay: number = 0;
  @State idlePause: number = 0;
  @State notes: string = '';
  @State group: string = '';
  @State names: string[] = ['OpenHarmony Build VM', 'Test Box'];
  @State newName: string = 'Media Box';
  @State valid: boolean = true;
  @State errText: string = '';
  @State fwOk: boolean = true;
  @State fwErr: string = '';
  @State utcLabel: string = '';
  @State derivedLines: string[] = [];
  @State hasName: boolean = false;
  @State freeName: string = '';
  @State snapJson: string = '';
  @State snapText: string = 'no snapshot captured yet';
  @State libText: string = '';
  @State netOpts: Choice[] = [];
  @State archOpts: Choice[] = [];
  @State fwOpts: Choice[] = [];
  @State dispOpts: Choice[] = [];
  @State sbOpts: Choice[] = [];
  @State dcOpts: Choice[] = [];
  @State diskController: string = 'sata';

  private filesDir: string = '';

  aboutToAppear(): void {
    try {
      const ctx = getContext(this) as common.UIAbilityContext;
      this.filesDir = ctx.filesDir;
    } catch (e) {
      this.filesDir = '';
    }
    try {
      const v = JSON.parse(box.version()) as VersionInfo;
      this.versionLine = `${v.bridge} ${v.version} · upstream ${v.upstream_tag} @ ${v.upstream_commit.substring(0, 10)} (${v.crates.join(', ')})`;
    } catch (e) {
      this.versionLine = 'version query failed';
    }
    try {
      const ch = JSON.parse(box.choices()) as Choices;
      this.netOpts = ch.networks;
      this.archOpts = ch.architectures;
      this.fwOpts = ch.firmwares;
      this.dispOpts = ch.displays;
      this.sbOpts = ch.secure_boots;
      this.dcOpts = ch.disk_controllers;
    } catch (e) {
      this.status = 'choices failed';
    }
    this.evalNow();
  }

  private cfg(): Cfg {
    const c: Cfg = {
      name: this.name,
      guest: this.guest,
      cpus: this.cpus,
      memory_mib: this.mem,
      disk_gib: this.disk,
      network: this.network,
      architecture: this.arch,
      firmware: this.firmware,
      display: this.display,
      auto_snapshots: this.autoSnaps,
      tpm: this.tpm,
      secure_boot: this.secureBoot,
      sound: this.sound,
      microphone: this.mic,
      balloon: this.balloon,
      overcommit: this.overcommit,
      watchdog: this.watchdog,
      rng: this.rng,
      autostart: this.autostart,
      monitors: 1,
      vram_mib: null,
      processor: { sockets: this.sockets, threads: this.threads },
      cpu_affinity: this.affinity,
      network_delay_ms: this.netDelay,
      idle_pause_minutes: this.idlePause > 0 ? this.idlePause : null,
      notes: this.notes,
      group: this.group,
    };
    return c;
  }

  private evalNow(): void {
    try {
      const req: EvalReq = {
        config: this.cfg(),
        host_allows: this.hostAllows,
        existing_names: this.names,
        seconds: Math.floor(Date.now() / 1000),
      };
      const r = JSON.parse(box.evaluate(JSON.stringify(req))) as EvalResp;
      if (!r.ok) {
        this.status = 'evaluate error: ' + r.error;
        return;
      }
      this.valid = r.valid;
      this.errText = r.error;
      this.fwOk = r.firmware_ok;
      this.fwErr = r.firmware_error;
      this.utcLabel = r.utc_label;
      this.hasName = r.existing.has_name;
      this.freeName = r.existing.free_name;
      this.derivedLines = [
        `legacy_pc: ${r.derived.legacy_pc ? 'yes' : 'no'} · guest agent: ${r.derived.agent_channel ? 'on' : 'off'} (default ${r.derived.agent_by_default ? 'on' : 'off'})`,
        `balloon floor: ${r.derived.balloon_floor_mib} MiB · data-disk slots: ${r.derived.data_disk_limit}`,
        `CPU affinity: "${r.derived.cpu_affinity_text}" · virt exposed: ${r.derived.virtualization_exposed ? 'yes' : 'no'}`,
        `network: ${r.derived.network_label} via ${r.derived.network_card_device} · arch: ${r.derived.architecture_label}`,
        `firmware: ${r.derived.firmware_label} · display: ${r.derived.display_label} · secure boot: ${r.derived.secure_boot_label}`,
        `clock: ${r.derived.clock_label} · CPU model: ${r.derived.cpu_model_label}`,
        `library name "${this.name}": ${r.existing.has_name ? 'taken' : 'free'} · suggested: ${r.existing.free_name}`,
        `stamp: ${r.utc_label}`,
      ];
      this.status = r.valid ? 'definition valid' : 'definition needs attention';
    } catch (e) {
      this.status = 'evaluate failed';
    }
  }

  private chipBg(active: boolean): string {
    return active ? '#2563eb' : '#e2e8f0';
  }

  private chipFg(active: boolean): string {
    return active ? '#ffffff' : '#1e293b';
  }

  private setField(key: string, value: string): void {
    if (key === 'name') {
      this.name = value;
    } else if (key === 'guest') {
      this.guest = value;
    } else if (key === 'affinity') {
      this.affinity = value;
    } else if (key === 'notes') {
      this.notes = value;
    } else if (key === 'group') {
      this.group = value;
    }
    this.evalNow();
  }

  private addName(): void {
    const n = this.newName.trim();
    if (n.length === 0) {
      return;
    }
    const next: string[] = [];
    for (let i = 0; i < this.names.length; i++) {
      next.push(this.names[i]);
    }
    next.push(n);
    this.names = next;
    this.evalNow();
  }

  private captureSnap(): void {
    try {
      const req: SnapReq = { mode: 'capture', config: this.cfg(), snapshot: null };
      const r = JSON.parse(box.snapshot(JSON.stringify(req))) as SnapResp;
      if (!r.ok) {
        this.snapText = 'capture failed: ' + r.error;
        return;
      }
      this.snapJson = JSON.stringify(r.snapshot);
      this.snapText = `captured: ${r.snapshot.guest}, ${r.snapshot.cpus} vCPU, ${r.snapshot.memory_mib} MiB, ${r.snapshot.network}, watchdog=${r.snapshot.watchdog}`;
      this.status = 'SnapshotHardware::from_definition ok';
    } catch (e) {
      this.snapText = 'capture threw';
    }
  }

  private restoreSnap(): void {
    if (this.snapJson.length === 0) {
      this.snapText = 'capture a snapshot first';
      return;
    }
    try {
      const snap = JSON.parse(this.snapJson) as SnapShot;
      const req: SnapReq = { mode: 'restore', config: this.cfg(), snapshot: snap };
      const r = JSON.parse(box.snapshot(JSON.stringify(req))) as SnapResp;
      if (!r.ok) {
        this.snapText = 'restore failed: ' + r.error;
        return;
      }
      const c = r.config;
      this.guest = c.guest;
      this.cpus = c.cpus;
      this.mem = c.memory_mib;
      this.network = c.network;
      this.display = c.display;
      this.watchdog = c.watchdog;
      this.valid = r.valid;
      this.fwOk = r.firmware_ok;
      this.snapText = `restored via SnapshotHardware::apply_to → guest ${c.guest}, ${c.cpus} vCPU, ${c.memory_mib} MiB`;
      this.evalNow();
    } catch (e) {
      this.snapText = 'restore threw';
    }
  }

  private checkLibrary(duplicate: boolean): void {
    try {
      const a = this.cfg();
      const b = this.cfg();
      b.name = duplicate ? this.name : this.name + ' clone';
      const req: LibConfigs = { configs: [a, b], created: [1766000000, 1766003600] };
      const r = JSON.parse(box.library(JSON.stringify(req))) as LibResp;
      if (!r.ok) {
        this.libText = 'error: ' + r.error;
        return;
      }
      let line = `Library::validate → valid=${r.valid} (${r.count} machines)`;
      if (!r.valid) {
        line += ` · ${r.error}`;
      }
      for (let i = 0; i < r.machines.length; i++) {
        const m = r.machines[i];
        line += `\n${i + 1}. ${m.name} [${m.id.substring(0, 8)}] ${m.guest} ${m.cpus}cpu/${m.memory_mib}MiB · slots ${m.data_disk_limit}${m.created_label !== null ? ' · ' + m.created_label : ''}`;
      }
      this.libText = line;
    } catch (e) {
      this.libText = 'library check threw';
    }
  }

  @Builder
  choiceRow(label: string, opts: Choice[], current: string, key: string) {
    Column({ space: 3 }) {
      Text(label).fontSize(11).fontColor('#475569').width('100%')
      Flex({ wrap: FlexWrap.Wrap }) {
        ForEach(opts, (c: Choice) => {
          Button(c.label)
            .fontSize(10)
            .height(24)
            .margin({ right: 4, bottom: 4 })
            .padding({ left: 8, right: 8 })
            .backgroundColor(this.chipBg(current === c.value))
            .fontColor(this.chipFg(current === c.value))
            .onClick(() => {
              if (key === 'network') {
                this.network = c.value;
              } else if (key === 'arch') {
                this.arch = c.value;
              } else if (key === 'firmware') {
                this.firmware = c.value;
              } else if (key === 'display') {
                this.display = c.value;
              } else if (key === 'secure_boot') {
                this.secureBoot = c.value;
              } else if (key === 'disk_controller') {
                this.diskController = c.value;
              }
              this.evalNow();
            })
        })
      }.width('100%')
    }.width('100%')
  }

  build() {
    Scroll() {
      Column({ space: 8 }) {
        Text('BoxCraft Core').fontSize(26).fontWeight(FontWeight.Bold).width('100%')
        Text('Virtual machine definition & library planner · upstream boxcraft-model').fontSize(11).fontColor('#475569').width('100%')
        Text(this.versionLine).fontSize(10).fontColor('#555555').width('100%')
        Text(this.status).fontSize(11).fontColor('#0f766e').width('100%')

        // validation summary card
        Row({ space: 8 }) {
          Text(this.valid ? 'VALID' : 'INVALID').fontSize(12).fontWeight(FontWeight.Bold)
            .fontColor(this.valid ? '#166534' : '#b91c1c')
          Text(this.fwOk ? 'firmware ✓' : 'firmware ✗ ' + this.fwErr).fontSize(11).fontColor(this.fwOk ? '#166534' : '#b91c1c').layoutWeight(1)
        }.width('100%').padding(8).backgroundColor(this.valid && this.fwOk ? '#dcfce7' : '#fee2e2').borderRadius(6)
        if (this.errText.length > 0) {
          Text('Definition::validate → ' + this.errText).fontSize(11).fontColor('#b91c1c').width('100%')
        }

        // basic fields
        Text('Machine').fontSize(13).fontWeight(FontWeight.Medium).width('100%')
        Row({ space: 6 }) {
          Text('Name').fontSize(11).width(44)
          TextInput({ text: this.name }).fontSize(12).layoutWeight(1).onChange((v: string) => { this.setField('name', v); })
        }.width('100%')
        Row({ space: 6 }) {
          Text('Guest').fontSize(11).width(44)
          TextInput({ text: this.guest }).fontSize(12).layoutWeight(1).onChange((v: string) => { this.setField('guest', v); })
        }.width('100%')
        Row({ space: 6 }) {
          Text('Group').fontSize(11).width(44)
          TextInput({ text: this.group, placeholder: 'optional' }).fontSize(12).layoutWeight(1).onChange((v: string) => { this.setField('group', v); })
          Text('Affinity').fontSize(11).width(48)
          TextInput({ text: this.affinity, placeholder: '0-3,6' }).fontSize(12).layoutWeight(1).onChange((v: string) => { this.setField('affinity', v); })
        }.width('100%')

        Row({ space: 6 }) {
          Text(`vCPU ${this.cpus}`).fontSize(11).width(84)
          Slider({ value: this.cpus, min: 1, max: 32, step: 1 }).layoutWeight(1).onChange((v: number) => { this.cpus = Math.round(v); this.evalNow(); })
        }.width('100%')
        Row({ space: 6 }) {
          Text(`memory ${this.mem} MiB`).fontSize(11).width(112)
          Slider({ value: this.mem, min: 256, max: 16384, step: 256 }).layoutWeight(1).onChange((v: number) => { this.mem = Math.round(v); this.evalNow(); })
        }.width('100%')
        Row({ space: 6 }) {
          Text(`disk ${this.disk} GiB`).fontSize(11).width(96)
          Slider({ value: this.disk, min: 1, max: 1024, step: 1 }).layoutWeight(1).onChange((v: number) => { this.disk = Math.round(v); this.evalNow(); })
        }.width('100%')
        Row({ space: 6 }) {
          Text(`sockets ${this.sockets}`).fontSize(11).width(84)
          Slider({ value: this.sockets, min: 1, max: 4, step: 1 }).layoutWeight(1).onChange((v: number) => { this.sockets = Math.round(v); this.evalNow(); })
          Text(`threads ${this.threads}`).fontSize(11).width(72)
          Slider({ value: this.threads, min: 1, max: 2, step: 1 }).layoutWeight(1).onChange((v: number) => { this.threads = Math.round(v); this.evalNow(); })
        }.width('100%')
        Row({ space: 6 }) {
          Text(`auto snapshots ${this.autoSnaps}`).fontSize(11).width(120)
          Slider({ value: this.autoSnaps, min: 0, max: 32, step: 1 }).layoutWeight(1).onChange((v: number) => { this.autoSnaps = Math.round(v); this.evalNow(); })
        }.width('100%')
        Row({ space: 6 }) {
          Text(`network delay ${this.netDelay} ms`).fontSize(11).width(132)
          Slider({ value: this.netDelay, min: 0, max: 1000, step: 10 }).layoutWeight(1).onChange((v: number) => { this.netDelay = Math.round(v); this.evalNow(); })
        }.width('100%')
        Row({ space: 6 }) {
          Text(`idle pause ${this.idlePause} min`).fontSize(11).width(124)
          Slider({ value: this.idlePause, min: 0, max: 1440, step: 15 }).layoutWeight(1).onChange((v: number) => { this.idlePause = Math.round(v); this.evalNow(); })
        }.width('100%')

        this.choiceRow('Network (boxcraft_model::Network)', this.netOpts, this.network, 'network')
        this.choiceRow('Architecture', this.archOpts, this.arch, 'arch')
        this.choiceRow('Firmware', this.fwOpts, this.firmware, 'firmware')
        this.choiceRow('Display adapter', this.dispOpts, this.display, 'display')
        this.choiceRow('Secure Boot', this.sbOpts, this.secureBoot, 'secure_boot')
        this.choiceRow('Disk controller', this.dcOpts, this.diskController, 'disk_controller')

        // feature toggles
        Text('Devices & policy').fontSize(13).fontWeight(FontWeight.Medium).width('100%')
        Row({ space: 6 }) {
          Text('TPM 2.0').fontSize(11).width(92)
          Toggle({ type: ToggleType.Switch, isOn: this.tpm }).onChange((isOn: boolean) => { this.tpm = isOn; this.evalNow(); })
          Text('Balloon').fontSize(11).width(56)
          Toggle({ type: ToggleType.Switch, isOn: this.balloon }).onChange((isOn: boolean) => { this.balloon = isOn; this.evalNow(); })
          Text('Overcommit').fontSize(11).width(72)
          Toggle({ type: ToggleType.Switch, isOn: this.overcommit }).onChange((isOn: boolean) => { this.overcommit = isOn; this.evalNow(); })
        }.width('100%')
        Row({ space: 6 }) {
          Text('Sound').fontSize(11).width(92)
          Toggle({ type: ToggleType.Switch, isOn: this.sound }).onChange((isOn: boolean) => { this.sound = isOn; if (!isOn) { this.mic = false; } this.evalNow(); })
          Text('Mic').fontSize(11).width(56)
          Toggle({ type: ToggleType.Switch, isOn: this.mic }).onChange((isOn: boolean) => { this.mic = isOn; this.evalNow(); })
          Text('Watchdog').fontSize(11).width(72)
          Toggle({ type: ToggleType.Switch, isOn: this.watchdog }).onChange((isOn: boolean) => { this.watchdog = isOn; this.evalNow(); })
        }.width('100%')
        Row({ space: 6 }) {
          Text('RNG').fontSize(11).width(92)
          Toggle({ type: ToggleType.Switch, isOn: this.rng }).onChange((isOn: boolean) => { this.rng = isOn; this.evalNow(); })
          Text('Autostart').fontSize(11).width(56)
          Toggle({ type: ToggleType.Switch, isOn: this.autostart }).onChange((isOn: boolean) => { this.autostart = isOn; this.evalNow(); })
          Text('Host virt').fontSize(11).width(60)
          Toggle({ type: ToggleType.Switch, isOn: this.hostAllows }).onChange((isOn: boolean) => { this.hostAllows = isOn; this.evalNow(); })
        }.width('100%')

        // derived facts from the real model
        Text('Derived facts (boxcraft-model)').fontSize(13).fontWeight(FontWeight.Medium).width('100%')
        Column({ space: 3 }) {
          ForEach(this.derivedLines, (line: string) => {
            Text(line).fontSize(10).fontColor('#1e293b').width('100%')
          })
        }.width('100%').padding(8).backgroundColor('#f1f5f9').borderRadius(6)

        // snapshot hardware
        Text('Snapshot hardware (SnapshotHardware)').fontSize(13).fontWeight(FontWeight.Medium).width('100%')
        Row({ space: 6 }) {
          Button('Capture').fontSize(12).height(30).backgroundColor('#2563eb').onClick(() => { this.captureSnap(); })
          Button('Restore into config').fontSize(12).height(30).backgroundColor('#7c3aed').onClick(() => { this.restoreSnap(); })
        }.width('100%')
        Text(this.snapText).fontSize(10).fontColor('#334155').width('100%')
        if (this.snapJson.length > 0) {
          Text(this.snapJson).fontSize(9).fontFamily('monospace').fontColor('#0f172a').width('100%').padding(6).backgroundColor('#eef2ff').borderRadius(6)
        }

        // library
        Text('Library naming & validation (boxcraft_model::Library)').fontSize(13).fontWeight(FontWeight.Medium).width('100%')
        Row({ space: 6 }) {
          TextInput({ text: this.newName, placeholder: 'machine name' }).fontSize(12).layoutWeight(1).onChange((v: string) => { this.newName = v; })
          Button('Add to names').fontSize(11).height(30).backgroundColor('#059669').onClick(() => { this.addName(); })
        }.width('100%')
        Text(`Existing names (${this.names.length}): ${this.names.join(', ')} · has_name=${this.hasName} · free_name=${this.freeName}`)
          .fontSize(10).fontColor('#334155').width('100%')
        Row({ space: 6 }) {
          Button('Validate duplicate').fontSize(11).height(30).backgroundColor('#ef4444').onClick(() => { this.checkLibrary(true); })
          Button('Validate unique').fontSize(11).height(30).backgroundColor('#059669').onClick(() => { this.checkLibrary(false); })
        }.width('100%')
        if (this.libText.length > 0) {
          Text(this.libText).fontSize(10).fontFamily('monospace').fontColor('#111827').width('100%').padding(6).backgroundColor('#f1f5f9').borderRadius(6)
        }

        Text('Limitation: this ArkUI workbench drives the real upstream boxcraft-model crate (Definition validation, firmware checks, SnapshotHardware, Library, balloon floor, affinity) through C ABI -> NAPI. No hypervisor, QEMU or guest runs on the device; the egui desktop UI and host backends are not part of this port.')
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
