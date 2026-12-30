/*
 * =====================================================================
 * TEST RELAY HARDCODE 12 CHANNEL (3 MODUL x 4 CH) — ESP32
 * =====================================================================
 * KONFIGURASI PIN AKTUAL:
 *   Modul 1 (12V SRD-12VDC) : CH1=22, CH2=21, CH3=18, CH4=19  [WAJIB Jumper H]
 *   Modul 2 (12V SRD-12VDC) : CH1=27, CH2=14, CH3=13, CH4=23  [WAJIB Jumper H]
 *   Modul 3 (5V  SRD-05VDC) : CH1=32, CH2=33, CH3=25, CH4=26  [WAJIB Suplai 5V!]
 *
 * PERINGATAN KESELAMATAN SEBELUM COLOK LISTRIK:
 *   1. Modul 1 & 2 (12V): CABUT kabel 5V ESP32 dari DC+, pastikan semua
 *      jumper kuning S1-S4 di posisi "H" (HIGH), dan gabungkan Common GND
 *      (GND ESP32 <-> DC- Modul 1 <-> DC- Modul 2 <-> (-) Adaptor 12V).
 *   2. Modul 3 (5V): JANGAN PERNAH diberi 12V pada DC+! Tetap suplai 5V.
 *   3. Tahap Awal (Skenario 1): LEPAS seluruh kabel beban Solenoid Valve
 *      terlebih dahulu sampai ke-12 relay terverifikasi bunyi KLIK normal.
 * =====================================================================
 */

#include <Arduino.h>
#include <string.h>
#include <strings.h>

const int RELAY_COUNT = 12;

const int RELAY_PINS[RELAY_COUNT] = {
  // Modul Relay 1 — 12V (CH1 - CH4)
  22, 21, 18, 19,
  // Modul Relay 2 — 12V (CH1 - CH4)
  27, 14, 13, 23,
  // Modul Relay 3 — 5V  (CH1 - CH4)
  32, 33, 25, 26
};

const char* RELAY_LABELS[RELAY_COUNT] = {
  "Modul 1 [12V] - CH1",
  "Modul 1 [12V] - CH2",
  "Modul 1 [12V] - CH3",
  "Modul 1 [12V] - CH4",
  "Modul 2 [12V] - CH1",
  "Modul 2 [12V] - CH2",
  "Modul 2 [12V] - CH3",
  "Modul 2 [12V] - CH4",
  "Modul 3 [5V ] - CH1",
  "Modul 3 [5V ] - CH2",
  "Modul 3 [5V ] - CH3",
  "Modul 3 [5V ] - CH4"
};

// true  = Active-HIGH (Jumper posisi H) -> WAJIB true untuk Modul 1 & 2 (12V)!
// false = Active-LOW  (Jumper posisi L) -> Ubah 4 nilai terakhir ke false jika
//         jumper Modul 3 (5V) masih di posisi L (atau ketik "M3L" di Serial Monitor).
bool relayActiveHigh[RELAY_COUNT] = {
  // Modul 1 (12V) — WAJIB true (Jumper H)
  true, true, true, true,
  // Modul 2 (12V) — WAJIB true (Jumper H)
  true, true, true, true,
  // Modul 3 (5V)  — Default true (Jumper H); ganti false jika Jumper L
  true, true, true, true
};

const unsigned long ON_DURATION_MS   = 2000; // Nyala 2 detik per relay
const unsigned long GAP_DURATION_MS  = 1000; // Jeda mati 1 detik antar relay
const unsigned long BURST_TEST_MS    = 3000; // Durasi uji beban serentak (B / ALL)
const unsigned long SERIAL_FLUSH_MS  = 80;   // Dukungan jika Serial Monitor "No line ending"

enum TestMode {
  MODE_AUTO,
  MODE_MANUAL,
  MODE_BURST
};

TestMode currentMode = MODE_AUTO;
int autoStartIdx = 0;
int autoEndIdx   = RELAY_COUNT - 1;
int autoIndex    = 0;
bool autoPinIsOn = false;
unsigned long phaseStartedAt = 0;

char serialBuf[32];
size_t serialLen = 0;
unsigned long lastSerialCharAt = 0;

// ---------------------------------------------------------------------
// Helper Kendali Pin Aman (Anti-Glitch)
// ---------------------------------------------------------------------

void writeRelay(int idx, bool turnOn) {
  if (idx < 0 || idx >= RELAY_COUNT) return;
  int level = turnOn
    ? (relayActiveHigh[idx] ? HIGH : LOW)
    : (relayActiveHigh[idx] ? LOW  : HIGH);
  digitalWrite(RELAY_PINS[idx], level);
}

void allRelaysOff() {
  for (int i = 0; i < RELAY_COUNT; i++) {
    writeRelay(i, false);
  }
}

void startAutoRelay(int idx) {
  allRelaysOff();
  autoIndex = idx;
  writeRelay(autoIndex, true);
  autoPinIsOn = true;
  phaseStartedAt = millis();

  Serial.print(">>> [ON ] #");
  if (autoIndex + 1 < 10) Serial.print(" ");
  Serial.print(autoIndex + 1);
  Serial.print("/12 | GPIO ");
  Serial.print(RELAY_PINS[autoIndex]);
  Serial.print(" | ");
  Serial.print(RELAY_LABELS[autoIndex]);
  Serial.print(" | Logika: ");
  Serial.println(relayActiveHigh[autoIndex] ? "ACTIVE-HIGH (H)" : "ACTIVE-LOW (L)");
}

void startAutoRange(int startIdx, int endIdx, const char* label) {
  autoStartIdx = startIdx;
  autoEndIdx   = endIdx;
  currentMode  = MODE_AUTO;
  Serial.print("[AUTO] Memulai pemindaian bergantian: ");
  Serial.println(label);
  startAutoRelay(autoStartIdx);
}

void printHelp() {
  Serial.println();
  Serial.println("============================================================");
  Serial.println("   DIAGNOSTIK HARDCODE 12 RELAY (MODUL 1-2: 12V | MODUL 3: 5V)");
  Serial.println("============================================================");
  for (int i = 0; i < RELAY_COUNT; i++) {
    Serial.print("  [");
    if (i + 1 < 10) Serial.print(" ");
    Serial.print(i + 1);
    Serial.print("] GPIO ");
    Serial.print(RELAY_PINS[i]);
    Serial.print(" -> ");
    Serial.print(RELAY_LABELS[i]);
    Serial.print("  (");
    Serial.print(relayActiveHigh[i] ? "Active-HIGH / H" : "Active-LOW / L");
    Serial.println(")");
  }
  Serial.println("------------------------------------------------------------");
  Serial.println("Perintah Serial Monitor (115200 baud):");
  Serial.println("  1..12 = Tahan ON 1 relay spesifik (cek kabel / ukur V)");
  Serial.println("  0     = Matikan SEMUA 12 relay (ALL OFF)");
  Serial.println("  A     = Auto-Loop SEMUA 12 relay (1 -> 12)");
  Serial.println("  M12   = Auto-Loop HANYA 8 relay 12V (Modul 1 & 2: #1..#8)");
  Serial.println("  M1    = Auto-Loop HANYA Modul 1 (12V: GPIO 22,21,18,19)");
  Serial.println("  M2    = Auto-Loop HANYA Modul 2 (12V: GPIO 27,14,13,23)");
  Serial.println("  M3    = Auto-Loop HANYA Modul 3 (5V : GPIO 32,33,25,26)");
  Serial.println("  B     = Uji Beban: NYALAKAN 8 RELAY 12V SERENTAK (3 dtk)");
  Serial.println("  ALL   = Uji Beban: NYALAKAN SEMUA 12 RELAY SERENTAK (3 dtk)");
  Serial.println("  M3L   = Ubah Modul 3 (5V) ke Active-LOW  (Jumper L)");
  Serial.println("  M3H   = Ubah Modul 3 (5V) ke Active-HIGH (Jumper H)");
  Serial.println("  I     = Tampilkan ulang daftar pin & perintah");
  Serial.println("============================================================");
}

// ---------------------------------------------------------------------
// Parser Perintah Serial Non-Blocking
// ---------------------------------------------------------------------

bool isAllDigits(const char* s) {
  if (s == nullptr || s[0] == '\0') return false;
  for (size_t i = 0; s[i] != '\0'; i++) {
    if (s[i] < '0' || s[i] > '9') return false;
  }
  return true;
}

void processCommand(char* raw) {
  while (*raw == ' ' || *raw == '\t') raw++;
  size_t len = strlen(raw);
  while (len > 0 && (raw[len - 1] == ' ' || raw[len - 1] == '\t')) {
    raw[--len] = '\0';
  }
  if (len == 0) return;

  if (isAllDigits(raw)) {
    int num = atoi(raw);
    if (num == 0) {
      allRelaysOff();
      currentMode = MODE_MANUAL;
      Serial.println("[STOP] Semua 12 relay dimatikan (ALL OFF).");
      return;
    }
    if (num >= 1 && num <= RELAY_COUNT) {
      int idx = num - 1;
      allRelaysOff();
      writeRelay(idx, true);
      currentMode = MODE_MANUAL;
      Serial.print("[MANUAL] TAHAN ON -> #");
      Serial.print(num);
      Serial.print(" | GPIO ");
      Serial.print(RELAY_PINS[idx]);
      Serial.print(" (");
      Serial.print(RELAY_LABELS[idx]);
      Serial.println(")");
      return;
    }
    Serial.println("[ERR] Nomor channel harus 1..12 (atau 0 untuk ALL OFF).");
    return;
  }

  if (strcasecmp(raw, "A") == 0) {
    startAutoRange(0, RELAY_COUNT - 1, "SEMUA 12 Relay (#1 -> #12)");
  } else if (strcasecmp(raw, "M12") == 0) {
    startAutoRange(0, 7, "Hanya 8 Relay 12V (Modul 1 & Modul 2: #1 -> #8)");
  } else if (strcasecmp(raw, "M1") == 0) {
    startAutoRange(0, 3, "Hanya Modul 1 [12V] (#1 -> #4)");
  } else if (strcasecmp(raw, "M2") == 0) {
    startAutoRange(4, 7, "Hanya Modul 2 [12V] (#5 -> #8)");
  } else if (strcasecmp(raw, "M3") == 0) {
    startAutoRange(8, 11, "Hanya Modul 3 [5V] (#9 -> #12)");
  } else if (strcasecmp(raw, "B") == 0) {
    allRelaysOff();
    for (int i = 0; i < 8; i++) {
      writeRelay(i, true);
    }
    currentMode = MODE_BURST;
    phaseStartedAt = millis();
    Serial.println("[BEBAN] 8 RELAY 12V (Modul 1 & 2) ON SERENTAK selama 3 detik...");
  } else if (strcasecmp(raw, "ALL") == 0) {
    allRelaysOff();
    for (int i = 0; i < RELAY_COUNT; i++) {
      writeRelay(i, true);
    }
    currentMode = MODE_BURST;
    phaseStartedAt = millis();
    Serial.println("[BEBAN] SEMUA 12 RELAY (Modul 1, 2 & 3) ON SERENTAK selama 3 detik...");
  } else if (strcasecmp(raw, "M3L") == 0) {
    for (int i = 8; i < 12; i++) {
      relayActiveHigh[i] = false;
    }
    allRelaysOff();
    currentMode = MODE_MANUAL;
    Serial.println("[CONFIG] Modul 3 (5V) diubah ke ACTIVE-LOW (Jumper L). Semua relay OFF.");
  } else if (strcasecmp(raw, "M3H") == 0) {
    for (int i = 8; i < 12; i++) {
      relayActiveHigh[i] = true;
    }
    allRelaysOff();
    currentMode = MODE_MANUAL;
    Serial.println("[CONFIG] Modul 3 (5V) diubah ke ACTIVE-HIGH (Jumper H). Semua relay OFF.");
  } else if (strcasecmp(raw, "I") == 0) {
    printHelp();
  } else {
    Serial.print("[ERR] Perintah tidak dikenal: '");
    Serial.print(raw);
    Serial.println("'. Ketik 'I' untuk melihat daftar perintah.");
  }
}

void pollSerial() {
  while (Serial.available() > 0) {
    char c = (char)Serial.read();
    if (c == '\r' || c == '\n') {
      if (serialLen > 0) {
        serialBuf[serialLen] = '\0';
        processCommand(serialBuf);
        serialLen = 0;
      }
      continue;
    }
    if (serialLen < sizeof(serialBuf) - 1) {
      serialBuf[serialLen++] = c;
      lastSerialCharAt = millis();
    } else {
      serialLen = 0;
    }
  }

  if (serialLen > 0 && (millis() - lastSerialCharAt >= SERIAL_FLUSH_MS)) {
    serialBuf[serialLen] = '\0';
    processCommand(serialBuf);
    serialLen = 0;
  }
}

// ---------------------------------------------------------------------
// Arduino Setup & Loop
// ---------------------------------------------------------------------

void setup() {
  Serial.begin(115200);
  delay(300);

  for (int i = 0; i < RELAY_COUNT; i++) {
    writeRelay(i, false);
    pinMode(RELAY_PINS[i], OUTPUT);
    writeRelay(i, false);
  }

  printHelp();
  startAutoRange(0, RELAY_COUNT - 1, "SEMUA 12 Relay (#1 -> #12)");
}

void loop() {
  pollSerial();
  unsigned long now = millis();

  if (currentMode == MODE_BURST) {
    if (now - phaseStartedAt >= BURST_TEST_MS) {
      allRelaysOff();
      currentMode = MODE_MANUAL;
      Serial.println("[BEBAN] Selesai -> ALL OFF. Ketik 'A' / 'M12' untuk Auto-Loop.");
    }
    return;
  }

  if (currentMode == MODE_AUTO) {
    if (autoPinIsOn) {
      if (now - phaseStartedAt >= ON_DURATION_MS) {
        writeRelay(autoIndex, false);
        autoPinIsOn = false;
        phaseStartedAt = now;

        Serial.print("    [OFF] #");
        Serial.println(autoIndex + 1);

        autoIndex++;
        if (autoIndex > autoEndIdx) {
          autoIndex = autoStartIdx;
          Serial.println("--- Siklus selesai, mengulang dari awal rentang ---");
        }
      }
    } else {
      if (now - phaseStartedAt >= GAP_DURATION_MS) {
        startAutoRelay(autoIndex);
      }
    }
  }
}
