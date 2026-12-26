// =========================================================
// MODE KOMUNIKASI SMART HYBRID (NVS & RADIO CONTROL)
// =========================================================

const char* commModeToString(uint8_t mode) {
  if (mode == COMM_MODE_WIFI_ONLY) {
    return "WIFI_ONLY";
  }
  if (mode == COMM_MODE_HYBRID_FAILOVER) {
    return "HYBRID_FAILOVER";
  }
  return "USB_DIRECT";
}

bool parseCommModeString(const char* raw, uint8_t& outMode) {
  if (raw == nullptr || raw[0] == '\0') {
    return false;
  }
  if (strcasecmp(raw, "USB_DIRECT") == 0) {
    outMode = COMM_MODE_USB_DIRECT;
    return true;
  }
  if (strcasecmp(raw, "WIFI_ONLY") == 0) {
    outMode = COMM_MODE_WIFI_ONLY;
    return true;
  }
  if (strcasecmp(raw, "HYBRID_FAILOVER") == 0) {
    outMode = COMM_MODE_HYBRID_FAILOVER;
    return true;
  }
  return false;
}

void loadCommMode() {
  Preferences sysPrefs;
  if (!sysPrefs.begin("sys-config", true)) {
    currentCommMode = COMM_MODE_USB_DIRECT;
    return;
  }
  uint8_t saved = sysPrefs.getUChar("comm_mode", COMM_MODE_USB_DIRECT);
  sysPrefs.end();

  if (saved <= COMM_MODE_HYBRID_FAILOVER) {
    currentCommMode = saved;
  } else {
    currentCommMode = COMM_MODE_USB_DIRECT;
  }
}

bool saveCommMode(uint8_t mode) {
  Preferences sysPrefs;
  if (!sysPrefs.begin("sys-config", false)) {
    return false;
  }
  size_t written = sysPrefs.putUChar("comm_mode", mode);
  sysPrefs.end();
  return written > 0;
}

void shutdownWiFiRadio() {
  wifiConnectPending = false;
  stopNetworkServices();
  WiFi.disconnect(true, false);
  WiFi.mode(WIFI_OFF);
}

bool applyCommMode(uint8_t mode, bool persist) {
  currentCommMode = mode;
  if (persist) {
    saveCommMode(mode);
  }

  if (mode == COMM_MODE_USB_DIRECT) {
    shutdownWiFiRadio();
    Serial.println("[MODE] Beralih ke USB_DIRECT (Wi-Fi Radio OFF).");
  } else {
    lastReconnectAttempt = 0;
    wifiConnectPending = false;
    Serial.print("[MODE] Beralih ke ");
    Serial.println(commModeToString(mode));
  }
  return true;
}


// =========================================================
// MEMUAT CREDENTIAL WIFI
// =========================================================

void loadWiFiCredentials() {
  bool opened = preferences.begin("wifi-config", true);

  if (!opened) {
    Serial.println("[Preferences] Gagal membuka penyimpanan.");
    currentSSID = DEFAULT_WIFI_SSID;
    currentPassword = DEFAULT_WIFI_PASSWORD;
    return;
  }

  currentSSID = preferences.getString("ssid", DEFAULT_WIFI_SSID);
  currentPassword = preferences.getString("password", DEFAULT_WIFI_PASSWORD);
  preferences.end();

  Serial.print("[WiFi] SSID tersimpan: ");
  Serial.println(currentSSID);
}


// =========================================================
// MENYIMPAN CREDENTIAL WIFI
// =========================================================

bool saveWiFiCredentials(const String& ssid, const String& password) {
  if (ssid.length() == 0) {
    return false;
  }

  bool opened = preferences.begin("wifi-config", false);
  if (!opened) {
    Serial.println("[Preferences] Gagal membuka penyimpanan.");
    return false;
  }

  size_t ssidWritten = preferences.putString("ssid", ssid);
  preferences.putString("password", password);
  preferences.end();

  return ssidWritten > 0;
}


// =========================================================
// KONEKSI WIFI (DIPAKAI SAAT CHANGE_WIFI / ROLLBACK DI CORE 0)
// =========================================================

bool connectWiFi(
  const String& ssid,
  const String& password,
  unsigned long timeoutMs
) {
  if (ssid.length() == 0) {
    Serial.println("[WiFi] ERROR: SSID kosong.");
    Serial.println("WIFI_ERROR:EMPTY_SSID");
    return false;
  }

  Serial.print("[WiFi] Menghubungkan ke ");
  Serial.println(ssid);

  WiFi.mode(WIFI_STA);
  WiFi.setSleep(false);
  WiFi.setHostname(MDNS_HOSTNAME);
  WiFi.disconnect(false, false);
  vTaskDelay(pdMS_TO_TICKS(150));

  if (password.length() == 0) {
    WiFi.begin(ssid.c_str());
  } else {
    WiFi.begin(ssid.c_str(), password.c_str());
  }

  unsigned long startedAt = millis();
  unsigned long lastProgressAt = 0;

  // Berjalan di Core 0 saja; Core 1 RelayEngineTask tetap berjalan real-time 100% tanpa gangguan!
  while (
    WiFi.status() != WL_CONNECTED &&
    millis() - startedAt < timeoutMs
  ) {
    if (millis() - lastProgressAt >= 500) {
      Serial.print(".");
      lastProgressAt = millis();
    }
    vTaskDelay(pdMS_TO_TICKS(20));
  }

  Serial.println();

  if (WiFi.status() == WL_CONNECTED) {
    wifiConnectPending = false;
    Serial.println("[WiFi] Terhubung!");
    Serial.print("[WiFi] IP: ");
    Serial.println(WiFi.localIP());
    Serial.print("WIFI_CONNECTED:");
    Serial.println(WiFi.localIP());

    lastReconnectAttempt = millis();
    return true;
  }

  Serial.print("[WiFi] Gagal terhubung. Status: ");
  Serial.println(WiFi.status());
  Serial.println("WIFI_ERROR:CONNECTION_FAILED");

  lastReconnectAttempt = millis();
  return false;
}


// =========================================================
// MENJAGA KONEKSI WIFI (STATE MACHINE 100% NON-BLOCKING!)
// =========================================================

void maintainWiFi() {
  if (wifiChangeInProgress || currentCommMode == COMM_MODE_USB_DIRECT) {
    return;
  }

  if (WiFi.status() == WL_CONNECTED) {
    if (wifiConnectPending) {
      wifiConnectPending = false;
      Serial.print("WIFI_CONNECTED:");
      Serial.println(WiFi.localIP());
    }
    return;
  }

  if (networkServicesStarted) {
    stopNetworkServices();
  } else {
    if (client) {
      client.stop();
    }
    clientAuthenticated = false;
  }

  if (currentSSID.length() == 0 || currentSSID == "YOUR_WIFI_SSID") {
    return;
  }

  unsigned long now = millis();

  // Jika sedang dalam percobaan koneksi non-blocking, cukup pantau timeout tanpa menahan CPU
  if (wifiConnectPending) {
    if (now - wifiConnectStartedAt >= WIFI_CONNECT_TIMEOUT_MS) {
      wifiConnectPending = false;
      lastReconnectAttempt = now;
      Serial.println("[WiFi] Percobaan reconnect timeout; menjadwalkan ulang non-blocking.");
    }
    return;
  }

  if (lastReconnectAttempt != 0 && (now - lastReconnectAttempt < WIFI_RECONNECT_INTERVAL_MS)) {
    return;
  }

  // Mulai reconnect asinkron tanpa blocking (handleSerialCommand tetap responsif < 2 ms!)
  lastReconnectAttempt = now;
  wifiConnectStartedAt = now;
  wifiConnectPending = true;

  Serial.print("[WiFi] Menghubungkan (non-blocking) ke ");
  Serial.println(currentSSID);

  WiFi.mode(WIFI_STA);
  WiFi.setSleep(false);
  WiFi.setHostname(MDNS_HOSTNAME);
  if (currentPassword.length() == 0) {
    WiFi.begin(currentSSID.c_str());
  } else {
    WiFi.begin(currentSSID.c_str(), currentPassword.c_str());
  }
}
