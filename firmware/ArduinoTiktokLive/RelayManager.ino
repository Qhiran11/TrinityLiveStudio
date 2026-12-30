// =========================================================
// MANAJEMEN RELAY / AKTUATOR DINAMIS & ANTI-SPAM NON-BLOCKING
// =========================================================
// Berjalan deterministik pada Core 1 FreeRTOS (zero delay(), zero heap String churn).

const size_t MAX_RELAYS = 16;
const uint32_t MIN_RELAY_DURATION_MS = 50;
const uint32_t MAX_RELAY_DURATION_MS = 300000;
const uint32_t MAX_RELAY_COOLDOWN_MS = 300000;
const uint8_t MAX_RELAY_QUEUE_LIMIT = 20;
const size_t RELAY_ACTION_QUEUE_DEPTH = 32;

// Whitelist pin GPIO output yang aman pada ESP32 (menolak flash 6-11, input-only 34-39, UART0 1/3, boot 0)
const int SAFE_OUTPUT_PINS[] = {
  2, 4, 5, 12, 13, 14, 15, 16, 17, 18, 19, 21, 22, 23, 25, 26, 27, 32, 33
};
const size_t SAFE_OUTPUT_PINS_COUNT = sizeof(SAFE_OUTPUT_PINS) / sizeof(SAFE_OUTPUT_PINS[0]);

const uint8_t ACTION_KIND_EVENT = 1;
const uint8_t ACTION_KIND_STOP_ALL = 2;

struct RelayActionMsg {
  uint8_t kind;
  char eventType[12];
  uint32_t value;
};

struct RelayRule {
  char id[32];
  char name[48];
  int pin;
  bool activeLow;
  bool enabled;
  char eventType[12];     // LIKE, GIFT, FOLLOW, SHARE, COMMENT
  uint32_t minThreshold;  // kelipatan/minimal nilai pemicu (>= 1)
  uint32_t durationMs;    // durasi aktif (ms)
  uint32_t cooldownMs;    // jeda anti-spam setelah mati (ms)
  uint32_t maxDurationMs; // batas durasi maksimal untuk mode EXTEND (ms)
  char spamMode[12];      // IGNORE, EXTEND, QUEUE
  uint8_t maxQueue;       // batas antrean maksimal untuk mode QUEUE

  // State runtime non-blocking
  bool isActive;
  unsigned long activatedAt;
  unsigned long activeUntil;
  unsigned long cooldownUntil;
  uint32_t eventCounter;
  uint8_t pendingQueue;
};

struct RelayTestState {
  bool active;
  int pin;
  bool activeLow;
  unsigned long activeUntil;
};

RelayRule relayRules[MAX_RELAYS];
size_t relayRuleCount = 0;
RelayTestState relayTestState = { false, -1, false, 0 };

// Konfigurasi bawaan 12 channel aktual (Active-HIGH / Jumper posisi H) saat NVS belum diisi:
//   Modul 1 [12V]: GPIO 22, 21, 18, 19 (Valve 1-4)
//   Modul 2 [12V]: GPIO 27, 14, 13, 23 (Valve 5-7 + Cadangan M2-CH4)
//   Modul 3 [5V ]: GPIO 32, 33, 25, 26 (Pingpong, Gelembung, Sprayer, Sirene)
struct DefaultRelaySpec {
  const char* id;
  const char* name;
  int pin;
  bool activeLow;
  const char* eventType;
  uint32_t minThreshold;
  uint32_t durationMs;
  uint32_t cooldownMs;
  uint32_t maxDurationMs;
  const char* spamMode;
  uint8_t maxQueue;
};

const DefaultRelaySpec DEFAULT_RIG_12CH_RELAYS[] = {
  // Modul 1 [12V] — WAJIB Jumper H (activeLow = false)
  { "valve_1",    "Valve 1",             22, false, "GIFT", 199,  1000, 1000,  3000, "IGNORE", 3 },
  { "valve_2",    "Valve 2",             21, false, "GIFT", 100,  1000, 1000,  3000, "IGNORE", 3 },
  { "valve_3",    "Valve 3",             18, false, "GIFT",  99,  1000, 1000,  3000, "IGNORE", 3 },
  { "valve_4",    "Valve 4",             19, false, "GIFT",  15,   800,  800,  2400, "QUEUE",  5 },
  // Modul 2 [12V] — WAJIB Jumper H (activeLow = false)
  { "valve_5",    "Valve 5",             27, false, "GIFT",  10,   800,  800,  2400, "QUEUE",  5 },
  { "valve_6",    "Valve 6",             14, false, "LIKE",  50,   800,  800,  2400, "QUEUE",  5 },
  { "valve_7",    "Valve 7 (Tiup Balon)",13, false, "GIFT",  20,  3000, 1000, 12000, "EXTEND", 5 },
  { "modul2_ch4", "Cadangan (M2-CH4)",   23, false, "GIFT",  50,  1000, 1000,  3000, "IGNORE", 3 },
  // Modul 3 [5V]  — Default Jumper H (activeLow = false; dapat diubah di aplikasi)
  { "pingpong",   "Pelontar Pingpong",   32, false, "GIFT",   5,  3000,  800, 12000, "EXTEND", 5 },
  { "gelembung",  "Mesin Gelembung",     33, false, "GIFT",  30,  4000, 1000, 16000, "EXTEND", 5 },
  { "sprayer",    "Sprayer / Hujan",     25, false, "GIFT", 149, 10000, 2000, 30000, "EXTEND", 3 },
  { "sirene",     "Lampu Sirene",        26, false, "GIFT",   6,  4000, 1000, 16000, "EXTEND", 5 },
};
const size_t DEFAULT_RIG_12CH_COUNT = sizeof(DEFAULT_RIG_12CH_RELAYS) / sizeof(DEFAULT_RIG_12CH_RELAYS[0]);

bool applyRelaysConfigJsonInternal(
  const String& jsonPayload,
  bool persistToNvs,
  String& outError,
  size_t& outCount
);

inline void lockRelays() {
  if (relayMutex != nullptr) {
    xSemaphoreTakeRecursive(relayMutex, portMAX_DELAY);
  }
}

inline void unlockRelays() {
  if (relayMutex != nullptr) {
    xSemaphoreGiveRecursive(relayMutex);
  }
}

inline void copyStrSafe(char* dst, size_t dstSize, const char* src) {
  if (dstSize == 0) {
    return;
  }
  if (src == nullptr) {
    dst[0] = '\0';
    return;
  }
  strncpy(dst, src, dstSize - 1);
  dst[dstSize - 1] = '\0';
}


// =========================================================
// ANTREAN ANTAR-CORE (CORE 0 -> CORE 1)
// =========================================================

bool enqueueRelayEvent(const char* eventType, uint32_t value) {
  if (relayActionQueue == nullptr || eventType == nullptr) {
    triggerRelaysForEvent(String(eventType ? eventType : ""), value);
    return true;
  }
  RelayActionMsg msg;
  memset(&msg, 0, sizeof(msg));
  msg.kind = ACTION_KIND_EVENT;
  copyStrSafe(msg.eventType, sizeof(msg.eventType), eventType);
  msg.value = (value < 1) ? 1 : value;
  return xQueueSend(relayActionQueue, &msg, 0) == pdTRUE;
}

bool enqueueStopAllRelays() {
  if (relayActionQueue == nullptr) {
    turnOffAllConfiguredRelays();
    return true;
  }
  RelayActionMsg msg;
  memset(&msg, 0, sizeof(msg));
  msg.kind = ACTION_KIND_STOP_ALL;
  // Prioritaskan Stop Darurat di bagian depan antrean!
  return xQueueSendToFront(relayActionQueue, &msg, 0) == pdTRUE;
}

void drainRelayActionQueue() {
  if (relayActionQueue == nullptr) {
    return;
  }
  RelayActionMsg msg;
  while (xQueueReceive(relayActionQueue, &msg, 0) == pdTRUE) {
    if (msg.kind == ACTION_KIND_STOP_ALL) {
      turnOffAllConfiguredRelays();
    } else if (msg.kind == ACTION_KIND_EVENT) {
      triggerRelaysForEvent(String(msg.eventType), msg.value);
    }
  }
}


// =========================================================
// VALIDASI HARDWARE & KONFIGURASI
// =========================================================

bool isSafeOutputPin(int pin) {
  for (size_t i = 0; i < SAFE_OUTPUT_PINS_COUNT; i++) {
    if (SAFE_OUTPUT_PINS[i] == pin) {
      return true;
    }
  }
  return false;
}

bool isValidEventType(const String& ev) {
  return (
    ev == "LIKE" ||
    ev == "GIFT" ||
    ev == "FOLLOW" ||
    ev == "SHARE" ||
    ev == "COMMENT"
  );
}

bool isValidSpamMode(const String& mode) {
  return (mode == "IGNORE" || mode == "EXTEND" || mode == "QUEUE");
}

bool isPinUsedByRelay(int pin) {
  lockRelays();
  bool used = false;
  for (size_t i = 0; i < relayRuleCount; i++) {
    if (relayRules[i].pin == pin) {
      used = true;
      break;
    }
  }
  unlockRelays();
  return used;
}

size_t getRelayCount() {
  lockRelays();
  size_t count = relayRuleCount;
  unlockRelays();
  return count;
}

void writeRelayPinSafe(int pin, bool activeLow, bool turnOn) {
  int level = turnOn ? (activeLow ? LOW : HIGH) : (activeLow ? HIGH : LOW);
  digitalWrite(pin, level);
}

void configureRelayPinOff(int pin, bool activeLow) {
  // Tulis level OFF terlebih dahulu sebelum pinMode(OUTPUT) agar relay Active-LOW tidak berkedip
  writeRelayPinSafe(pin, activeLow, false);
  pinMode(pin, OUTPUT);
  writeRelayPinSafe(pin, activeLow, false);
}

void turnOffAllConfiguredRelays() {
  lockRelays();
  if (relayTestState.active && isSafeOutputPin(relayTestState.pin)) {
    writeRelayPinSafe(relayTestState.pin, relayTestState.activeLow, false);
    relayTestState.active = false;
  }

  for (size_t i = 0; i < relayRuleCount; i++) {
    if (isSafeOutputPin(relayRules[i].pin)) {
      writeRelayPinSafe(relayRules[i].pin, relayRules[i].activeLow, false);
    }
    relayRules[i].isActive = false;
    relayRules[i].pendingQueue = 0;
    relayRules[i].eventCounter = 0;
  }
  unlockRelays();
}


// =========================================================
// PERSISTENSI PREFERENCES (NVS)
// =========================================================

bool saveRelaysToPreferences(const String& normalizedJson) {
  Preferences relayPrefs;
  if (!relayPrefs.begin("relay-config", false)) {
    Serial.println("[RELAY] Gagal membuka Preferences relay-config.");
    return false;
  }

  size_t written = relayPrefs.putString("relays_json", normalizedJson);
  relayPrefs.end();
  return written > 0;
}

void loadDefaultRig12Relays() {
  lockRelays();
  relayRuleCount = 0;
  for (size_t i = 0; i < DEFAULT_RIG_12CH_COUNT && i < MAX_RELAYS; i++) {
    const DefaultRelaySpec& spec = DEFAULT_RIG_12CH_RELAYS[i];
    if (!isSafeOutputPin(spec.pin)) {
      continue;
    }
    RelayRule& rule = relayRules[relayRuleCount];
    memset(&rule, 0, sizeof(rule));
    copyStrSafe(rule.id, sizeof(rule.id), spec.id);
    copyStrSafe(rule.name, sizeof(rule.name), spec.name);
    rule.pin = spec.pin;
    rule.activeLow = spec.activeLow;
    rule.enabled = true;
    copyStrSafe(rule.eventType, sizeof(rule.eventType), spec.eventType);
    rule.minThreshold = spec.minThreshold;
    rule.durationMs = spec.durationMs;
    rule.cooldownMs = spec.cooldownMs;
    rule.maxDurationMs = spec.maxDurationMs;
    copyStrSafe(rule.spamMode, sizeof(rule.spamMode), spec.spamMode);
    rule.maxQueue = spec.maxQueue;

    configureRelayPinOff(rule.pin, rule.activeLow);
    relayRuleCount++;
  }
  unlockRelays();

  Serial.print("[RELAY] Memuat template bawaan Rig 12-Ch Active-HIGH (");
  Serial.print(relayRuleCount);
  Serial.println(" pin OFF aman: 22,21,18,19 | 27,14,13,23 | 32,33,25,26).");
}

void initRelayManager() {
  relayRuleCount = 0;
  relayTestState.active = false;

  if (relayActionQueue == nullptr) {
    relayActionQueue = xQueueCreate(RELAY_ACTION_QUEUE_DEPTH, sizeof(RelayActionMsg));
  }

  Preferences relayPrefs;
  if (!relayPrefs.begin("relay-config", true)) {
    Serial.println("[RELAY] Preferences relay-config belum ada -> memuat bawaan 12-Ch Active-HIGH.");
    loadDefaultRig12Relays();
    return;
  }

  String savedJson = relayPrefs.getString("relays_json", "");
  relayPrefs.end();

  if (savedJson.length() == 0) {
    Serial.println("[RELAY] Belum ada konfigurasi tersimpan -> memuat bawaan 12-Ch Active-HIGH.");
    loadDefaultRig12Relays();
    return;
  }

  String parseErr;
  size_t loadedCount = 0;
  if (applyRelaysConfigJsonInternal(savedJson, false, parseErr, loadedCount)) {
    Serial.print("[RELAY] Memuat ");
    Serial.print(loadedCount);
    Serial.println(" relay dari Preferences (seluruh pin OFF aman).");
  } else {
    Serial.print("[RELAY] Gagal memuat konfigurasi tersimpan (");
    Serial.print(parseErr);
    Serial.println(") -> memuat bawaan 12-Ch Active-HIGH.");
    loadDefaultRig12Relays();
  }
}


// =========================================================
// PARSE, VALIDASI, DAN TERAPKAN KONFIGURASI JSON
// =========================================================

bool applyRelaysConfigJson(const String& jsonPayload, String& outError, size_t& outCount) {
  return applyRelaysConfigJsonInternal(jsonPayload, true, outError, outCount);
}

bool applyRelaysConfigJsonInternal(
  const String& jsonPayload,
  bool persistToNvs,
  String& outError,
  size_t& outCount
) {
  MAKE_DYNAMIC_JSON_DOC(doc, 8192);
  DeserializationError err = deserializeJson(doc, jsonPayload);
  if (err) {
    outError = String("JSON tidak valid: ") + err.c_str();
    return false;
  }

  JsonArray relaysArr;
  if (doc.is<JsonObject>() && doc["relays"].is<JsonArray>()) {
    relaysArr = doc["relays"].as<JsonArray>();
  } else if (doc.is<JsonArray>()) {
    relaysArr = doc.as<JsonArray>();
  } else {
    outError = "Field 'relays' berupa array wajib ada.";
    return false;
  }

  if (relaysArr.size() > MAX_RELAYS) {
    outError = String("Maksimal ") + MAX_RELAYS + " relay/aktuator.";
    return false;
  }

  RelayRule tempRules[MAX_RELAYS];
  memset(tempRules, 0, sizeof(tempRules));
  size_t tempCount = 0;

  for (JsonVariant item : relaysArr) {
    if (!item.is<JsonObject>()) {
      outError = "Setiap entri relay harus berupa objek JSON.";
      return false;
    }

    JsonObject obj = item.as<JsonObject>();
    int pin = obj["pin"] | -1;
    if (!isSafeOutputPin(pin)) {
      outError = String("GPIO ") + pin + " tidak aman atau tidak diizinkan untuk output ESP32.";
      return false;
    }

    for (size_t k = 0; k < tempCount; k++) {
      if (tempRules[k].pin == pin) {
        outError = String("Duplikasi pin terdeteksi pada GPIO ") + pin + ".";
        return false;
      }
    }

    String eventType = String(obj["event"] | "LIKE");
    eventType.toUpperCase();
    if (!isValidEventType(eventType)) {
      outError = String("Event pemicu tidak dikenali: ") + eventType;
      return false;
    }

    String spamMode = String(obj["spam_mode"] | "IGNORE");
    spamMode.toUpperCase();
    if (!isValidSpamMode(spamMode)) {
      outError = String("Mode anti-spam tidak dikenali: ") + spamMode;
      return false;
    }

    uint32_t durationMs = obj["duration_ms"] | 1000;
    if (durationMs < MIN_RELAY_DURATION_MS || durationMs > MAX_RELAY_DURATION_MS) {
      outError = "duration_ms harus antara 50 hingga 300000 ms.";
      return false;
    }

    uint32_t cooldownMs = obj["cooldown_ms"] | 500;
    if (cooldownMs > MAX_RELAY_COOLDOWN_MS) {
      outError = "cooldown_ms maksimal 300000 ms.";
      return false;
    }

    uint32_t maxDurationMs = obj["max_duration_ms"] | (durationMs * 3);
    if (maxDurationMs < durationMs) {
      maxDurationMs = durationMs;
    }
    if (maxDurationMs > MAX_RELAY_DURATION_MS) {
      maxDurationMs = MAX_RELAY_DURATION_MS;
    }

    uint32_t minThreshold = obj["min_threshold"] | 1;
    if (minThreshold < 1) {
      minThreshold = 1;
    }

    uint8_t maxQueue = obj["max_queue"] | 5;
    if (maxQueue < 1) {
      maxQueue = 1;
    }
    if (maxQueue > MAX_RELAY_QUEUE_LIMIT) {
      maxQueue = MAX_RELAY_QUEUE_LIMIT;
    }

    RelayRule& rule = tempRules[tempCount];
    const char* rawId = obj["id"] | "";
    if (rawId != nullptr && rawId[0] != '\0') {
      copyStrSafe(rule.id, sizeof(rule.id), rawId);
    } else {
      snprintf(rule.id, sizeof(rule.id), "relay_%u", (unsigned)(tempCount + 1));
    }

    const char* rawName = obj["name"] | "";
    if (rawName != nullptr && rawName[0] != '\0') {
      copyStrSafe(rule.name, sizeof(rule.name), rawName);
    } else {
      snprintf(rule.name, sizeof(rule.name), "Relay GPIO %d", pin);
    }

    rule.pin = pin;
    rule.activeLow = obj["active_low"].isNull() ? false : obj["active_low"].as<bool>();
    rule.enabled = obj["enabled"].isNull() ? true : obj["enabled"].as<bool>();
    copyStrSafe(rule.eventType, sizeof(rule.eventType), eventType.c_str());
    rule.minThreshold = minThreshold;
    rule.durationMs = durationMs;
    rule.cooldownMs = cooldownMs;
    rule.maxDurationMs = maxDurationMs;
    copyStrSafe(rule.spamMode, sizeof(rule.spamMode), spamMode.c_str());
    rule.maxQueue = maxQueue;

    rule.isActive = false;
    rule.activatedAt = 0;
    rule.activeUntil = 0;
    rule.cooldownUntil = 0;
    rule.eventCounter = 0;
    rule.pendingQueue = 0;

    tempCount++;
  }

  lockRelays();
  turnOffAllConfiguredRelays();

  // Lepaskan pin lama yang sudah tidak masuk daftar baru ke INPUT agar tidak tertinggal HIGH/LOW
  for (size_t i = 0; i < relayRuleCount; i++) {
    int oldPin = relayRules[i].pin;
    bool stillUsed = false;
    for (size_t j = 0; j < tempCount; j++) {
      if (tempRules[j].pin == oldPin) {
        stillUsed = true;
        break;
      }
    }
    if (!stillUsed && isSafeOutputPin(oldPin)) {
      pinMode(oldPin, INPUT);
    }
  }

  for (size_t i = 0; i < tempCount; i++) {
    relayRules[i] = tempRules[i];
    configureRelayPinOff(relayRules[i].pin, relayRules[i].activeLow);
  }
  relayRuleCount = tempCount;
  outCount = relayRuleCount;
  unlockRelays();

  if (persistToNvs) {
    String normalized = serializeRelaysConfigJson();
    if (!saveRelaysToPreferences(normalized)) {
      outError = "Konfigurasi aktif diterapkan, tetapi gagal menyimpan ke Preferences.";
      return false;
    }
  }

  return true;
}

String serializeRelaysConfigJson() {
  MAKE_DYNAMIC_JSON_DOC(doc, 8192);
  JsonArray arr = JSON_ADD_ARRAY(doc, "relays");

  lockRelays();
  for (size_t i = 0; i < relayRuleCount; i++) {
    const RelayRule& r = relayRules[i];
    JsonObject obj = JSON_ADD_OBJECT(arr);
    obj["id"] = r.id;
    obj["name"] = r.name;
    obj["pin"] = r.pin;
    obj["active_low"] = r.activeLow;
    obj["enabled"] = r.enabled;
    obj["event"] = r.eventType;
    obj["min_threshold"] = r.minThreshold;
    obj["duration_ms"] = r.durationMs;
    obj["cooldown_ms"] = r.cooldownMs;
    obj["max_duration_ms"] = r.maxDurationMs;
    obj["spam_mode"] = r.spamMode;
    obj["max_queue"] = r.maxQueue;
  }
  unlockRelays();

  String output;
  serializeJson(doc, output);
  return output;
}


// =========================================================
// TEST RELAY NON-BLOCKING
// =========================================================

bool startTestRelayFromJson(
  const String& jsonPayload,
  String& outError,
  int& outPin,
  uint32_t& outDurationMs
) {
  MAKE_STATIC_JSON_DOC(doc, 384);
  DeserializationError err = deserializeJson(doc, jsonPayload);
  if (err) {
    outError = String("JSON TEST_RELAY tidak valid: ") + err.c_str();
    return false;
  }

  int pin = doc["pin"] | -1;
  bool activeLow = doc["active_low"].isNull() ? false : doc["active_low"].as<bool>();
  uint32_t durationMs = doc["duration_ms"] | 1000;

  lockRelays();
  const char* rawTargetId = doc["id"] | "";
  if (pin < 0 && rawTargetId != nullptr && rawTargetId[0] != '\0') {
    for (size_t i = 0; i < relayRuleCount; i++) {
      if (strcmp(relayRules[i].id, rawTargetId) == 0) {
        pin = relayRules[i].pin;
        activeLow = relayRules[i].activeLow;
        if (doc["duration_ms"].isNull()) {
          durationMs = relayRules[i].durationMs;
        }
        break;
      }
    }
  }

  if (!isSafeOutputPin(pin)) {
    unlockRelays();
    outError = String("GPIO ") + pin + " tidak aman untuk pengujian relay.";
    return false;
  }

  if (durationMs < MIN_RELAY_DURATION_MS || durationMs > 15000) {
    unlockRelays();
    outError = "Durasi test relay harus antara 50 hingga 15000 ms.";
    return false;
  }

  if (relayTestState.active && relayTestState.pin != pin) {
    writeRelayPinSafe(relayTestState.pin, relayTestState.activeLow, false);
  }

  configureRelayPinOff(pin, activeLow);
  writeRelayPinSafe(pin, activeLow, true);

  relayTestState.active = true;
  relayTestState.pin = pin;
  relayTestState.activeLow = activeLow;
  relayTestState.activeUntil = millis() + durationMs;
  unlockRelays();

  outPin = pin;
  outDurationMs = durationMs;
  return true;
}


// =========================================================
// PEMICU EVENT TIKTOK & ENGINE ANTI-SPAM NON-BLOCKING
// =========================================================

void activateRelayRuleAtWithDuration(
  size_t index,
  unsigned long now,
  uint32_t overrideDurationMs
) {
  if (index >= relayRuleCount) {
    return;
  }
  RelayRule& rule = relayRules[index];
  uint32_t effectiveDur = rule.durationMs;
  if (
    overrideDurationMs >= MIN_RELAY_DURATION_MS &&
    overrideDurationMs <= MAX_RELAY_DURATION_MS
  ) {
    effectiveDur = overrideDurationMs;
  }
  writeRelayPinSafe(rule.pin, rule.activeLow, true);
  rule.isActive = true;
  rule.activatedAt = now;
  rule.activeUntil = now + effectiveDur;
}

void activateRelayRuleAt(size_t index, unsigned long now) {
  activateRelayRuleAtWithDuration(index, now, 0);
}

bool triggerSingleRelayRuleAt(
  size_t index,
  unsigned long now,
  uint32_t overrideDurationMs,
  bool force
) {
  if (index >= relayRuleCount) {
    return false;
  }
  RelayRule& rule = relayRules[index];
  if (!rule.enabled && !force) {
    return false;
  }

  uint32_t effectiveDur = rule.durationMs;
  if (
    overrideDurationMs >= MIN_RELAY_DURATION_MS &&
    overrideDurationMs <= MAX_RELAY_DURATION_MS
  ) {
    effectiveDur = overrideDurationMs;
  }

  if (force) {
    activateRelayRuleAtWithDuration(index, now, overrideDurationMs);
    return true;
  }

  if (rule.isActive) {
    if (strcmp(rule.spamMode, "EXTEND") == 0) {
      uint32_t capDur = (rule.maxDurationMs >= effectiveDur) ? rule.maxDurationMs : effectiveDur;
      unsigned long hardCap = rule.activatedAt + capDur;
      unsigned long proposed = rule.activeUntil + effectiveDur;
      rule.activeUntil = ((long)(proposed - hardCap) > 0) ? hardCap : proposed;
      return true;
    }
    if (strcmp(rule.spamMode, "QUEUE") == 0) {
      if (rule.pendingQueue < rule.maxQueue) {
        rule.pendingQueue++;
        return true;
      }
    }
    return false;
  }

  if (rule.cooldownMs > 0 && rule.cooldownUntil > 0 && (long)(now - rule.cooldownUntil) < 0) {
    if (strcmp(rule.spamMode, "QUEUE") == 0 && rule.pendingQueue < rule.maxQueue) {
      rule.pendingQueue++;
      return true;
    }
    return false;
  }

  activateRelayRuleAtWithDuration(index, now, overrideDurationMs);
  return true;
}

bool triggerRelaysFromJson(const String& jsonPayload, String& outError, size_t& outTriggered) {
  outTriggered = 0;
  MAKE_STATIC_JSON_DOC(doc, 1024);
  DeserializationError err = deserializeJson(doc, jsonPayload);
  if (err) {
    outError = String("JSON TRIGGER_RELAYS tidak valid: ") + err.c_str();
    return false;
  }

  uint32_t overrideDur = doc["duration_ms"] | 0;
  if (overrideDur > 0 && (overrideDur < MIN_RELAY_DURATION_MS || overrideDur > MAX_RELAY_DURATION_MS)) {
    outError = "duration_ms override harus 0 (default channel) atau 50..300000 ms.";
    return false;
  }
  bool force = doc["force"].isNull() ? false : doc["force"].as<bool>();
  unsigned long now = millis();

  bool triggerAll = false;
  bool matchedFlags[MAX_RELAYS];
  memset(matchedFlags, 0, sizeof(matchedFlags));

  lockRelays();
  bool hasSelector = false;
  if (doc["ids"].is<JsonArray>()) {
    hasSelector = true;
    JsonArray ids = doc["ids"].as<JsonArray>();
    for (JsonVariant item : ids) {
      const char* rawId = item.is<const char*>() ? item.as<const char*>() : "";
      if (rawId == nullptr || rawId[0] == '\0') {
        continue;
      }
      if (strcasecmp(rawId, "ALL") == 0 || strcmp(rawId, "*") == 0) {
        triggerAll = true;
        break;
      }
      for (size_t i = 0; i < relayRuleCount; i++) {
        if (strcmp(relayRules[i].id, rawId) == 0) {
          matchedFlags[i] = true;
        }
      }
    }
  }

  if (!triggerAll && doc["pins"].is<JsonArray>()) {
    hasSelector = true;
    JsonArray pins = doc["pins"].as<JsonArray>();
    for (JsonVariant item : pins) {
      int pinVal = item.is<int>() ? item.as<int>() : -1;
      for (size_t i = 0; i < relayRuleCount; i++) {
        if (relayRules[i].pin == pinVal) {
          matchedFlags[i] = true;
        }
      }
    }
  }

  if (!hasSelector) {
    unlockRelays();
    outError = "Field 'ids' atau 'pins' berupa array wajib ada.";
    return false;
  }

  for (size_t i = 0; i < relayRuleCount; i++) {
    if (triggerAll || matchedFlags[i]) {
      if (triggerSingleRelayRuleAt(i, now, overrideDur, force)) {
        outTriggered++;
      }
    }
  }
  unlockRelays();
  return true;
}

void triggerRelaysForEvent(const String& eventType, uint32_t value) {
  String normalizedEvent = eventType;
  normalizedEvent.toUpperCase();
  if (value < 1) {
    value = 1;
  }

  unsigned long now = millis();

  lockRelays();
  for (size_t i = 0; i < relayRuleCount; i++) {
    RelayRule& rule = relayRules[i];
    if (!rule.enabled || strcmp(rule.eventType, normalizedEvent.c_str()) != 0) {
      continue;
    }

    if (normalizedEvent == "GIFT") {
      if (value < rule.minThreshold) {
        continue;
      }
    } else {
      rule.eventCounter += value;
      if (rule.eventCounter < rule.minThreshold) {
        continue;
      }
      rule.eventCounter = 0;
    }

    if (rule.isActive) {
      if (strcmp(rule.spamMode, "EXTEND") == 0) {
        unsigned long hardCap = rule.activatedAt + rule.maxDurationMs;
        unsigned long proposed = rule.activeUntil + rule.durationMs;
        rule.activeUntil = ((long)(proposed - hardCap) > 0) ? hardCap : proposed;
      } else if (strcmp(rule.spamMode, "QUEUE") == 0) {
        if (rule.pendingQueue < rule.maxQueue) {
          rule.pendingQueue++;
        }
      }
      // Mode IGNORE: abaikan saat relay sedang menyala
      continue;
    }

    if (rule.cooldownMs > 0 && rule.cooldownUntil > 0 && (long)(now - rule.cooldownUntil) < 0) {
      if (strcmp(rule.spamMode, "QUEUE") == 0 && rule.pendingQueue < rule.maxQueue) {
        rule.pendingQueue++;
      }
      continue;
    }

    activateRelayRuleAt(i, now);
  }
  unlockRelays();
}

void updateRelays() {
  unsigned long now = millis();

  lockRelays();
  // 1. Timer test relay non-blocking
  if (relayTestState.active && (long)(now - relayTestState.activeUntil) >= 0) {
    writeRelayPinSafe(relayTestState.pin, relayTestState.activeLow, false);
    relayTestState.active = false;
  }

  // 2. Timer durasi nyala & antrean seluruh relay aktif
  for (size_t i = 0; i < relayRuleCount; i++) {
    RelayRule& rule = relayRules[i];

    if (rule.isActive) {
      if ((long)(now - rule.activeUntil) >= 0) {
        writeRelayPinSafe(rule.pin, rule.activeLow, false);
        rule.isActive = false;
        rule.cooldownUntil = (rule.cooldownMs > 0) ? (now + rule.cooldownMs) : 0;
      }
      continue;
    }

    if (rule.pendingQueue > 0) {
      bool cooldownReady = (
        rule.cooldownMs == 0 ||
        rule.cooldownUntil == 0 ||
        (long)(now - rule.cooldownUntil) >= 0
      );
      if (cooldownReady) {
        rule.pendingQueue--;
        activateRelayRuleAt(i, now);
      }
    }
  }
  unlockRelays();
}
