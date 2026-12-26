/**
 * ESP32 Pin Finder — Interactive Relay Discovery Studio
 * Mendukung 3 mode transport:
 *   1. USB Bridge (Python server.py + pyserial — semua browser)
 *   2. Web Serial API (Chrome/Edge langsung tanpa pyserial)
 *   3. Simulasi Lokal (uji UI tanpa perangkat ESP32)
 */

(() => {
  "use strict";

  const STORAGE_KEY = "esp32_pin_finder_v1_state";
  const SVG_NS = "http://www.w3.org/2000/svg";

  // ========================================================================
  // DEFINISI 38 PIN BOARD ESP32 (SESUAI KOORDINAT PERSIS FIGMA SVG)
  // ========================================================================
  const BOARD_PINS = [
    // --- SISI KIRI (cx = 22, y = 52..484 step 24) ---
    { id: "L01", side: "left", index: 1, label: "3V3", gpio: null, cx: 22, cy: 52, category: "power", testable: false, shortNote: "Power 3.3V", desc: "Output tegangan 3.3V dari regulator AMS1117. Bukan pin sinyal GPIO." },
    { id: "L02", side: "left", index: 2, label: "EN", gpio: null, cx: 22, cy: 76, category: "control", testable: false, shortNote: "Chip Reset", desc: "Pin Enable / Reset chip ESP32 (Active-LOW). Bukan pin GPIO output." },
    { id: "L03", side: "left", index: 3, label: "VP", gpio: 36, cx: 22, cy: 100, category: "input_only", testable: false, shortNote: "Input Only", desc: "GPIO 36 (SENSOR_VP) hanya mendukung INPUT (ADC1). Tidak memiliki driver output relay." },
    { id: "L04", side: "left", index: 4, label: "VN", gpio: 39, cx: 22, cy: 124, category: "input_only", testable: false, shortNote: "Input Only", desc: "GPIO 39 (SENSOR_VN) hanya mendukung INPUT (ADC1). Tidak memiliki driver output relay." },
    { id: "L05", side: "left", index: 5, label: "34", gpio: 34, cx: 22, cy: 148, category: "input_only", testable: false, shortNote: "Input Only", desc: "GPIO 34 adalah pin INPUT-ONLY pada ESP32. Tidak bisa menyalakan relay." },
    { id: "L06", side: "left", index: 6, label: "35", gpio: 35, cx: 22, cy: 172, category: "input_only", testable: false, shortNote: "Input Only", desc: "GPIO 35 adalah pin INPUT-ONLY pada ESP32. Tidak bisa menyalakan relay." },
    { id: "L07", side: "left", index: 7, label: "32", gpio: 32, cx: 22, cy: 196, category: "safe", testable: true, shortNote: "GPIO Aman", desc: "GPIO 32 — Sangat aman untuk kontrol relay (bebas strapping boot, ADC1)." },
    { id: "L08", side: "left", index: 8, label: "33", gpio: 33, cx: 22, cy: 220, category: "safe", testable: true, shortNote: "GPIO Aman", desc: "GPIO 33 — Sangat aman untuk kontrol relay (bebas strapping boot, ADC1)." },
    { id: "L09", side: "left", index: 9, label: "25", gpio: 25, cx: 22, cy: 244, category: "safe", testable: true, shortNote: "GPIO Aman", desc: "GPIO 25 — Sangat aman untuk kontrol relay (DAC1 / GPIO umum)." },
    { id: "L10", side: "left", index: 10, label: "26", gpio: 26, cx: 22, cy: 268, category: "safe", testable: true, shortNote: "GPIO Aman", desc: "GPIO 26 — Sangat aman untuk kontrol relay (DAC2 / GPIO umum)." },
    { id: "L11", side: "left", index: 11, label: "27", gpio: 27, cx: 22, cy: 292, category: "safe", testable: true, shortNote: "GPIO Aman", desc: "GPIO 27 — Sangat aman untuk kontrol relay." },
    { id: "L12", side: "left", index: 12, label: "14", gpio: 14, cx: 22, cy: 316, category: "safe", testable: true, shortNote: "GPIO Aman", desc: "GPIO 14 — Aman untuk kontrol relay (mengeluarkan pulsa singkat saat boot)." },
    { id: "L13", side: "left", index: 13, label: "12", gpio: 12, cx: 22, cy: 340, category: "safe_caution", testable: true, shortNote: "Strapping", desc: "GPIO 12 — Dapat mengendalikan relay. Catatan: pin strapping MTDI (jangan ditarik HIGH saat boot)." },
    { id: "L14", side: "left", index: 14, label: "GND", gpio: null, cx: 22, cy: 364, category: "ground", testable: false, shortNote: "Ground 0V", desc: "Ground referensi 0V." },
    { id: "L15", side: "left", index: 15, label: "13", gpio: 13, cx: 22, cy: 388, category: "safe", testable: true, shortNote: "GPIO Aman", desc: "GPIO 13 — Sangat aman untuk kontrol relay." },
    { id: "L16", side: "left", index: 16, label: "SD2", gpio: 9, cx: 22, cy: 412, category: "flash", testable: false, shortNote: "SPI Flash", desc: "GPIO 9 (SD2) terhubung ke memori SPI Flash internal. Dilindungi agar ESP32 tidak crash." },
    { id: "L17", side: "left", index: 17, label: "SD3", gpio: 10, cx: 22, cy: 436, category: "flash", testable: false, shortNote: "SPI Flash", desc: "GPIO 10 (SD3) terhubung ke memori SPI Flash internal. Dilindungi agar ESP32 tidak crash." },
    { id: "L18", side: "left", index: 18, label: "CMD", gpio: 11, cx: 22, cy: 460, category: "flash", testable: false, shortNote: "SPI Flash", desc: "GPIO 11 (CMD) terhubung ke memori SPI Flash internal. Dilindungi agar ESP32 tidak crash." },
    { id: "L19", side: "left", index: 19, label: "5V", gpio: null, cx: 22, cy: 484, category: "power", testable: false, shortNote: "Power 5V", desc: "Jalur daya 5V / VIN dari port Micro-USB atau adaptor eksternal." },

    // --- SISI KANAN (cx = 258, y = 52..484 step 24) ---
    { id: "R01", side: "right", index: 1, label: "GND", gpio: null, cx: 258, cy: 52, category: "ground", testable: false, shortNote: "Ground 0V", desc: "Ground referensi 0V." },
    { id: "R02", side: "right", index: 2, label: "23", gpio: 23, cx: 258, cy: 76, category: "safe", testable: true, shortNote: "GPIO Aman", desc: "GPIO 23 — Sangat aman untuk kontrol relay (VSPI MOSI)." },
    { id: "R03", side: "right", index: 3, label: "22", gpio: 22, cx: 258, cy: 100, category: "safe", testable: true, shortNote: "GPIO Aman", desc: "GPIO 22 — Sangat aman untuk kontrol relay (I2C SCL)." },
    { id: "R04", side: "right", index: 4, label: "TXD", gpio: 1, cx: 258, cy: 124, category: "uart", testable: false, shortNote: "USB TX0", desc: "GPIO 1 (TXD0) digunakan untuk komunikasi USB Serial ke PC. Dilindungi agar koneksi tidak putus." },
    { id: "R05", side: "right", index: 5, label: "RXD", gpio: 3, cx: 258, cy: 148, category: "uart", testable: false, shortNote: "USB RX0", desc: "GPIO 3 (RXD0) digunakan untuk komunikasi USB Serial dari PC. Dilindungi agar koneksi tidak putus." },
    { id: "R06", side: "right", index: 6, label: "21", gpio: 21, cx: 258, cy: 172, category: "safe", testable: true, shortNote: "GPIO Aman", desc: "GPIO 21 — Sangat aman untuk kontrol relay (I2C SDA)." },
    { id: "R07", side: "right", index: 7, label: "GND", gpio: null, cx: 258, cy: 196, category: "ground", testable: false, shortNote: "Ground 0V", desc: "Ground referensi 0V." },
    { id: "R08", side: "right", index: 8, label: "19", gpio: 19, cx: 258, cy: 220, category: "safe", testable: true, shortNote: "GPIO Aman", desc: "GPIO 19 — Sangat aman untuk kontrol relay (VSPI MISO)." },
    { id: "R09", side: "right", index: 9, label: "18", gpio: 18, cx: 258, cy: 244, category: "safe", testable: true, shortNote: "GPIO Aman", desc: "GPIO 18 — Sangat aman untuk kontrol relay (VSPI CLK)." },
    { id: "R10", side: "right", index: 10, label: "5", gpio: 5, cx: 258, cy: 268, category: "safe", testable: true, shortNote: "GPIO Aman", desc: "GPIO 5 — Aman untuk kontrol relay (VSPI CS · pulsa singkat saat boot)." },
    { id: "R11", side: "right", index: 11, label: "17", gpio: 17, cx: 258, cy: 292, category: "safe", testable: true, shortNote: "GPIO Aman", desc: "GPIO 17 — Sangat aman untuk kontrol relay (UART2 TX)." },
    { id: "R12", side: "right", index: 12, label: "16", gpio: 16, cx: 258, cy: 316, category: "safe", testable: true, shortNote: "GPIO Aman", desc: "GPIO 16 — Sangat aman untuk kontrol relay (UART2 RX)." },
    { id: "R13", side: "right", index: 13, label: "4", gpio: 4, cx: 258, cy: 340, category: "safe", testable: true, shortNote: "GPIO Aman", desc: "GPIO 4 — Sangat aman untuk kontrol relay." },
    { id: "R14", side: "right", index: 14, label: "0", gpio: 0, cx: 258, cy: 364, category: "boot", testable: false, shortNote: "BOOT Pin", desc: "GPIO 0 terhubung ke tombol BOOT (strapping mode flash). Tidak disarankan untuk relay." },
    { id: "R15", side: "right", index: 15, label: "2", gpio: 2, cx: 258, cy: 388, category: "safe_caution", testable: true, shortNote: "LED / Strap", desc: "GPIO 2 — Aman untuk relay (terhubung ke LED onboard biru & strapping boot)." },
    { id: "R16", side: "right", index: 16, label: "15", gpio: 15, cx: 258, cy: 412, category: "safe_caution", testable: true, shortNote: "Strapping", desc: "GPIO 15 — Aman untuk relay (strapping boot · pulsa singkat saat menyala)." },
    { id: "R17", side: "right", index: 17, label: "SD1", gpio: 8, cx: 258, cy: 436, category: "flash", testable: false, shortNote: "SPI Flash", desc: "GPIO 8 (SD1) terhubung ke memori SPI Flash internal. Dilindungi agar ESP32 tidak crash." },
    { id: "R18", side: "right", index: 18, label: "SD0", gpio: 7, cx: 258, cy: 460, category: "flash", testable: false, shortNote: "SPI Flash", desc: "GPIO 7 (SD0) terhubung ke memori SPI Flash internal. Dilindungi agar ESP32 tidak crash." },
    { id: "R19", side: "right", index: 19, label: "CLK", gpio: 6, cx: 258, cy: 484, category: "flash", testable: false, shortNote: "SPI Flash", desc: "GPIO 6 (CLK) terhubung ke memori SPI Flash internal. Dilindungi agar ESP32 tidak crash." }
  ];

  const SAFE_PINS = BOARD_PINS.filter((p) => p.testable);
  const PIN_BY_ID = new Map(BOARD_PINS.map((p) => [p.id, p]));
  const PIN_BY_GPIO = new Map(BOARD_PINS.filter((p) => p.gpio !== null).map((p) => [p.gpio, p]));

  // ========================================================================
  // STATE APLIKASI
  // ========================================================================
  const state = {
    transport: "bridge", // "bridge" | "webserial" | "sim"
    pyserialAvailable: false,
    connected: false,
    connectedLabel: "",
    deviceInfo: null,

    relayLogic: "LOW", // "LOW" | "HIGH"
    clickMode: "PULSE", // "PULSE" | "TOGGLE"
    pulseMs: 800,
    highlightSafeOnly: false,
    uiSound: true,

    selectedPinId: null,
    activeGpios: new Set(), // GPIO yang sedang ON di hardware / simulasi
    simTimers: new Map(),

    // User-recorded findings keyed by GPIO number (string)
    // { status: "relay" | "empty", channel?: string, name?: string, logic?: "LOW"|"HIGH", note?: string, updatedAt: number }
    records: {},

    sortMode: "channel", // "channel" | "gpio"
    outputFormat: "summary", // "summary" | "csv" | "arduino" | "json"
    includeEmptyInOutput: false,
    manualOutputEdited: false,

    // Auto-Scan state
    scan: {
      running: false,
      paused: false,
      index: -1,
      timerId: null
    },

    // Web Serial handles
    webSerial: {
      port: null,
      reader: null,
      writer: null,
      readLoopActive: false
    },

    sse: null,
    logCount: 0
  };

  // ========================================================================
  // DOM REFERENCES
  // ========================================================================
  const el = {
    tabBridge: document.getElementById("tabBridge"),
    tabWebSerial: document.getElementById("tabWebSerial"),
    tabSim: document.getElementById("tabSim"),
    bridgeControls: document.getElementById("bridgeControls"),
    portSelect: document.getElementById("portSelect"),
    btnRefreshPorts: document.getElementById("btnRefreshPorts"),
    btnConnect: document.getElementById("btnConnect"),
    connStatusPill: document.getElementById("connStatusPill"),
    connStatusText: document.getElementById("connStatusText"),
    btnReleasePins: document.getElementById("btnReleasePins"),
    btnAllOff: document.getElementById("btnAllOff"),

    btnLogicLow: document.getElementById("btnLogicLow"),
    btnLogicHigh: document.getElementById("btnLogicHigh"),
    logicHint: document.getElementById("logicHint"),
    btnModePulse: document.getElementById("btnModePulse"),
    btnModeToggle: document.getElementById("btnModeToggle"),
    pulseDurationGroup: document.getElementById("pulseDurationGroup"),
    pulseMsInput: document.getElementById("pulseMsInput"),
    pulseMsLabel: document.getElementById("pulseMsLabel"),

    btnScanStart: document.getElementById("btnScanStart"),
    btnScanNext: document.getElementById("btnScanNext"),
    btnScanStop: document.getElementById("btnScanStop"),
    scanProgressText: document.getElementById("scanProgressText"),
    scanBarWrap: document.getElementById("scanBarWrap"),
    scanBarFill: document.getElementById("scanBarFill"),

    inspSafetyBadge: document.getElementById("inspSafetyBadge"),
    inspEmptyState: document.getElementById("inspEmptyState"),
    inspContent: document.getElementById("inspContent"),
    inspTitle: document.getElementById("inspTitle"),
    inspMeta: document.getElementById("inspMeta"),
    inspLiveState: document.getElementById("inspLiveState"),
    inspDesc: document.getElementById("inspDesc"),
    inspTestActions: document.getElementById("inspTestActions"),
    btnInspPulse: document.getElementById("btnInspPulse"),
    btnInspToggle: document.getElementById("btnInspToggle"),
    inspDecisionBlock: document.getElementById("inspDecisionBlock"),
    btnMarkRelay: document.getElementById("btnMarkRelay"),
    btnMarkEmpty: document.getElementById("btnMarkEmpty"),
    btnMarkReset: document.getElementById("btnMarkReset"),
    relayForm: document.getElementById("relayForm"),
    inputChannel: document.getElementById("inputChannel"),
    inputPinLogic: document.getElementById("inputPinLogic"),
    inputDeviceName: document.getElementById("inputDeviceName"),
    inputNote: document.getElementById("inputNote"),
    btnCancelRelayForm: document.getElementById("btnCancelRelayForm"),
    presetChips: document.getElementById("presetChips"),

    statRelayCount: document.getElementById("statRelayCount"),
    statTestedCount: document.getElementById("statTestedCount"),
    statActivePill: document.getElementById("statActivePill"),
    statActivePins: document.getElementById("statActivePins"),
    chkHighlightSafe: document.getElementById("chkHighlightSafe"),
    chkUiSound: document.getElementById("chkUiSound"),

    calloutsLayer: document.getElementById("Interactive_Callouts_Layer"),
    padsLayer: document.getElementById("Interactive_Pads_Layer"),
    ledPowerSmd: document.getElementById("ledPowerSmd"),
    ledActivitySmd: document.getElementById("ledActivitySmd"),
    btnSvgRst: document.getElementById("Button_RST"),
    btnSvgBoot: document.getElementById("Button_BOOT"),

    relayList: document.getElementById("relayList"),
    btnSortList: document.getElementById("btnSortList"),
    btnManualAddToggle: document.getElementById("btnManualAddToggle"),
    manualAddForm: document.getElementById("manualAddForm"),
    manualPinSelect: document.getElementById("manualPinSelect"),
    manualChannelInput: document.getElementById("manualChannelInput"),
    manualNameInput: document.getElementById("manualNameInput"),

    plainTextOutput: document.getElementById("plainTextOutput"),
    manualEditFlag: document.getElementById("manualEditFlag"),
    btnResyncOutput: document.getElementById("btnResyncOutput"),
    chkIncludeEmpty: document.getElementById("chkIncludeEmpty"),
    btnCopyOutput: document.getElementById("btnCopyOutput"),
    btnDownloadOutput: document.getElementById("btnDownloadOutput"),
    btnClearAll: document.getElementById("btnClearAll"),

    serialLog: document.getElementById("serialLog"),
    logCountBadge: document.getElementById("logCountBadge"),
    rawCmdForm: document.getElementById("rawCmdForm"),
    rawCmdInput: document.getElementById("rawCmdInput"),
    toast: document.getElementById("toast")
  };

  // ========================================================================
  // AUDIO FEEDBACK RINGAN (WEB AUDIO API)
  // ========================================================================
  let audioCtx = null;
  function playUiTick(freq = 720, dur = 0.045) {
    if (!state.uiSound) return;
    try {
      if (!audioCtx) {
        const Ctx = window.AudioContext || window.webkitAudioContext;
        if (!Ctx) return;
        audioCtx = new Ctx();
      }
      if (audioCtx.state === "suspended") {
        audioCtx.resume();
      }
      const osc = audioCtx.createOscillator();
      const gain = audioCtx.createGain();
      osc.type = "triangle";
      osc.frequency.setValueAtTime(freq, audioCtx.currentTime);
      gain.gain.setValueAtTime(0.06, audioCtx.currentTime);
      gain.gain.exponentialRampToValueAtTime(0.001, audioCtx.currentTime + dur);
      osc.connect(gain);
      gain.connect(audioCtx.destination);
      osc.start();
      osc.stop(audioCtx.currentTime + dur);
    } catch {
      // Abaikan jika browser memblokir audio
    }
  }

  // ========================================================================
  // TOAST & SERIAL LOG
  // ========================================================================
  let toastTimer = null;
  function showToast(msg) {
    el.toast.textContent = msg;
    el.toast.classList.add("show");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.toast.classList.remove("show"), 2600);
  }

  function appendLog(kind, text) {
    state.logCount += 1;
    el.logCountBadge.textContent = String(state.logCount);
    const div = document.createElement("div");
    div.className = `log-line log-${kind}`;
    const now = new Date().toLocaleTimeString("id-ID", { hour12: false });
    const prefix = kind === "tx" ? "TX >" : kind === "rx" ? "RX <" : kind === "err" ? "ERR!" : "SYS ";
    div.textContent = `[${now}] ${prefix} ${text}`;
    el.serialLog.appendChild(div);
    while (el.serialLog.children.length > 120) {
      el.serialLog.removeChild(el.serialLog.firstChild);
    }
    el.serialLog.scrollTop = el.serialLog.scrollHeight;
  }

  function flashActivityLed() {
    if (!el.ledActivitySmd) return;
    el.ledActivitySmd.setAttribute("fill", "#00E5D4");
    setTimeout(() => {
      el.ledActivitySmd.setAttribute("fill", "#D97706");
    }, 140);
  }

  // ========================================================================
  // PERSISTENSI LOCAL STORAGE
  // ========================================================================
  function saveState() {
    try {
      const payload = {
        relayLogic: state.relayLogic,
        clickMode: state.clickMode,
        pulseMs: state.pulseMs,
        records: state.records,
        outputFormat: state.outputFormat,
        includeEmptyInOutput: state.includeEmptyInOutput,
        sortMode: state.sortMode
      };
      localStorage.setItem(STORAGE_KEY, JSON.stringify(payload));
    } catch {
      // Abaikan jika storage penuh
    }
  }

  function loadState() {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      if (!raw) return;
      const parsed = JSON.parse(raw);
      if (parsed && typeof parsed === "object") {
        if (parsed.relayLogic === "LOW" || parsed.relayLogic === "HIGH") state.relayLogic = parsed.relayLogic;
        if (parsed.clickMode === "PULSE" || parsed.clickMode === "TOGGLE") state.clickMode = parsed.clickMode;
        if (Number.isFinite(parsed.pulseMs)) state.pulseMs = clamp(parsed.pulseMs, 50, 15000);
        if (parsed.records && typeof parsed.records === "object") state.records = parsed.records;
        if (["summary", "csv", "arduino", "json"].includes(parsed.outputFormat)) state.outputFormat = parsed.outputFormat;
        if (typeof parsed.includeEmptyInOutput === "boolean") state.includeEmptyInOutput = parsed.includeEmptyInOutput;
        if (parsed.sortMode === "channel" || parsed.sortMode === "gpio") state.sortMode = parsed.sortMode;
      }
    } catch {
      // Abaikan jika korup
    }
  }

  function clamp(val, min, max) {
    return Math.max(min, Math.min(max, Math.round(val)));
  }

  // ========================================================================
  // RENDER INTERACTIVE LAYER DI ATAS FIGMA SVG
  // ========================================================================
  const pinSvgRefs = new Map();

  function svgEl(tag, attrs = {}) {
    const node = document.createElementNS(SVG_NS, tag);
    for (const [k, v] of Object.entries(attrs)) {
      node.setAttribute(k, String(v));
    }
    return node;
  }

  function buildSvgInteractiveOverlay() {
    el.calloutsLayer.innerHTML = "";
    el.padsLayer.innerHTML = "";
    pinSvgRefs.clear();

    const pillWidth = 152;
    const pillHeight = 19;

    for (const pin of BOARD_PINS) {
      const isLeft = pin.side === "left";
      const pillX = isLeft ? -168 : 296;
      const pillY = pin.cy - pillHeight / 2;
      const traceX1 = isLeft ? pillX + pillWidth : pin.cx + 7;
      const traceX2 = isLeft ? pin.cx - 7 : pillX;

      // Group Callout di sisi luar papan
      const calloutGroup = svgEl("g", {
        class: `pin-node ${pin.category} ${pin.testable ? "" : "protected"}`,
        "data-pin-id": pin.id,
        role: "button",
        tabindex: "0",
        "aria-label": `${pin.gpio !== null ? "GPIO " + pin.gpio : pin.label} (${pin.shortNote})`
      });

      const titleTag = svgEl("title");
      titleTag.textContent = `${pin.gpio !== null ? "GPIO " + pin.gpio + " (" + pin.label + ")" : pin.label} — ${pin.desc}`;
      calloutGroup.appendChild(titleTag);

      const trace = svgEl("line", {
        class: "pin-trace",
        x1: traceX1,
        y1: pin.cy,
        x2: traceX2,
        y2: pin.cy
      });
      calloutGroup.appendChild(trace);

      const pillRect = svgEl("rect", {
        class: "pin-pill-bg",
        x: pillX,
        y: pillY,
        width: pillWidth,
        height: pillHeight,
        rx: 5
      });
      calloutGroup.appendChild(pillRect);

      // Status dot kecil di ujung pill
      const statusDotX = isLeft ? pillX + pillWidth - 9 : pillX + 9;
      const statusDot = svgEl("circle", {
        cx: statusDotX,
        cy: pin.cy,
        r: 3.1,
        fill: getPinDotColor(pin)
      });
      calloutGroup.appendChild(statusDot);

      // Teks utama (GPIO / Label)
      const codeText = svgEl("text", {
        class: "pin-pill-code",
        x: isLeft ? pillX + pillWidth - 17 : pillX + 17,
        y: pin.cy + 3.2,
        "text-anchor": isLeft ? "end" : "start"
      });
      codeText.textContent = pin.gpio !== null ? `IO${pin.gpio}` : pin.label;
      calloutGroup.appendChild(codeText);

      // Sub-label (status / nama relay)
      const subText = svgEl("text", {
        class: "pin-pill-sub",
        x: isLeft ? pillX + 7 : pillX + pillWidth - 7,
        y: pin.cy + 3,
        "text-anchor": isLeft ? "start" : "end"
      });
      subText.textContent = pin.shortNote;
      calloutGroup.appendChild(subText);

      // Pad Overlay di atas solder pad PCB persis pada (cx, cy)
      const padGroup = svgEl("g", {
        class: `pin-node ${pin.category} ${pin.testable ? "" : "protected"}`,
        "data-pin-id": pin.id
      });

      const padTitle = svgEl("title");
      padTitle.textContent = titleTag.textContent;
      padGroup.appendChild(padTitle);

      const pulseRing = svgEl("circle", {
        class: "pad-pulse",
        cx: pin.cx,
        cy: pin.cy,
        r: 6
      });
      padGroup.appendChild(pulseRing);

      const padRing = svgEl("circle", {
        class: "pad-ring",
        cx: pin.cx,
        cy: pin.cy,
        r: 7.4
      });
      padGroup.appendChild(padRing);

      // Area klik transparan sedikit lebih lebar di atas solder pad
      const hitArea = svgEl("circle", {
        cx: pin.cx,
        cy: pin.cy,
        r: 10.5,
        fill: "transparent"
      });
      padGroup.appendChild(hitArea);

      const handlePinActivate = (evt) => {
        evt.stopPropagation();
        onPinClicked(pin);
      };
      const handlePinKey = (evt) => {
        if (evt.key === "Enter" || evt.key === " ") {
          evt.preventDefault();
          onPinClicked(pin);
        }
      };

      calloutGroup.addEventListener("click", handlePinActivate);
      calloutGroup.addEventListener("keydown", handlePinKey);
      padGroup.addEventListener("click", handlePinActivate);

      el.calloutsLayer.appendChild(calloutGroup);
      el.padsLayer.appendChild(padGroup);

      pinSvgRefs.set(pin.id, {
        calloutGroup,
        padGroup,
        statusDot,
        subText,
        titleTag,
        padTitle
      });
    }
  }

  function getPinDotColor(pin) {
    if (!pin.testable) {
      if (pin.category === "power") return "#f43f5e";
      if (pin.category === "ground") return "#475569";
      if (pin.category === "flash") return "#ef4444";
      if (pin.category === "uart") return "#a855f7";
      return "#64748b";
    }
    const rec = state.records[String(pin.gpio)];
    if (state.activeGpios.has(pin.gpio)) return "#00e5d4";
    if (rec?.status === "relay") return "#10b981";
    if (rec?.status === "empty") return "#475569";
    if (pin.category === "safe_caution") return "#f59e0b";
    return "#38bdf8";
  }

  function truncate(str, maxLen) {
    if (!str) return "";
    return str.length > maxLen ? `${str.slice(0, maxLen - 1)}…` : str;
  }

  function refreshBoardVisuals() {
    for (const pin of BOARD_PINS) {
      const refs = pinSvgRefs.get(pin.id);
      if (!refs) continue;

      const rec = pin.gpio !== null ? state.records[String(pin.gpio)] : null;
      const isActive = pin.gpio !== null && state.activeGpios.has(pin.gpio);
      const isSelected = state.selectedPinId === pin.id;
      const isDimmed = state.highlightSafeOnly && !pin.testable;

      const classes = ["pin-node", pin.category];
      if (!pin.testable) classes.push("protected");
      if (isSelected) classes.push("selected");
      if (isActive) classes.push("is-active");
      if (rec?.status === "relay") classes.push("status-relay");
      if (rec?.status === "empty") classes.push("status-empty");
      if (isDimmed) classes.push("dimmed");

      const classStr = classes.join(" ");
      refs.calloutGroup.setAttribute("class", classStr);
      refs.padGroup.setAttribute("class", classStr);
      refs.statusDot.setAttribute("fill", getPinDotColor(pin));

      let subLabel = pin.shortNote;
      if (isActive) {
        subLabel = rec?.status === "relay" ? `⚡ ${truncate(rec.channel, 6)} ON` : "⚡ AKTIF ON";
      } else if (rec?.status === "relay") {
        subLabel = truncate(`${rec.channel} · ${rec.name}`, 16);
      } else if (rec?.status === "empty") {
        subLabel = "✓ Kosong";
      }
      refs.subText.textContent = subLabel;
    }

    // Power LED pada board
    if (el.ledPowerSmd) {
      el.ledPowerSmd.setAttribute("fill", state.connected ? "#10B981" : "#D97706");
    }

    // Update counter stats
    const relayCount = Object.values(state.records).filter((r) => r.status === "relay").length;
    const testedCount = SAFE_PINS.filter((p) => Boolean(state.records[String(p.gpio)])).length;
    el.statRelayCount.textContent = String(relayCount);
    el.statTestedCount.textContent = String(testedCount);

    if (state.activeGpios.size > 0) {
      el.statActivePill.hidden = false;
      el.statActivePins.textContent = Array.from(state.activeGpios)
        .sort((a, b) => a - b)
        .map((g) => `IO${g}`)
        .join(", ");
    } else {
      el.statActivePill.hidden = true;
    }
  }

  // ========================================================================
  // TRANSPORT LAYER (BRIDGE / WEB SERIAL / SIMULASI)
  // ========================================================================
  async function initBridgeHealth() {
    try {
      const res = await fetch("/api/health", { cache: "no-store" });
      if (!res.ok) throw new Error("Bridge tidak merespons");
      const data = await res.json();
      state.pyserialAvailable = Boolean(data.pyserial);
      if (data.connected) {
        state.connected = true;
        state.connectedLabel = data.port || "USB";
        state.deviceInfo = data.device_info || null;
        updateConnectionUi();
      }
      if (state.pyserialAvailable) {
        await refreshComPorts();
        startBridgeSse();
      } else {
        appendLog("sys", "pyserial tidak terpasang di server. Gunakan mode Web Serial (Chrome/Edge) atau Simulasi.");
        if ("serial" in navigator) {
          switchTransport("webserial");
        }
      }
    } catch {
      // Mungkin dibuka langsung sebagai file statis tanpa server.py
      state.pyserialAvailable = false;
      el.tabBridge.disabled = true;
      el.tabBridge.title = "Jalankan server.py / start.bat untuk mengaktifkan USB Bridge";
      if ("serial" in navigator) {
        switchTransport("webserial");
      } else {
        switchTransport("sim");
      }
    }
  }

  async function refreshComPorts() {
    try {
      const res = await fetch("/api/ports", { cache: "no-store" });
      const data = await res.json();
      const ports = data.ports || [];
      el.portSelect.innerHTML = "";
      if (ports.length === 0) {
        const opt = document.createElement("option");
        opt.value = "";
        opt.textContent = "Tidak ada port COM terdeteksi";
        el.portSelect.appendChild(opt);
        return;
      }
      for (const p of ports) {
        const opt = document.createElement("option");
        opt.value = p.device;
        const prefix = p.likely_esp32 ? "★ " : "";
        opt.textContent = `${prefix}${p.device} — ${truncate(p.description || "Serial Port", 32)}`;
        el.portSelect.appendChild(opt);
      }
    } catch (err) {
      appendLog("err", `Gagal memindai port COM: ${err.message}`);
    }
  }

  function startBridgeSse() {
    if (state.sse) return;
    try {
      const sse = new EventSource("/api/events");
      sse.onmessage = (evt) => {
        try {
          const msg = JSON.parse(evt.data);
          handleBridgeEvent(msg);
        } catch {
          // Abaikan payload rusak
        }
      };
      sse.onerror = () => {
        // EventSource otomatis mencoba reconnect
      };
      state.sse = sse;
    } catch {
      // Abaikan
    }
  }

  function handleBridgeEvent(msg) {
    if (msg.type === "hello" && msg.status) {
      if (msg.status.connected && state.transport === "bridge") {
        state.connected = true;
        state.connectedLabel = msg.status.port || "USB";
        state.deviceInfo = msg.status.device_info || null;
        updateConnectionUi();
      }
      return;
    }
    if (msg.type === "connection") {
      if (state.transport === "bridge") {
        state.connected = Boolean(msg.connected);
        state.connectedLabel = msg.port || "";
        if (!state.connected) {
          state.activeGpios.clear();
          state.deviceInfo = null;
          stopAutoScan();
        }
        updateConnectionUi();
        refreshBoardVisuals();
        refreshInspector();
      }
      return;
    }
    if (msg.type === "tx") {
      flashActivityLed();
      appendLog("tx", msg.line);
      return;
    }
    if (msg.type === "rx") {
      flashActivityLed();
      appendLog("rx", msg.line);
      if (msg.json) {
        handleEsp32JsonEvent(msg.json);
      }
      return;
    }
    if (msg.type === "error") {
      appendLog("err", msg.message || "Error serial");
      showToast(msg.message || "Error koneksi serial");
    }
  }

  function handleEsp32JsonEvent(obj) {
    if (!obj || typeof obj !== "object") return;
    if (obj.event === "info") {
      state.deviceInfo = obj;
      updateConnectionUi();
      appendLog("sys", `ESP32 terdeteksi: ${obj.chip || "ESP32"} (${obj.board || "38PIN"}) · FW v${obj.fw || "?"}`);
      return;
    }
    if (obj.event === "pin_state" && typeof obj.pin === "number") {
      if (obj.on) {
        state.activeGpios.add(obj.pin);
      } else {
        state.activeGpios.delete(obj.pin);
      }
      refreshBoardVisuals();
      refreshInspector();
      return;
    }
    if (obj.event === "all_off" || obj.event === "released") {
      state.activeGpios.clear();
      refreshBoardVisuals();
      refreshInspector();
      return;
    }
    if (obj.event === "status" && Array.isArray(obj.active_pins)) {
      state.activeGpios = new Set(obj.active_pins);
      refreshBoardVisuals();
      refreshInspector();
      return;
    }
    if (obj.event === "error") {
      showToast(obj.message || "ESP32 menolak perintah");
    }
  }

  async function connectTransport() {
    if (state.connected) {
      await disconnectTransport();
      return;
    }

    if (state.transport === "sim") {
      state.connected = true;
      state.connectedLabel = "Simulasi Lokal";
      state.deviceInfo = { chip: "ESP32 (Simulasi)", board: "ESP32_38PIN", fw: "1.0.0" };
      appendLog("sys", "Mode Simulasi aktif. Klik pin mana saja pada board untuk menguji alur UI.");
      showToast("Mode Simulasi aktif — siap uji klik pin!");
      updateConnectionUi();
      refreshBoardVisuals();
      return;
    }

    if (state.transport === "bridge") {
      const port = el.portSelect.value;
      if (!port) {
        showToast("Pilih port COM ESP32 terlebih dahulu.");
        return;
      }
      el.btnConnect.disabled = true;
      try {
        const res = await fetch("/api/connect", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ port, baud: 115200 })
        });
        const data = await res.json();
        if (!res.ok || !data.ok) {
          throw new Error(data.error || "Gagal membuka port serial");
        }
        state.connected = true;
        state.connectedLabel = port;
        state.deviceInfo = data.device_info || null;
        appendLog("sys", `Terhubung ke ${port} @ 115200 baud`);
        showToast(`Terhubung ke ${port}`);
        updateConnectionUi();
        refreshBoardVisuals();
      } catch (err) {
        appendLog("err", err.message);
        showToast(`Gagal terhubung: ${err.message}`);
      } finally {
        el.btnConnect.disabled = false;
      }
      return;
    }

    if (state.transport === "webserial") {
      if (!("serial" in navigator)) {
        showToast("Browser ini tidak mendukung Web Serial API. Gunakan Chrome/Edge atau mode USB Bridge.");
        return;
      }
      try {
        const port = await navigator.serial.requestPort();
        await port.open({ baudRate: 115200 });
        try {
          await port.setSignals({ dataTerminalReady: false, requestToSend: false });
        } catch {
          // Tidak semua driver mendukung setSignals
        }
        state.webSerial.port = port;
        state.webSerial.writer = port.writable.getWriter();
        state.webSerial.readLoopActive = true;
        state.connected = true;
        state.connectedLabel = "Web Serial USB";
        updateConnectionUi();
        refreshBoardVisuals();
        appendLog("sys", "Terhubung via Web Serial API @ 115200 baud");
        showToast("Terhubung via Web Serial!");

        readWebSerialLoop(port);
        setTimeout(() => sendCommand("INFO"), 250);
      } catch (err) {
        if (err && err.name !== "NotFoundError") {
          appendLog("err", `Web Serial gagal: ${err.message}`);
          showToast(`Web Serial gagal: ${err.message}`);
        }
      }
    }
  }

  async function readWebSerialLoop(port) {
    const decoder = new TextDecoder();
    let buffer = "";
    try {
      const reader = port.readable.getReader();
      state.webSerial.reader = reader;
      while (state.webSerial.readLoopActive) {
        const { value, done } = await reader.read();
        if (done) break;
        if (!value) continue;
        buffer += decoder.decode(value, { stream: true });
        let nlIndex;
        while ((nlIndex = buffer.indexOf("\n")) !== -1) {
          const line = buffer.slice(0, nlIndex).trim();
          buffer = buffer.slice(nlIndex + 1);
          if (!line) continue;
          flashActivityLed();
          appendLog("rx", line);
          if (line.startsWith("{") && line.endsWith("}")) {
            try {
              handleEsp32JsonEvent(JSON.parse(line));
            } catch {
              // Abaikan baris non-JSON
            }
          }
        }
      }
    } catch (err) {
      if (state.webSerial.readLoopActive) {
        appendLog("err", `Web Serial terputus: ${err.message}`);
      }
    } finally {
      if (state.webSerial.reader) {
        try {
          state.webSerial.reader.releaseLock();
        } catch {
          // Abaikan
        }
        state.webSerial.reader = null;
      }
    }
  }

  async function disconnectTransport() {
    stopAutoScan();

    if (state.transport === "sim") {
      clearAllSimTimers();
      state.activeGpios.clear();
      state.connected = false;
      state.connectedLabel = "";
      state.deviceInfo = null;
      appendLog("sys", "Mode Simulasi dihentikan.");
      updateConnectionUi();
      refreshBoardVisuals();
      refreshInspector();
      return;
    }

    if (state.transport === "bridge") {
      try {
        await fetch("/api/disconnect", { method: "POST" });
      } catch {
        // Abaikan
      }
      state.connected = false;
      state.connectedLabel = "";
      state.deviceInfo = null;
      state.activeGpios.clear();
      appendLog("sys", "Koneksi USB Bridge diputus.");
      updateConnectionUi();
      refreshBoardVisuals();
      refreshInspector();
      return;
    }

    if (state.transport === "webserial") {
      try {
        await sendCommand("ALL_OFF");
      } catch {
        // Abaikan
      }
      state.webSerial.readLoopActive = false;
      try {
        if (state.webSerial.reader) await state.webSerial.reader.cancel();
      } catch {
        // Abaikan
      }
      try {
        if (state.webSerial.writer) {
          state.webSerial.writer.releaseLock();
          state.webSerial.writer = null;
        }
      } catch {
        // Abaikan
      }
      try {
        if (state.webSerial.port) {
          await state.webSerial.port.close();
          state.webSerial.port = null;
        }
      } catch {
        // Abaikan
      }
      state.connected = false;
      state.connectedLabel = "";
      state.deviceInfo = null;
      state.activeGpios.clear();
      appendLog("sys", "Koneksi Web Serial diputus.");
      updateConnectionUi();
      refreshBoardVisuals();
      refreshInspector();
    }
  }

  async function sendCommand(command) {
    const clean = command.trim();
    if (!clean) return false;

    if (!state.connected) {
      showToast("Hubungkan ESP32 terlebih dahulu (atau aktifkan tab Simulasi).");
      return false;
    }

    if (state.transport === "sim") {
      executeSimulatedCommand(clean);
      return true;
    }

    if (state.transport === "bridge") {
      try {
        const res = await fetch("/api/send", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ command: clean })
        });
        const data = await res.json();
        if (!res.ok || !data.ok) {
          throw new Error(data.error || "Gagal mengirim perintah");
        }
        return true;
      } catch (err) {
        appendLog("err", err.message);
        showToast(err.message);
        return false;
      }
    }

    if (state.transport === "webserial") {
      try {
        if (!state.webSerial.writer) throw new Error("Writer serial belum siap.");
        const encoded = new TextEncoder().encode(`${clean}\n`);
        await state.webSerial.writer.write(encoded);
        flashActivityLed();
        appendLog("tx", clean);
        return true;
      } catch (err) {
        appendLog("err", err.message);
        showToast(err.message);
        return false;
      }
    }

    return false;
  }

  // Simulasi protokol ESP32 persis sama dengan esp32_pin_finder.ino
  function clearAllSimTimers() {
    for (const id of state.simTimers.values()) {
      clearTimeout(id);
    }
    state.simTimers.clear();
  }

  function executeSimulatedCommand(clean) {
    flashActivityLed();
    appendLog("tx", clean);
    const parts = clean.split(/\s+/);
    const cmd = (parts[0] || "").toUpperCase();

    if (cmd === "PING") {
      appendLog("rx", '{"event":"pong"}');
      return;
    }
    if (cmd === "INFO") {
      const info = {
        event: "info",
        fw: "1.0.0",
        chip: "ESP32 (Simulasi)",
        board: "ESP32_38PIN",
        safe_pins: SAFE_PINS.map((p) => p.gpio)
      };
      appendLog("rx", JSON.stringify(info));
      handleEsp32JsonEvent(info);
      return;
    }
    if (cmd === "ALL_OFF" || cmd === "STOP") {
      clearAllSimTimers();
      const count = state.activeGpios.size;
      const resp = { event: "all_off", affected: count };
      appendLog("rx", JSON.stringify(resp));
      handleEsp32JsonEvent(resp);
      return;
    }
    if (cmd === "RELEASE") {
      clearAllSimTimers();
      const resp = { event: "released", count: SAFE_PINS.length };
      appendLog("rx", JSON.stringify(resp));
      handleEsp32JsonEvent(resp);
      return;
    }
    if (cmd === "PULSE") {
      const pin = Number(parts[1]);
      const dur = clamp(Number(parts[2] || 800), 50, 15000);
      const activeLow = (parts[3] || "LOW").toUpperCase() !== "HIGH";
      if (!PIN_BY_GPIO.get(pin)?.testable) {
        const err = { event: "error", code: "UNSAFE_PIN", pin, message: "GPIO bukan output aman." };
        appendLog("rx", JSON.stringify(err));
        handleEsp32JsonEvent(err);
        return;
      }
      if (state.simTimers.has(pin)) {
        clearTimeout(state.simTimers.get(pin));
      }
      const onMsg = { event: "pin_state", pin, on: true, mode: "PULSE", active_low: activeLow, duration_ms: dur };
      appendLog("rx", JSON.stringify(onMsg));
      handleEsp32JsonEvent(onMsg);

      const t = setTimeout(() => {
        state.simTimers.delete(pin);
        const offMsg = { event: "pin_state", pin, on: false, mode: "PULSE_END", active_low: activeLow };
        appendLog("rx", JSON.stringify(offMsg));
        handleEsp32JsonEvent(offMsg);
      }, dur);
      state.simTimers.set(pin, t);
      return;
    }
    if (cmd === "SET") {
      const pin = Number(parts[1]);
      const on = (parts[2] || "").toUpperCase() === "ON";
      const activeLow = (parts[3] || "LOW").toUpperCase() !== "HIGH";
      if (!PIN_BY_GPIO.get(pin)?.testable) {
        const err = { event: "error", code: "UNSAFE_PIN", pin, message: "GPIO bukan output aman." };
        appendLog("rx", JSON.stringify(err));
        handleEsp32JsonEvent(err);
        return;
      }
      if (state.simTimers.has(pin)) {
        clearTimeout(state.simTimers.get(pin));
        state.simTimers.delete(pin);
      }
      const msg = { event: "pin_state", pin, on, mode: "TOGGLE", active_low: activeLow };
      appendLog("rx", JSON.stringify(msg));
      handleEsp32JsonEvent(msg);
      return;
    }
    appendLog("rx", '{"event":"error","code":"UNKNOWN_CMD","message":"Perintah tidak dikenali"}');
  }

  function switchTransport(mode) {
    if (state.connected) {
      disconnectTransport();
    }
    state.transport = mode;
    [el.tabBridge, el.tabWebSerial, el.tabSim].forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.transport === mode);
    });
    el.bridgeControls.hidden = mode !== "bridge";
    updateConnectionUi();
  }

  function updateConnectionUi() {
    el.connStatusPill.classList.remove("connected", "sim", "disconnected");
    if (state.connected) {
      if (state.transport === "sim") {
        el.connStatusPill.classList.add("sim");
        el.connStatusText.textContent = "Mode Simulasi Aktif";
        el.btnConnect.textContent = "Matikan Simulasi";
      } else {
        el.connStatusPill.classList.add("connected");
        const chip = state.deviceInfo?.chip ? ` · ${state.deviceInfo.chip}` : "";
        el.connStatusText.textContent = `Terhubung (${state.connectedLabel}${chip})`;
        el.btnConnect.textContent = "Putuskan";
      }
    } else {
      el.connStatusPill.classList.add("disconnected");
      el.connStatusText.textContent = "Terputus";
      el.btnConnect.textContent = state.transport === "sim" ? "Aktifkan Simulasi" : "Hubungkan";
    }
  }

  // ========================================================================
  // AKSI KLIK PIN & INSPEKTOR
  // ========================================================================
  function onPinClicked(pin) {
    state.selectedPinId = pin.id;
    refreshBoardVisuals();
    refreshInspector();

    if (!pin.testable) {
      playUiTick(280, 0.06);
      showToast(`${pin.gpio !== null ? "GPIO " + pin.gpio + " (" + pin.label + ")" : pin.label} dilindungi (${pin.shortNote}).`);
      return;
    }

    if (!state.connected) {
      playUiTick(420, 0.04);
      showToast(`GPIO ${pin.gpio} dipilih. Hubungkan ESP32 atau aktifkan "Simulasi" untuk menguji.`);
      return;
    }

    if (state.clickMode === "PULSE") {
      triggerPinPulse(pin.gpio);
    } else {
      triggerPinToggle(pin.gpio);
    }
  }

  function triggerPinPulse(gpio, overrideLogic = null) {
    const logic = overrideLogic || state.relayLogic;
    playUiTick(780, 0.045);
    sendCommand(`PULSE ${gpio} ${state.pulseMs} ${logic}`);
  }

  function triggerPinToggle(gpio, overrideLogic = null) {
    const logic = overrideLogic || state.relayLogic;
    const nextOn = !state.activeGpios.has(gpio);
    playUiTick(nextOn ? 840 : 480, 0.05);
    sendCommand(`SET ${gpio} ${nextOn ? "ON" : "OFF"} ${logic}`);
  }

  function refreshInspector() {
    const pin = state.selectedPinId ? PIN_BY_ID.get(state.selectedPinId) : null;
    if (!pin) {
      el.inspEmptyState.hidden = false;
      el.inspContent.hidden = true;
      el.inspSafetyBadge.textContent = "Pilih Pin";
      el.inspSafetyBadge.className = "badge";
      return;
    }

    el.inspEmptyState.hidden = true;
    el.inspContent.hidden = false;

    const sideLabel = pin.side === "left" ? "Kiri" : "Kanan";
    el.inspTitle.textContent = pin.gpio !== null ? `GPIO ${pin.gpio}` : pin.label;
    el.inspMeta.textContent = `Label PCB: ${pin.label} · ${sideLabel} #${pin.index}`;
    el.inspDesc.textContent = pin.desc;

    if (pin.category === "safe") {
      el.inspSafetyBadge.textContent = "✓ Aman Output";
      el.inspSafetyBadge.className = "badge badge-safe";
    } else if (pin.category === "safe_caution") {
      el.inspSafetyBadge.textContent = "⚠ Strapping (Aman)";
      el.inspSafetyBadge.className = "badge badge-caution";
    } else {
      el.inspSafetyBadge.textContent = `⛔ ${pin.shortNote}`;
      el.inspSafetyBadge.className = "badge badge-locked";
    }

    const isOn = pin.gpio !== null && state.activeGpios.has(pin.gpio);
    el.inspLiveState.textContent = pin.testable ? (isOn ? "ON · AKTIF" : "OFF") : "LOCKED";
    el.inspLiveState.className = `insp-live-badge${isOn ? " on" : ""}`;

    el.inspTestActions.hidden = !pin.testable;
    el.inspDecisionBlock.hidden = !pin.testable;

    if (pin.testable) {
      el.btnInspToggle.textContent = isOn ? "⏻ Matikan (OFF)" : "⏻ Toggle ON";
      const rec = state.records[String(pin.gpio)];
      if (rec?.status === "relay") {
        // Isi form tapi hanya tampilkan jika form sedang terbuka atau ingin cepat diedit
        el.inputChannel.value = rec.channel || nextChannelSuggestion();
        el.inputDeviceName.value = rec.name || "";
        el.inputPinLogic.value = rec.logic || state.relayLogic;
        el.inputNote.value = rec.note || "";
      } else {
        el.relayForm.hidden = true;
      }
    }
  }

  function nextChannelSuggestion() {
    const existingNums = Object.values(state.records)
      .filter((r) => r.status === "relay" && r.channel)
      .map((r) => {
        const m = String(r.channel).match(/\d+/);
        return m ? parseInt(m[0], 10) : 0;
      });
    const maxNum = existingNums.length ? Math.max(...existingNums) : 0;
    return `CH ${maxNum + 1}`;
  }

  function openRelayFormForSelected() {
    const pin = state.selectedPinId ? PIN_BY_ID.get(state.selectedPinId) : null;
    if (!pin || !pin.testable) return;

    // Jika Auto-Scan sedang berjalan, jeda otomatis agar user nyaman mengetik
    if (state.scan.running && !state.scan.paused) {
      pauseAutoScan();
    }

    const existing = state.records[String(pin.gpio)];
    el.inputChannel.value = existing?.status === "relay" ? existing.channel : nextChannelSuggestion();
    el.inputDeviceName.value = existing?.status === "relay" ? existing.name : "";
    el.inputPinLogic.value = existing?.status === "relay" ? existing.logic : state.relayLogic;
    el.inputNote.value = existing?.status === "relay" ? (existing.note || "") : "";
    el.relayForm.hidden = false;
    el.inputDeviceName.focus();
  }

  // ========================================================================
  // AUTO-SCAN 19 PIN AMAN BERURUTAN
  // ========================================================================
  function startOrResumeAutoScan() {
    if (!state.connected) {
      showToast("Hubungkan ESP32 atau aktifkan mode Simulasi sebelum Auto-Scan.");
      return;
    }
    if (state.scan.running && !state.scan.paused) {
      pauseAutoScan();
      return;
    }
    if (state.scan.running && state.scan.paused) {
      state.scan.paused = false;
      updateScanUi();
      scheduleNextScanStep(300);
      return;
    }
    state.scan.running = true;
    state.scan.paused = false;
    state.scan.index = -1;
    el.scanBarWrap.hidden = false;
    updateScanUi();
    runNextScanStep();
  }

  function pauseAutoScan() {
    state.scan.paused = true;
    clearTimeout(state.scan.timerId);
    state.scan.timerId = null;
    updateScanUi();
    showToast("Auto-Scan dijeda. Anda bisa mencatat pin lalu lanjutkan.");
  }

  function stopAutoScan() {
    clearTimeout(state.scan.timerId);
    state.scan.running = false;
    state.scan.paused = false;
    state.scan.index = -1;
    state.scan.timerId = null;
    el.scanBarWrap.hidden = true;
    el.scanBarFill.style.width = "0%";
    el.scanProgressText.textContent = "Siap";
    updateScanUi();
  }

  function scheduleNextScanStep(delayMs) {
    clearTimeout(state.scan.timerId);
    state.scan.timerId = setTimeout(runNextScanStep, delayMs);
  }

  function runNextScanStep() {
    if (!state.scan.running || state.scan.paused) return;
    state.scan.index += 1;
    if (state.scan.index >= SAFE_PINS.length) {
      stopAutoScan();
      showToast("Auto-Scan selesai memeriksa seluruh 19 pin aman!");
      return;
    }
    const pin = SAFE_PINS[state.scan.index];
    state.selectedPinId = pin.id;
    refreshBoardVisuals();
    refreshInspector();
    triggerPinPulse(pin.gpio);

    const pct = Math.round(((state.scan.index + 1) / SAFE_PINS.length) * 100);
    el.scanBarFill.style.width = `${pct}%`;
    el.scanProgressText.textContent = `IO${pin.gpio} (${state.scan.index + 1}/${SAFE_PINS.length})`;

    const interval = Math.max(state.pulseMs + 650, 1200);
    scheduleNextScanStep(interval);
  }

  function updateScanUi() {
    if (!state.scan.running) {
      el.btnScanStart.textContent = "▶ Mulai Scan";
      el.btnScanNext.disabled = true;
      el.btnScanStop.disabled = true;
    } else if (state.scan.paused) {
      el.btnScanStart.textContent = "▶ Lanjutkan";
      el.btnScanNext.disabled = false;
      el.btnScanStop.disabled = false;
    } else {
      el.btnScanStart.textContent = "⏸ Jeda Scan";
      el.btnScanNext.disabled = false;
      el.btnScanStop.disabled = false;
    }
  }

  // ========================================================================
  // DAFTAR PASANGAN PIN & GENERATOR OUTPUT PLAIN TEXT
  // ========================================================================
  function getSortedRelayEntries() {
    const entries = [];
    for (const [gpioStr, rec] of Object.entries(state.records)) {
      if (rec.status !== "relay") continue;
      const gpio = Number(gpioStr);
      const pin = PIN_BY_GPIO.get(gpio);
      if (!pin) continue;
      entries.push({ gpio, pin, ...rec });
    }
    if (state.sortMode === "gpio") {
      entries.sort((a, b) => a.gpio - b.gpio);
    } else {
      entries.sort((a, b) => {
        const na = parseInt((String(a.channel || "").match(/\d+/) || ["9999"])[0], 10);
        const nb = parseInt((String(b.channel || "").match(/\d+/) || ["9999"])[0], 10);
        if (na !== nb) return na - nb;
        return a.gpio - b.gpio;
      });
    }
    return entries;
  }

  function getEmptyTestedEntries() {
    return SAFE_PINS.filter((p) => state.records[String(p.gpio)]?.status === "empty");
  }

  function refreshRelayList() {
    const entries = getSortedRelayEntries();
    el.btnSortList.textContent = state.sortMode === "channel" ? "Urut: Channel" : "Urut: GPIO";

    if (entries.length === 0) {
      el.relayList.innerHTML = `
        <div class="empty-box compact">
          Belum ada pin relay yang dicatat. Klik pin pada ESP32, lalu tekan <strong>✓ Ada Relay</strong> jika relay berbunyi/menyala.
        </div>
      `;
      return;
    }

    el.relayList.innerHTML = "";
    for (const item of entries) {
      const sideText = item.pin.side === "left" ? "Kiri" : "Kanan";
      const row = document.createElement("div");
      row.className = "relay-item";

      const left = document.createElement("div");
      left.className = "relay-item-left";

      const ch = document.createElement("span");
      ch.className = "ch-badge";
      ch.textContent = item.channel || "CH ?";

      const info = document.createElement("div");
      info.className = "relay-item-info";

      const name = document.createElement("div");
      name.className = "relay-item-name";
      name.textContent = item.name || "Relay";

      const sub = document.createElement("div");
      sub.className = "relay-item-sub";
      const logicStr = item.logic === "HIGH" ? "Active-HIGH" : "Active-LOW";
      sub.textContent = `GPIO ${item.gpio} (${sideText} #${item.pin.index}) · ${logicStr}${item.note ? " · " + item.note : ""}`;

      info.appendChild(name);
      info.appendChild(sub);
      left.appendChild(ch);
      left.appendChild(info);

      const actions = document.createElement("div");
      actions.className = "relay-item-actions";

      const btnTest = document.createElement("button");
      btnTest.type = "button";
      btnTest.className = "icon-mini";
      btnTest.title = `Tes Pulse GPIO ${item.gpio}`;
      btnTest.textContent = "⚡";
      btnTest.addEventListener("click", () => {
        state.selectedPinId = item.pin.id;
        refreshBoardVisuals();
        refreshInspector();
        triggerPinPulse(item.gpio, item.logic);
      });

      const btnEdit = document.createElement("button");
      btnEdit.type = "button";
      btnEdit.className = "icon-mini";
      btnEdit.title = `Edit pasangan GPIO ${item.gpio}`;
      btnEdit.textContent = "✎";
      btnEdit.addEventListener("click", () => {
        state.selectedPinId = item.pin.id;
        refreshBoardVisuals();
        refreshInspector();
        openRelayFormForSelected();
      });

      const btnDel = document.createElement("button");
      btnDel.type = "button";
      btnDel.className = "icon-mini del";
      btnDel.title = `Hapus GPIO ${item.gpio} dari daftar`;
      btnDel.textContent = "✕";
      btnDel.addEventListener("click", () => {
        delete state.records[String(item.gpio)];
        saveState();
        refreshAllViews();
        showToast(`Catatan GPIO ${item.gpio} dihapus.`);
      });

      actions.appendChild(btnTest);
      actions.appendChild(btnEdit);
      actions.appendChild(btnDel);

      row.appendChild(left);
      row.appendChild(actions);
      el.relayList.appendChild(row);
    }
  }

  function generatePlainTextOutput() {
    const relays = getSortedRelayEntries();
    const empties = getEmptyTestedEntries();
    const nowStr = new Date().toLocaleString("id-ID", {
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
      hour12: false
    });
    const chipLabel = state.deviceInfo?.chip || "ESP32 DevKit 38-Pin";

    if (state.outputFormat === "csv") {
      const lines = ["Channel,GPIO,Label_PCB,Posisi,Logika,Perangkat,Catatan"];
      for (const r of relays) {
        const pos = `${r.pin.side === "left" ? "Kiri" : "Kanan"} #${r.pin.index}`;
        const logic = r.logic === "HIGH" ? "ACTIVE_HIGH" : "ACTIVE_LOW";
        lines.push([
          csvEsc(r.channel),
          r.gpio,
          csvEsc(r.pin.label),
          csvEsc(pos),
          logic,
          csvEsc(r.name),
          csvEsc(r.note || "")
        ].join(","));
      }
      if (state.includeEmptyInOutput) {
        for (const p of empties) {
          const pos = `${p.side === "left" ? "Kiri" : "Kanan"} #${p.index}`;
          lines.push(["-", p.gpio, csvEsc(p.label), csvEsc(pos), "-", "KOSONG (Tidak ada relay)", ""].join(","));
        }
      }
      return lines.join("\n");
    }

    if (state.outputFormat === "arduino") {
      const lines = [
        `// === PEMETAAN PIN RELAY ESP32 (${nowStr}) ===`,
        `// Board: ${chipLabel} | Total Relay: ${relays.length}`,
        ""
      ];
      if (relays.length === 0) {
        lines.push("// Belum ada pin relay yang dicatat.");
      } else {
        for (const r of relays) {
          const macroBase = (r.channel || `GPIO_${r.gpio}`)
            .toUpperCase()
            .replace(/[^A-Z0-9]+/g, "_")
            .replace(/^_+|_+$/g, "");
          const logic = r.logic === "HIGH" ? "ACTIVE_HIGH" : "ACTIVE_LOW";
          const noteSuffix = r.note ? ` | ${r.note}` : "";
          lines.push(`#define RELAY_${macroBase}_PIN  ${String(r.gpio).padEnd(2, " ")}  // ${r.name} (${logic})${noteSuffix}`);
        }
        lines.push("");
        lines.push(`const int RELAY_PINS[] = { ${relays.map((r) => r.gpio).join(", ")} };`);
      }
      if (state.includeEmptyInOutput && empties.length > 0) {
        lines.push(`// Pin dicek kosong: ${empties.map((p) => "GPIO " + p.gpio).join(", ")}`);
      }
      return lines.join("\n");
    }

    if (state.outputFormat === "json") {
      const payload = {
        generated_at: nowStr,
        board: chipLabel,
        total_relays: relays.length,
        relays: relays.map((r) => ({
          channel: r.channel,
          pin: r.gpio,
          pcb_label: r.pin.label,
          position: `${r.pin.side === "left" ? "Kiri" : "Kanan"} #${r.pin.index}`,
          active_low: r.logic !== "HIGH",
          name: r.name,
          note: r.note || ""
        }))
      };
      if (state.includeEmptyInOutput) {
        payload.tested_empty_pins = empties.map((p) => p.gpio);
      }
      return JSON.stringify(payload, null, 2);
    }

    // Default: "summary" (Ringkas & mudah dibaca/dibagikan)
    const lines = [
      "=== HASIL PEMETAAN PIN RELAY ESP32 ===",
      `Waktu  : ${nowStr}`,
      `Board  : ${chipLabel}`,
      `Total  : ${relays.length} Relay Terdeteksi | ${empties.length} Pin Dicek Kosong`,
      "--------------------------------------"
    ];

    if (relays.length === 0) {
      lines.push("(Belum ada pasangan pin relay yang dicatat)");
      lines.push("Klik pin pada board ESP32 lalu tekan 'Ada Relay' untuk mencatat.");
    } else {
      for (const r of relays) {
        const ch = (r.channel || "CH?").padEnd(5, " ");
        const io = `GPIO ${String(r.gpio).padEnd(2, " ")}`;
        const pos = `${r.pin.side === "left" ? "Kiri" : "Kanan"} #${r.pin.index}`.padEnd(9, " ");
        const logic = (r.logic === "HIGH" ? "Active-HIGH" : "Active-LOW ").padEnd(11, " ");
        const note = r.note ? ` (${r.note})` : "";
        lines.push(`${ch} | ${io} [${pos}] | ${logic} | ${r.name}${note}`);
      }
    }

    if (state.includeEmptyInOutput) {
      lines.push("--------------------------------------");
      lines.push(
        empties.length > 0
          ? `Pin Dicek Kosong (${empties.length}): ${empties.map((p) => "GPIO " + p.gpio).join(", ")}`
          : "Pin Dicek Kosong: (belum ada)"
      );
    }

    return lines.join("\n");
  }

  function csvEsc(val) {
    const s = String(val ?? "");
    if (/[",\n]/.test(s)) {
      return `"${s.replace(/"/g, '""')}"`;
    }
    return s;
  }

  function refreshPlainTextOutput(forceSync = false) {
    if (state.manualOutputEdited && !forceSync) {
      el.manualEditFlag.hidden = false;
      return;
    }
    state.manualOutputEdited = false;
    el.manualEditFlag.hidden = true;
    el.plainTextOutput.value = generatePlainTextOutput();
  }

  async function copyPlainTextToClipboard() {
    const text = el.plainTextOutput.value;
    if (!text.trim()) {
      showToast("Output masih kosong.");
      return;
    }
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(text);
      } else {
        el.plainTextOutput.select();
        document.execCommand("copy");
      }
      const prev = el.btnCopyOutput.textContent;
      el.btnCopyOutput.textContent = "✓ Tersalin ke Clipboard!";
      el.btnCopyOutput.classList.add("copied");
      showToast("Plain text berhasil disalin!");
      setTimeout(() => {
        el.btnCopyOutput.textContent = prev;
        el.btnCopyOutput.classList.remove("copied");
      }, 1800);
    } catch {
      el.plainTextOutput.select();
      document.execCommand("copy");
      showToast("Plain text disalin!");
    }
  }

  function downloadPlainText() {
    const text = el.plainTextOutput.value;
    const extMap = { summary: "txt", csv: "csv", arduino: "h", json: "json" };
    const ext = extMap[state.outputFormat] || "txt";
    const stamp = new Date().toISOString().slice(0, 10);
    const blob = new Blob([text], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `esp32-relay-pins-${stamp}.${ext}`;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
    showToast(`File esp32-relay-pins-${stamp}.${ext} diunduh.`);
  }

  function populateManualPinSelect() {
    el.manualPinSelect.innerHTML = "";
    for (const p of SAFE_PINS) {
      const opt = document.createElement("option");
      opt.value = String(p.gpio);
      const side = p.side === "left" ? "Kiri" : "Kanan";
      opt.textContent = `GPIO ${p.gpio} (${side} #${p.index})`;
      el.manualPinSelect.appendChild(opt);
    }
  }

  function refreshAllViews() {
    refreshBoardVisuals();
    refreshInspector();
    refreshRelayList();
    refreshPlainTextOutput(false);
  }

  // ========================================================================
  // EVENT BINDINGS
  // ========================================================================
  function bindEvents() {
    // Transport tabs
    [el.tabBridge, el.tabWebSerial, el.tabSim].forEach((btn) => {
      btn.addEventListener("click", () => switchTransport(btn.dataset.transport));
    });

    el.btnRefreshPorts.addEventListener("click", () => {
      refreshComPorts();
      showToast("Daftar port COM diperbarui.");
    });

    el.btnConnect.addEventListener("click", connectTransport);

    el.btnAllOff.addEventListener("click", () => {
      stopAutoScan();
      sendCommand("ALL_OFF");
      showToast("Perintah ALL OFF dikirim.");
    });

    el.btnReleasePins.addEventListener("click", () => {
      stopAutoScan();
      sendCommand("RELEASE");
      showToast("Semua pin dikembalikan ke INPUT (Hi-Z).");
    });

    // SVG Hardware Buttons (RST = ALL_OFF, BOOT = INFO)
    el.btnSvgRst.addEventListener("click", () => {
      stopAutoScan();
      playUiTick(360, 0.06);
      sendCommand("ALL_OFF");
      showToast("Tombol RST: ALL OFF dikirim.");
    });

    el.btnSvgBoot.addEventListener("click", () => {
      playUiTick(620, 0.05);
      sendCommand("INFO");
    });

    // Logika Relay
    const setLogic = (logic) => {
      state.relayLogic = logic;
      el.btnLogicLow.classList.toggle("active", logic === "LOW");
      el.btnLogicHigh.classList.toggle("active", logic === "HIGH");
      el.logicHint.textContent =
        logic === "LOW"
          ? "Active-LOW: sinyal LOW menyalakan relay (umum pada modul relay optocoupler biru)."
          : "Active-HIGH: sinyal HIGH menyalakan relay (umum pada SSR, MOSFET, atau LED).";
      saveState();
    };
    el.btnLogicLow.addEventListener("click", () => setLogic("LOW"));
    el.btnLogicHigh.addEventListener("click", () => setLogic("HIGH"));

    // Mode Klik Pin
    const setClickMode = (mode) => {
      state.clickMode = mode;
      el.btnModePulse.classList.toggle("active", mode === "PULSE");
      el.btnModeToggle.classList.toggle("active", mode === "TOGGLE");
      el.pulseDurationGroup.style.opacity = mode === "PULSE" ? "1" : "0.55";
      saveState();
    };
    el.btnModePulse.addEventListener("click", () => setClickMode("PULSE"));
    el.btnModeToggle.addEventListener("click", () => setClickMode("TOGGLE"));

    // Durasi Pulse
    const setPulseMs = (val) => {
      const clamped = clamp(Number(val) || 800, 50, 15000);
      state.pulseMs = clamped;
      el.pulseMsInput.value = String(clamped);
      el.pulseMsLabel.textContent = `${clamped} ms`;
      document.querySelectorAll("#pulseDurationGroup .chip").forEach((c) => {
        c.classList.toggle("active", Number(c.dataset.ms) === clamped);
      });
      saveState();
    };
    document.querySelectorAll("#pulseDurationGroup .chip").forEach((chip) => {
      chip.addEventListener("click", () => setPulseMs(chip.dataset.ms));
    });
    el.pulseMsInput.addEventListener("change", (e) => setPulseMs(e.target.value));

    // Auto-Scan
    el.btnScanStart.addEventListener("click", startOrResumeAutoScan);
    el.btnScanNext.addEventListener("click", () => {
      if (!state.scan.running) return;
      state.scan.paused = false;
      updateScanUi();
      runNextScanStep();
    });
    el.btnScanStop.addEventListener("click", () => {
      stopAutoScan();
      if (state.connected) sendCommand("ALL_OFF");
    });

    // Inspector Actions
    el.btnInspPulse.addEventListener("click", () => {
      const pin = PIN_BY_ID.get(state.selectedPinId);
      if (pin?.testable) triggerPinPulse(pin.gpio);
    });
    el.btnInspToggle.addEventListener("click", () => {
      const pin = PIN_BY_ID.get(state.selectedPinId);
      if (pin?.testable) triggerPinToggle(pin.gpio);
    });

    el.btnMarkRelay.addEventListener("click", openRelayFormForSelected);

    el.btnMarkEmpty.addEventListener("click", () => {
      const pin = PIN_BY_ID.get(state.selectedPinId);
      if (!pin?.testable) return;
      state.records[String(pin.gpio)] = { status: "empty", updatedAt: Date.now() };
      el.relayForm.hidden = true;
      saveState();
      refreshAllViews();
      showToast(`GPIO ${pin.gpio} ditandai kosong (tidak ada relay).`);
    });

    el.btnMarkReset.addEventListener("click", () => {
      const pin = PIN_BY_ID.get(state.selectedPinId);
      if (!pin?.testable) return;
      delete state.records[String(pin.gpio)];
      el.relayForm.hidden = true;
      saveState();
      refreshAllViews();
      showToast(`Status GPIO ${pin.gpio} direset.`);
    });

    el.btnCancelRelayForm.addEventListener("click", () => {
      el.relayForm.hidden = true;
    });

    el.presetChips.addEventListener("click", (evt) => {
      const btn = evt.target.closest("button[data-preset]");
      if (!btn) return;
      el.inputDeviceName.value = btn.dataset.preset;
      el.inputDeviceName.focus();
    });

    el.relayForm.addEventListener("submit", (evt) => {
      evt.preventDefault();
      const pin = PIN_BY_ID.get(state.selectedPinId);
      if (!pin?.testable) return;
      const channel = el.inputChannel.value.trim() || nextChannelSuggestion();
      const name = el.inputDeviceName.value.trim() || "Relay";
      const logic = el.inputPinLogic.value === "HIGH" ? "HIGH" : "LOW";
      const note = el.inputNote.value.trim();

      state.records[String(pin.gpio)] = {
        status: "relay",
        channel,
        name,
        logic,
        note,
        updatedAt: Date.now()
      };
      el.relayForm.hidden = true;
      saveState();
      refreshAllViews();
      showToast(`Tersimpan: ${channel} → GPIO ${pin.gpio} (${name})`);
    });

    // Stage toggles
    el.chkHighlightSafe.addEventListener("change", (e) => {
      state.highlightSafeOnly = e.target.checked;
      refreshBoardVisuals();
    });
    el.chkUiSound.addEventListener("change", (e) => {
      state.uiSound = e.target.checked;
    });

    // List controls & Manual Add
    el.btnSortList.addEventListener("click", () => {
      state.sortMode = state.sortMode === "channel" ? "gpio" : "channel";
      saveState();
      refreshRelayList();
      refreshPlainTextOutput(false);
    });

    el.btnManualAddToggle.addEventListener("click", () => {
      const willOpen = el.manualAddForm.hidden;
      el.manualAddForm.hidden = !willOpen;
      if (willOpen) {
        el.manualChannelInput.value = nextChannelSuggestion();
        el.manualNameInput.value = "";
        el.manualNameInput.focus();
      }
    });

    el.manualAddForm.addEventListener("submit", (evt) => {
      evt.preventDefault();
      const gpio = Number(el.manualPinSelect.value);
      const pin = PIN_BY_GPIO.get(gpio);
      if (!pin) return;
      const channel = el.manualChannelInput.value.trim() || nextChannelSuggestion();
      const name = el.manualNameInput.value.trim() || "Relay";
      state.records[String(gpio)] = {
        status: "relay",
        channel,
        name,
        logic: state.relayLogic,
        note: "",
        updatedAt: Date.now()
      };
      el.manualAddForm.hidden = true;
      state.selectedPinId = pin.id;
      saveState();
      refreshAllViews();
      showToast(`Ditambahkan manual: ${channel} → GPIO ${gpio}`);
    });

    // Output Format & Actions
    document.querySelectorAll(".fmt-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        state.outputFormat = btn.dataset.fmt;
        document.querySelectorAll(".fmt-btn").forEach((b) => b.classList.toggle("active", b === btn));
        saveState();
        refreshPlainTextOutput(true);
      });
    });

    el.chkIncludeEmpty.addEventListener("change", (e) => {
      state.includeEmptyInOutput = e.target.checked;
      saveState();
      refreshPlainTextOutput(true);
    });

    el.plainTextOutput.addEventListener("input", () => {
      state.manualOutputEdited = true;
      el.manualEditFlag.hidden = false;
    });

    el.btnResyncOutput.addEventListener("click", () => {
      refreshPlainTextOutput(true);
      showToast("Output plain text disinkronkan ulang.");
    });

    el.btnCopyOutput.addEventListener("click", copyPlainTextToClipboard);
    el.btnDownloadOutput.addEventListener("click", downloadPlainText);

    el.btnClearAll.addEventListener("click", () => {
      if (Object.keys(state.records).length === 0 && !state.manualOutputEdited) return;
      if (!window.confirm("Hapus seluruh catatan pemetaan pin relay dan pin kosong?")) return;
      state.records = {};
      state.manualOutputEdited = false;
      saveState();
      refreshAllViews();
      showToast("Seluruh catatan pemetaan dibersihkan.");
    });

    // Serial Console Raw Command
    el.rawCmdForm.addEventListener("submit", (evt) => {
      evt.preventDefault();
      const cmd = el.rawCmdInput.value.trim();
      if (!cmd) return;
      sendCommand(cmd);
      el.rawCmdInput.value = "";
    });

    // Keyboard shortcut Esc -> ALL OFF
    window.addEventListener("keydown", (evt) => {
      if (evt.key === "Escape") {
        if (!el.relayForm.hidden) {
          el.relayForm.hidden = true;
          return;
        }
        if (state.connected) {
          stopAutoScan();
          sendCommand("ALL_OFF");
          showToast("Shortcut Esc: ALL OFF dikirim.");
        }
      }
    });

    // Apply loaded preferences to UI
    setLogic(state.relayLogic);
    setClickMode(state.clickMode);
    setPulseMs(state.pulseMs);
    el.chkIncludeEmpty.checked = state.includeEmptyInOutput;
    document.querySelectorAll(".fmt-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.fmt === state.outputFormat);
    });
  }

  // ========================================================================
  // BOOTSTRAP
  // ========================================================================
  function init() {
    loadState();
    buildSvgInteractiveOverlay();
    populateManualPinSelect();
    bindEvents();
    updateConnectionUi();
    refreshAllViews();
    initBridgeHealth();
  }

  init();
})();
