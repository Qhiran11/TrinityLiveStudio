#include <WiFi.h>
#include <WiFiUdp.h>
#include <ESPmDNS.h>
#include <Preferences.h>
#include <ArduinoJson.h>
#include <freertos/FreeRTOS.h>
#include <freertos/task.h>
#include <freertos/queue.h>
#include <freertos/semphr.h>
#include <esp_task_wdt.h>

// Kompatibilitas ArduinoJson v6 & v7 tanpa warning deprecated
#if ARDUINOJSON_VERSION_MAJOR >= 7
  #define MAKE_STATIC_JSON_DOC(name, capacity)  JsonDocument name
  #define MAKE_DYNAMIC_JSON_DOC(name, capacity) JsonDocument name
  #define JSON_ADD_ARRAY(doc, key)              (doc)[(key)].to<JsonArray>()
  #define JSON_ADD_OBJECT(arr)                  (arr).add<JsonObject>()
#else
  #define MAKE_STATIC_JSON_DOC(name, capacity)  StaticJsonDocument<(capacity)> name
  #define MAKE_DYNAMIC_JSON_DOC(name, capacity) DynamicJsonDocument name((capacity))
  #define JSON_ADD_ARRAY(doc, key)              (doc).createNestedArray((key))
  #define JSON_ADD_OBJECT(arr)                  (arr).createNestedObject()
#endif


// =========================================================
// KONFIGURASI WIFI DEFAULT
// =========================================================

// Digunakan jika belum ada credential tersimpan di Preferences.
// Ubah nilai ini atau konfigurasi melalui halaman "Change WiFi" pada aplikasi desktop.
#define DEFAULT_WIFI_SSID     "YOUR_WIFI_SSID"
#define DEFAULT_WIFI_PASSWORD "YOUR_WIFI_PASSWORD"


// =========================================================
// IDENTITAS, VERSI & MODE KOMUNIKASI SMART HYBRID v3.0
// =========================================================

const char* FIRMWARE_VERSION = "3.0.0";
const char* DEVICE_ID = "QHIRAN_TIKTOK_ESP32_01";
const char* MDNS_HOSTNAME = "qhiran-tiktok-esp32";
const char* AUTH_KEY = "QHIRAN_TIKTOK_LOCAL_2026";

// Mode komunikasi Smart Hybrid (ADR-005):
// 0 = USB_DIRECT (Default — Radio Wi-Fi OFF, hemat ~200mA, latensi < 2ms)
// 1 = WIFI_ONLY  (Nirkabel Wi-Fi TCP pada Core 0; USB tetap bisa konfigurasi)
// 2 = HYBRID_FAILOVER (USB utama + Wi-Fi TCP cadangan otomatis)
const uint8_t COMM_MODE_USB_DIRECT = 0;
const uint8_t COMM_MODE_WIFI_ONLY = 1;
const uint8_t COMM_MODE_HYBRID_FAILOVER = 2;


// =========================================================
// PORT KOMUNIKASI
// =========================================================

const uint16_t ANNOUNCE_PORT = 4210;
const uint16_t TCP_PORT = 4212;


// =========================================================
// INTERVAL, TIMEOUT & BUFFER STATIS (ZERO HEAP CHURN)
// =========================================================

const unsigned long ANNOUNCE_INTERVAL_MS = 500;
const unsigned long AUTH_TIMEOUT_MS = 3000;

const unsigned long WIFI_CONNECT_TIMEOUT_MS = 15000;
const unsigned long WIFI_RECONNECT_INTERVAL_MS = 5000;

const size_t MAX_SERIAL_COMMAND_LENGTH = 8192;
const size_t MAX_TCP_COMMAND_LENGTH = 8192;


// =========================================================
// OBJEK GLOBAL & FREERTOS PRIMITIVES
// =========================================================

Preferences preferences;

WiFiUDP announceUdp;
WiFiServer server(TCP_PORT);
WiFiClient client;

SemaphoreHandle_t relayMutex = nullptr;
QueueHandle_t relayActionQueue = nullptr;
TaskHandle_t relayTaskHandle = nullptr;
TaskHandle_t commTaskHandle = nullptr;


// =========================================================
// STATUS GLOBAL
// =========================================================

String currentSSID;
String currentPassword;

char serialLineBuf[MAX_SERIAL_COMMAND_LENGTH + 1];
size_t serialLineLen = 0;

char tcpLineBuf[MAX_TCP_COMMAND_LENGTH + 1];
size_t tcpLineLen = 0;

volatile uint8_t currentCommMode = COMM_MODE_USB_DIRECT;

unsigned long lastAnnounceTime = 0;
unsigned long lastReconnectAttempt = 0;
unsigned long wifiConnectStartedAt = 0;
unsigned long clientConnectedAt = 0;

bool wifiConnectPending = false;
bool clientAuthenticated = false;
bool networkServicesStarted = false;
bool wifiChangeInProgress = false;


// =========================================================
// DEKLARASI FUNGSI
// =========================================================

// Mode komunikasi Smart Hybrid (ADR-005)
const char* commModeToString(uint8_t mode);
bool parseCommModeString(const char* raw, uint8_t& outMode);
void loadCommMode();
bool saveCommMode(uint8_t mode);
bool applyCommMode(uint8_t mode, bool persist);
void shutdownWiFiRadio();

// Manajemen Relay / Aktuator Dinamis (Core 1 Deterministic FreeRTOS)
void initRelayManager();
void updateRelays();
void drainRelayActionQueue();
bool enqueueRelayEvent(const char* eventType, uint32_t value);
bool enqueueStopAllRelays();
bool isSafeOutputPin(int pin);
bool isPinUsedByRelay(int pin);
bool applyRelaysConfigJson(const String& jsonPayload, String& outError, size_t& outCount);
String serializeRelaysConfigJson();
bool startTestRelayFromJson(const String& jsonPayload, String& outError, int& outPin, uint32_t& outDurationMs);
bool triggerRelaysFromJson(const String& jsonPayload, String& outError, size_t& outTriggered);
void turnOffAllConfiguredRelays();
void triggerRelaysForEvent(const String& eventType, uint32_t value = 1);
size_t getRelayCount();

// Credential & Koneksi WiFi (Core 0 Non-Blocking)
void loadWiFiCredentials();
bool saveWiFiCredentials(const String& ssid, const String& password);
bool connectWiFi(
  const String& ssid,
  const String& password,
  unsigned long timeoutMs = WIFI_CONNECT_TIMEOUT_MS
);
bool changeWiFi(const String& newSSID, const String& newPassword);
void maintainWiFi();

// Service jaringan
void startNetworkServices();
void stopNetworkServices();
void startMDNS();

// UDP & TCP
void sendAnnouncement();
void acceptClient();
void processCommands();
bool authenticateClient(const String& line);
void sendAuthResult(bool success, const char* message);
void sendTcpStatus();
void sendTcpPong();

// Serial
void handleSerialCommand();
void processSerialCommand(const String& command);
void sendDeviceInfo();
void sendWiFiScanResult();


// =========================================================
// FREERTOS DUAL-CORE TASKS (ADR-005)
// =========================================================

// Core 1: Deterministik Real-Time Relay Engine (tidak pernah diblokir Wi-Fi/Serial)
void relayEngineTask(void* parameter) {
  (void)parameter;
  esp_task_wdt_add(nullptr);

  for (;;) {
    drainRelayActionQueue();
    updateRelays();
    esp_task_wdt_reset();
    vTaskDelay(pdMS_TO_TICKS(2));
  }
}

// Core 0: Protokol USB Serial (selalu aktif) + Wi-Fi TCP on-demand
void commProtocolTask(void* parameter) {
  (void)parameter;

  for (;;) {
    // 1. Jalur USB Serial selalu responsif (< 2 ms), bahkan saat Wi-Fi OFF
    handleSerialCommand();

    // 2. Jalur Wi-Fi/UDP/TCP HANYA berjalan jika mode != USB_DIRECT
    if (currentCommMode != COMM_MODE_USB_DIRECT) {
      maintainWiFi();

      if (WiFi.status() == WL_CONNECTED) {
        if (!networkServicesStarted) {
          startNetworkServices();
        }
        acceptClient();
        processCommands();
        sendAnnouncement();
      }
    }

    vTaskDelay(pdMS_TO_TICKS(2));
  }
}


// =========================================================
// SETUP
// =========================================================

void setup() {
  Serial.begin(115200);
  Serial.setRxBufferSize(4096);
  delay(200);

  // Sinkronisasi FreeRTOS antar Core 0 & Core 1
  relayMutex = xSemaphoreCreateRecursiveMutex();

  // Muat & inisialisasi seluruh pin relay tersimpan ke kondisi OFF aman terlebih dahulu
  initRelayManager();

  // Muat mode komunikasi (default: USB_DIRECT) dan kredensial Wi-Fi
  loadCommMode();
  loadWiFiCredentials();

  Serial.println();
  Serial.println("========================================");
  Serial.print("[SYSTEM] Trinity / QHIRAN ESP32 (Firmware v");
  Serial.print(FIRMWARE_VERSION);
  Serial.println(" — Smart Hybrid FreeRTOS)");
  Serial.print("[SYSTEM] Comm Mode: ");
  Serial.println(commModeToString(currentCommMode));
  Serial.println("========================================");

  if (currentCommMode == COMM_MODE_USB_DIRECT) {
    shutdownWiFiRadio();
    Serial.println("[SYSTEM] Mode USB_DIRECT aktif: Radio Wi-Fi dimatikan (hemat daya & bebas EMI).");
  } else {
    Serial.println("[SYSTEM] Memulai koneksi Wi-Fi non-blocking pada Core 0...");
    maintainWiFi();
  }

  // Luncurkan Dual-Core FreeRTOS Tasks
  xTaskCreatePinnedToCore(
    relayEngineTask,
    "RelayEngineCore1",
    4096,
    nullptr,
    3,
    &relayTaskHandle,
    1
  );

  xTaskCreatePinnedToCore(
    commProtocolTask,
    "CommProtoCore0",
    8192,
    nullptr,
    2,
    &commTaskHandle,
    0
  );

  Serial.println("[READY] ESP32 FreeRTOS Dual-Core siap.");
}


// =========================================================
// LOOP (IDLE — SELURUH KERJA BERJALAN DI FREERTOS DUAL-CORE)
// =========================================================

void loop() {
  vTaskDelay(pdMS_TO_TICKS(100));
}
