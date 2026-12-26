/*
 * ============================================================================
 * ESP32 PIN FINDER — FIRMWARE PENGUJIAN PIN RELAY INTERAKTIF (STANDALONE)
 * ============================================================================
 * Tujuan:
 *   Memungkinkan pengujian pin GPIO satu per satu secara interaktif dari
 *   aplikasi "ESP32 Pin Finder" melalui USB Serial (115200 baud) untuk
 *   menemukan pin mana saja yang terhubung ke modul relay.
 *
 * Keunggulan:
 *   - Nol dependensi library eksternal (cukup board package ESP32 standar).
 *   - Non-blocking (millis()): pulsa relay mati otomatis tanpa memblokir serial.
 *   - Anti-glitch: level OFF ditulis SEBELUM pinMode(OUTPUT) agar relay
 *     Active-LOW tidak berkedip/berbunyi saat pertama kali diinisialisasi.
 *   - Mendukung ESP32 standar (38-pin DevKit / WROOM-32) maupun ESP32-S3.
 *   - Otomatis melindungi pin Flash internal, Input-Only, dan UART0 USB.
 *
 * Protokol USB Serial (115200 baud, akhiran '\n'):
 *   PING                              -> PONG
 *   INFO                              -> JSON info board & daftar pin aman
 *   PULSE <pin> <ms> <LOW|HIGH>       -> Nyalakan pin selama <ms> (50..15000)
 *   SET <pin> <ON|OFF> <LOW|HIGH>     -> Toggle pin ON/OFF manual
 *   ALL_OFF                           -> Matikan seluruh pin yang aktif
 *   RELEASE                           -> Kembalikan pin terinisialisasi ke INPUT
 *   STATUS                            -> JSON daftar pin yang sedang ON
 * ============================================================================
 */

#include <Arduino.h>
#include <string.h>
#include <strings.h>

const char* FW_VERSION = "1.0.0";
const uint32_t SERIAL_BAUD = 115200;
const uint32_t MIN_PULSE_MS = 50;
const uint32_t MAX_PULSE_MS = 15000;
const size_t MAX_CMD_LEN = 128;

// Whitelist pin GPIO output aman berdasarkan target chip ESP32
#if defined(CONFIG_IDF_TARGET_ESP32S3)
  const char* BOARD_PROFILE = "ESP32_S3";
  const int SAFE_PINS[] = {
    1, 2, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
    21, 38, 39, 40, 41, 42, 47, 48
  };
#else
  // Default: ESP32 DevKit 38-Pin (ESP-WROOM-32) — 19 pin output aman
  // Menolak: Flash (6-11), Input-Only (34-39), UART0 USB (1, 3), Boot (0)
  const char* BOARD_PROFILE = "ESP32_38PIN";
  const int SAFE_PINS[] = {
    2, 4, 5, 12, 13, 14, 15, 16, 17, 18, 19, 21, 22, 23, 25, 26, 27, 32, 33
  };
#endif

const size_t SAFE_PIN_COUNT = sizeof(SAFE_PINS) / sizeof(SAFE_PINS[0]);

struct PinRuntime {
  bool initialized;
  bool activeLow;
  bool isOn;
  bool pulseActive;
  unsigned long pulseOffAt;
};

PinRuntime pinStates[SAFE_PIN_COUNT];
char cmdBuf[MAX_CMD_LEN + 1];
size_t cmdLen = 0;

// ----------------------------------------------------------------------------
// Helper Pencarian & Kendali Pin Aman
// ----------------------------------------------------------------------------

int findSafePinIndex(int pin) {
  for (size_t i = 0; i < SAFE_PIN_COUNT; i++) {
    if (SAFE_PINS[i] == pin) {
      return (int)i;
    }
  }
  return -1;
}

void writePinLogic(int pin, bool activeLow, bool turnOn) {
  int level = turnOn ? (activeLow ? LOW : HIGH) : (activeLow ? HIGH : LOW);
  digitalWrite(pin, level);
}

void ensurePinInitializedOff(int idx, bool activeLow) {
  int pin = SAFE_PINS[idx];
  if (!pinStates[idx].initialized) {
    // Tulis level OFF terlebih dahulu sebelum pinMode(OUTPUT) agar bebas kedip
    writePinLogic(pin, activeLow, false);
    pinMode(pin, OUTPUT);
    writePinLogic(pin, activeLow, false);
    pinStates[idx].initialized = true;
    pinStates[idx].activeLow = activeLow;
    pinStates[idx].isOn = false;
    pinStates[idx].pulseActive = false;
    pinStates[idx].pulseOffAt = 0;
  } else if (pinStates[idx].activeLow != activeLow) {
    pinStates[idx].activeLow = activeLow;
    if (!pinStates[idx].isOn) {
      writePinLogic(pin, activeLow, false);
    }
  }
}

// ----------------------------------------------------------------------------
// Pemancar Respon JSON Ringkas (Nol Dependensi)
// ----------------------------------------------------------------------------

void emitPinState(int pin, bool on, const char* mode, bool activeLow, uint32_t durationMs = 0) {
  Serial.print("{\"event\":\"pin_state\",\"pin\":");
  Serial.print(pin);
  Serial.print(",\"on\":");
  Serial.print(on ? "true" : "false");
  Serial.print(",\"mode\":\"");
  Serial.print(mode);
  Serial.print("\",\"active_low\":");
  Serial.print(activeLow ? "true" : "false");
  if (durationMs > 0) {
    Serial.print(",\"duration_ms\":");
    Serial.print(durationMs);
  }
  Serial.println("}");
}

void emitError(const char* code, int pin, const char* message) {
  Serial.print("{\"event\":\"error\",\"code\":\"");
  Serial.print(code);
  Serial.print("\",\"pin\":");
  Serial.print(pin);
  Serial.print(",\"message\":\"");
  Serial.print(message);
  Serial.println("\"}");
}

void emitInfo() {
  Serial.print("{\"event\":\"info\",\"fw\":\"");
  Serial.print(FW_VERSION);
  Serial.print("\",\"chip\":\"");
  Serial.print(ESP.getChipModel());
  Serial.print("\",\"board\":\"");
  Serial.print(BOARD_PROFILE);
  Serial.print("\",\"safe_pins\":[");
  for (size_t i = 0; i < SAFE_PIN_COUNT; i++) {
    if (i > 0) Serial.print(",");
    Serial.print(SAFE_PINS[i]);
  }
  Serial.println("]}");
}

void emitStatus() {
  Serial.print("{\"event\":\"status\",\"active_pins\":[");
  bool first = true;
  for (size_t i = 0; i < SAFE_PIN_COUNT; i++) {
    if (pinStates[i].initialized && pinStates[i].isOn) {
      if (!first) Serial.print(",");
      Serial.print(SAFE_PINS[i]);
      first = false;
    }
  }
  Serial.println("]}");
}

// ----------------------------------------------------------------------------
// Aksi Kendali Pin
// ----------------------------------------------------------------------------

void turnAllOff() {
  size_t affected = 0;
  for (size_t i = 0; i < SAFE_PIN_COUNT; i++) {
    if (pinStates[i].initialized) {
      writePinLogic(SAFE_PINS[i], pinStates[i].activeLow, false);
      if (pinStates[i].isOn || pinStates[i].pulseActive) {
        affected++;
      }
      pinStates[i].isOn = false;
      pinStates[i].pulseActive = false;
      pinStates[i].pulseOffAt = 0;
    }
  }
  Serial.print("{\"event\":\"all_off\",\"affected\":");
  Serial.print(affected);
  Serial.println("}");
}

void releaseAllPins() {
  size_t released = 0;
  for (size_t i = 0; i < SAFE_PIN_COUNT; i++) {
    if (pinStates[i].initialized) {
      writePinLogic(SAFE_PINS[i], pinStates[i].activeLow, false);
      pinMode(SAFE_PINS[i], INPUT);
      pinStates[i].initialized = false;
      pinStates[i].isOn = false;
      pinStates[i].pulseActive = false;
      pinStates[i].pulseOffAt = 0;
      released++;
    }
  }
  Serial.print("{\"event\":\"released\",\"count\":");
  Serial.print(released);
  Serial.println("}");
}

bool parsePolarity(const char* token, bool defaultActiveLow) {
  if (token == nullptr || token[0] == '\0') {
    return defaultActiveLow;
  }
  if (strcasecmp(token, "HIGH") == 0 || strcasecmp(token, "ACTIVE_HIGH") == 0 || strcmp(token, "0") == 0) {
    return false;
  }
  return true; // LOW / ACTIVE_LOW / 1
}

// ----------------------------------------------------------------------------
// Parser Perintah Serial
// ----------------------------------------------------------------------------

void processCommand(char* line) {
  // Trim spasi awal/akhir
  while (*line == ' ' || *line == '\t' || *line == '\r' || *line == '\n') {
    line++;
  }
  size_t len = strlen(line);
  while (len > 0 && (line[len - 1] == ' ' || line[len - 1] == '\t' || line[len - 1] == '\r' || line[len - 1] == '\n')) {
    line[--len] = '\0';
  }
  if (len == 0) {
    return;
  }

  // Tokenisasi sederhana (maksimal 4 argumen)
  char* tok[4] = { nullptr, nullptr, nullptr, nullptr };
  int tokCount = 0;
  char* ctx = nullptr;
  char* part = strtok_r(line, " \t", &ctx);
  while (part != nullptr && tokCount < 4) {
    tok[tokCount++] = part;
    part = strtok_r(nullptr, " \t", &ctx);
  }
  if (tokCount == 0) {
    return;
  }

  if (strcasecmp(tok[0], "PING") == 0) {
    Serial.println("{\"event\":\"pong\"}");
    return;
  }

  if (strcasecmp(tok[0], "INFO") == 0) {
    emitInfo();
    return;
  }

  if (strcasecmp(tok[0], "STATUS") == 0) {
    emitStatus();
    return;
  }

  if (strcasecmp(tok[0], "ALL_OFF") == 0 || strcasecmp(tok[0], "STOP") == 0) {
    turnAllOff();
    return;
  }

  if (strcasecmp(tok[0], "RELEASE") == 0) {
    releaseAllPins();
    return;
  }

  if (strcasecmp(tok[0], "PULSE") == 0) {
    if (tokCount < 2) {
      emitError("BAD_ARGS", -1, "Format: PULSE <pin> [duration_ms] [LOW|HIGH]");
      return;
    }
    int pin = atoi(tok[1]);
    int idx = findSafePinIndex(pin);
    if (idx < 0) {
      emitError("UNSAFE_PIN", pin, "GPIO tidak termasuk whitelist output aman.");
      return;
    }

    uint32_t durationMs = (tokCount >= 3) ? (uint32_t)atol(tok[2]) : 800;
    if (durationMs < MIN_PULSE_MS) durationMs = MIN_PULSE_MS;
    if (durationMs > MAX_PULSE_MS) durationMs = MAX_PULSE_MS;

    bool activeLow = parsePolarity(tokCount >= 4 ? tok[3] : nullptr, true);

    ensurePinInitializedOff(idx, activeLow);
    writePinLogic(pin, activeLow, true);
    pinStates[idx].isOn = true;
    pinStates[idx].pulseActive = true;
    pinStates[idx].pulseOffAt = millis() + durationMs;

    emitPinState(pin, true, "PULSE", activeLow, durationMs);
    return;
  }

  if (strcasecmp(tok[0], "SET") == 0) {
    if (tokCount < 3) {
      emitError("BAD_ARGS", -1, "Format: SET <pin> <ON|OFF> [LOW|HIGH]");
      return;
    }
    int pin = atoi(tok[1]);
    int idx = findSafePinIndex(pin);
    if (idx < 0) {
      emitError("UNSAFE_PIN", pin, "GPIO tidak termasuk whitelist output aman.");
      return;
    }

    bool turnOn = (strcasecmp(tok[2], "ON") == 0 || strcmp(tok[2], "1") == 0);
    bool activeLow = parsePolarity(tokCount >= 4 ? tok[3] : nullptr, true);

    ensurePinInitializedOff(idx, activeLow);
    writePinLogic(pin, activeLow, turnOn);
    pinStates[idx].isOn = turnOn;
    pinStates[idx].pulseActive = false;
    pinStates[idx].pulseOffAt = 0;

    emitPinState(pin, turnOn, "TOGGLE", activeLow, 0);
    return;
  }

  emitError("UNKNOWN_CMD", -1, "Perintah tidak dikenali. Gunakan INFO, PULSE, SET, ALL_OFF, RELEASE.");
}

void pollSerialInput() {
  while (Serial.available() > 0) {
    char c = (char)Serial.read();
    if (c == '\r') {
      continue;
    }
    if (c == '\n') {
      cmdBuf[cmdLen] = '\0';
      processCommand(cmdBuf);
      cmdLen = 0;
    } else if (cmdLen < MAX_CMD_LEN) {
      cmdBuf[cmdLen++] = c;
    } else {
      // Buffer penuh -> reset aman
      cmdLen = 0;
      emitError("CMD_TOO_LONG", -1, "Perintah terlalu panjang.");
    }
  }
}

void updatePulseTimers() {
  unsigned long now = millis();
  for (size_t i = 0; i < SAFE_PIN_COUNT; i++) {
    if (pinStates[i].initialized && pinStates[i].pulseActive) {
      if ((long)(now - pinStates[i].pulseOffAt) >= 0) {
        writePinLogic(SAFE_PINS[i], pinStates[i].activeLow, false);
        pinStates[i].isOn = false;
        pinStates[i].pulseActive = false;
        pinStates[i].pulseOffAt = 0;
        emitPinState(SAFE_PINS[i], false, "PULSE_END", pinStates[i].activeLow, 0);
      }
    }
  }
}

// ----------------------------------------------------------------------------
// Arduino Lifecycle
// ----------------------------------------------------------------------------

void setup() {
  Serial.begin(SERIAL_BAUD);
  delay(150);

  for (size_t i = 0; i < SAFE_PIN_COUNT; i++) {
    pinStates[i].initialized = false;
    pinStates[i].activeLow = true;
    pinStates[i].isOn = false;
    pinStates[i].pulseActive = false;
    pinStates[i].pulseOffAt = 0;
  }

  // Tidak memaksa pin menjadi OUTPUT saat boot agar relay tidak memicu sendiri
  Serial.println("{\"event\":\"ready\",\"fw\":\"1.0.0\"}");
  emitInfo();
}

void loop() {
  pollSerialInput();
  updatePulseTimers();
  delay(2);
}
