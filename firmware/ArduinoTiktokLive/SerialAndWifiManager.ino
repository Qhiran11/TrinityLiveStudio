// =========================================================
// MENGGANTI WIFI
// =========================================================

bool changeWiFi(const String& newSSID, const String& newPassword) {
  if (wifiChangeInProgress) {
    Serial.println("WIFI_ERROR:CHANGE_IN_PROGRESS");
    return false;
  }

  if (newSSID.length() == 0) {
    Serial.println("WIFI_ERROR:EMPTY_SSID");
    return false;
  }

  if (newSSID.length() > 32) {
    Serial.println("WIFI_ERROR:SSID_TOO_LONG");
    return false;
  }

  if (newPassword.length() > 64) {
    Serial.println("WIFI_ERROR:PASSWORD_TOO_LONG");
    return false;
  }

  if (newPassword.length() > 0 && newPassword.length() < 8) {
    Serial.println("WIFI_ERROR:PASSWORD_TOO_SHORT");
    return false;
  }

  wifiChangeInProgress = true;
  wifiConnectPending = false;

  Serial.println("[WiFi] Menerapkan konfigurasi baru...");

  String oldSSID = currentSSID;
  String oldPassword = currentPassword;

  stopNetworkServices();
  WiFi.disconnect(false, false);
  vTaskDelay(pdMS_TO_TICKS(250));

  bool connected = connectWiFi(newSSID, newPassword);

  if (connected) {
    currentSSID = newSSID;
    currentPassword = newPassword;

    bool saved = saveWiFiCredentials(currentSSID, currentPassword);
    if (saved) {
      Serial.println("[WiFi] Konfigurasi berhasil disimpan ke Preferences.");
    } else {
      Serial.println("[WiFi] WARNING: Gagal menyimpan konfigurasi.");
    }

    if (currentCommMode == COMM_MODE_USB_DIRECT) {
      // Pengguna mengatur Wi-Fi dari USB: tetap kembalikan radio OFF bila mode USB_DIRECT
      shutdownWiFiRadio();
    } else {
      startNetworkServices();
    }

    Serial.println("CHANGE_WIFI_OK");
    sendDeviceInfo();

    wifiChangeInProgress = false;
    return true;
  }

  Serial.println("CHANGE_WIFI_FAILED:CONNECTION_FAILED");

  // Rollback ke WiFi sebelumnya agar perangkat tetap dapat diakses.
  if (currentCommMode != COMM_MODE_USB_DIRECT && oldSSID.length() > 0 && oldSSID != newSSID) {
    Serial.print("[WiFi] Mengembalikan koneksi ke WiFi sebelumnya: ");
    Serial.println(oldSSID);

    if (connectWiFi(oldSSID, oldPassword)) {
      startNetworkServices();
    }
  } else if (currentCommMode == COMM_MODE_USB_DIRECT) {
    shutdownWiFiRadio();
  }

  sendDeviceInfo();
  wifiChangeInProgress = false;
  return false;
}


// =========================================================
// INFORMASI ESP32
// =========================================================

void sendDeviceInfo() {
  MAKE_STATIC_JSON_DOC(document, 640);

  document["type"] = "device_info";
  document["device_id"] = DEVICE_ID;
  document["firmware"] = FIRMWARE_VERSION;
  document["comm_mode"] = commModeToString(currentCommMode);
  document["wifi_radio_enabled"] = (currentCommMode != COMM_MODE_USB_DIRECT);
  document["hostname"] = MDNS_HOSTNAME;

  document["chip"] = ESP.getChipModel();
  document["revision"] = ESP.getChipRevision();
  document["cpu_mhz"] = ESP.getCpuFreqMHz();
  document["free_heap"] = ESP.getFreeHeap();

  bool connected = (currentCommMode != COMM_MODE_USB_DIRECT && WiFi.status() == WL_CONNECTED);

  document["wifi_connected"] = connected;
  document["client_connected"] = (client && client.connected() && clientAuthenticated);

  if (connected) {
    document["ssid"] = WiFi.SSID();
    document["ip"] = WiFi.localIP().toString();
    document["rssi"] = WiFi.RSSI();
  } else {
    document["ssid"] = currentSSID;
    document["ip"] = "";
    document["rssi"] = 0;
  }

  document["mac"] = WiFi.macAddress();
  document["tcp_port"] = TCP_PORT;
  document["announce_port"] = ANNOUNCE_PORT;
  document["relay_count"] = getRelayCount();

  Serial.print("DEVICE_INFO:");
  serializeJson(document, Serial);
  Serial.println();
}


// =========================================================
// SCAN JARINGAN WIFI SEKITAR
// =========================================================

void sendWiFiScanResult() {
  Serial.println("[WiFi] Memindai jaringan WiFi sekitar...");

  bool wasOff = (currentCommMode == COMM_MODE_USB_DIRECT);
  if (wasOff) {
    WiFi.mode(WIFI_STA);
    vTaskDelay(pdMS_TO_TICKS(100));
  }

  int found = WiFi.scanNetworks();
  MAKE_STATIC_JSON_DOC(document, 1024);
  JsonArray networks = document.to<JsonArray>();

  if (found > 0) {
    int limit = (found > 12) ? 12 : found;

    for (int i = 0; i < limit; i++) {
      String ssid = WiFi.SSID(i);
      if (ssid.length() == 0) {
        continue;
      }

      JsonObject item = JSON_ADD_OBJECT(networks);
      item["ssid"] = ssid;
      item["rssi"] = WiFi.RSSI(i);
      item["open"] = (WiFi.encryptionType(i) == WIFI_AUTH_OPEN);
    }
  }

  WiFi.scanDelete();

  if (wasOff) {
    shutdownWiFiRadio();
  }

  Serial.print("WIFI_SCAN:");
  serializeJson(document, Serial);
  Serial.println();
}
