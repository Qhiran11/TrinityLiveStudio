// =========================================================
// PEMBANTU PARSING NILAI EVENT TIKTOK
// =========================================================

uint32_t extractNumericValueFromLine(const String& line, const char* marker) {
  int idx = line.indexOf(marker);
  if (idx < 0) {
    return 1;
  }
  String tail = line.substring(idx + strlen(marker));
  tail.trim();
  long parsed = tail.toInt();
  return (parsed > 0) ? (uint32_t)parsed : 1;
}

void processTcpLine(const String& line);


// =========================================================
// TCP COMMAND (100% NON-BLOCKING — ZERO readStringUntil)
// =========================================================

void processCommands() {
  if (!client || !client.connected()) {
    tcpLineLen = 0;
    return;
  }

  if (!clientAuthenticated) {
    if (millis() - clientConnectedAt > AUTH_TIMEOUT_MS) {
      Serial.println("[AUTH] Timeout autentikasi.");
      client.stop();
      tcpLineLen = 0;
      return;
    }
  }

  // Baca seluruh byte yang tersedia tanpa pernah memblokir Core 0!
  while (client.available() > 0) {
    int raw = client.read();
    if (raw < 0) {
      break;
    }
    char c = (char)raw;
    if (c == '\r') {
      continue;
    }
    if (c == '\n') {
      tcpLineBuf[tcpLineLen] = '\0';
      String line(tcpLineBuf);
      tcpLineLen = 0;
      line.trim();
      if (line.length() == 0) {
        continue;
      }
      if (!clientAuthenticated) {
        authenticateClient(line);
        if (!clientAuthenticated) {
          return;
        }
      } else {
        processTcpLine(line);
      }
      continue;
    }

    if (tcpLineLen < MAX_TCP_COMMAND_LENGTH) {
      tcpLineBuf[tcpLineLen++] = c;
    } else {
      tcpLineLen = 0;
      if (!clientAuthenticated) {
        sendAuthResult(false, "Perintah autentikasi terlalu panjang");
        client.stop();
        return;
      }
      client.println("{\"type\":\"ERROR\",\"message\":\"COMMAND_TOO_LONG\"}");
    }
  }
}

void processTcpLine(const String& line) {
  // Heartbeat / Keepalive check (jangan spam serial untuk PING)
  if (line == "PING" || line.indexOf("\"type\":\"PING\"") >= 0) {
    sendTcpPong();
    return;
  }

  if (line == "STATUS" || line.indexOf("\"type\":\"STATUS\"") >= 0) {
    sendTcpStatus();
    return;
  }

  // =====================================================
  // PENGATURAN MODE KOMUNIKASI SMART HYBRID v3.0
  // =====================================================

  if (line.startsWith("SET_COMM_MODE:")) {
    String jsonPayload = line.substring(String("SET_COMM_MODE:").length());
    MAKE_STATIC_JSON_DOC(doc, 256);
    MAKE_STATIC_JSON_DOC(resp, 320);
    resp["type"] = "COMM_MODE_RESULT";
    if (deserializeJson(doc, jsonPayload)) {
      resp["success"] = false;
      resp["message"] = "JSON SET_COMM_MODE tidak valid.";
      serializeJson(resp, client);
      client.println();
      return;
    }
    uint8_t targetMode = COMM_MODE_USB_DIRECT;
    if (!parseCommModeString(doc["mode"] | "", targetMode)) {
      resp["success"] = false;
      resp["message"] = "Mode komunikasi tidak dikenal.";
      serializeJson(resp, client);
      client.println();
      return;
    }
    // Kirim balasan terlebih dahulu sebelum potensi mematikan radio Wi-Fi pada USB_DIRECT
    resp["success"] = true;
    resp["mode"] = commModeToString(targetMode);
    resp["message"] = "Mode komunikasi diperbarui.";
    serializeJson(resp, client);
    client.println();
    client.flush();
    applyCommMode(targetMode, true);
    return;
  }

  // =====================================================
  // MANAJEMEN RELAY VIA TCP WI-FI
  // =====================================================

  if (line.startsWith("SET_RELAYS:")) {
    String jsonPayload = line.substring(String("SET_RELAYS:").length());
    String errMsg;
    size_t count = 0;
    bool ok = applyRelaysConfigJson(jsonPayload, errMsg, count);

    MAKE_STATIC_JSON_DOC(resp, 384);
    resp["type"] = "SET_RELAYS_RESULT";
    resp["success"] = ok;
    resp["count"] = count;
    resp["message"] = ok ? "Konfigurasi relay disimpan ke ESP32." : errMsg;
    serializeJson(resp, client);
    client.println();
    return;
  }

  if (line == "GET_RELAYS" || line.indexOf("\"type\":\"GET_RELAYS\"") >= 0) {
    MAKE_DYNAMIC_JSON_DOC(resp, 8192);
    resp["type"] = "RELAYS_CONFIG";
    MAKE_DYNAMIC_JSON_DOC(cfgDoc, 8192);
    deserializeJson(cfgDoc, serializeRelaysConfigJson());
    resp["relays"] = cfgDoc["relays"];
    serializeJson(resp, client);
    client.println();
    return;
  }

  if (line == "STOP_ALL_RELAYS" || line.indexOf("\"type\":\"STOP_ALL_RELAYS\"") >= 0) {
    turnOffAllConfiguredRelays();
    MAKE_STATIC_JSON_DOC(resp, 256);
    resp["type"] = "STOP_ALL_RESULT";
    resp["success"] = true;
    resp["message"] = "Seluruh relay/aktuator berhasil dimatikan.";
    serializeJson(resp, client);
    client.println();
    return;
  }

  if (line.startsWith("TRIGGER_RELAYS:")) {
    String jsonPayload = line.substring(String("TRIGGER_RELAYS:").length());
    String errMsg;
    size_t triggered = 0;
    bool ok = triggerRelaysFromJson(jsonPayload, errMsg, triggered);

    MAKE_STATIC_JSON_DOC(resp, 384);
    resp["type"] = "TRIGGER_RELAYS_RESULT";
    resp["success"] = ok;
    resp["triggered"] = triggered;
    String okMsg = String(triggered) + " relay/aktuator diaktifkan.";
    resp["message"] = ok ? okMsg : errMsg;
    serializeJson(resp, client);
    client.println();
    return;
  }

  if (line.startsWith("{") && line.indexOf("\"type\":\"TRIGGER_RELAYS\"") >= 0) {
    String errMsg;
    size_t triggered = 0;
    bool ok = triggerRelaysFromJson(line, errMsg, triggered);
    bool wantAck = (line.indexOf("\"ack\":true") >= 0);
    if (wantAck) {
      MAKE_STATIC_JSON_DOC(resp, 384);
      resp["type"] = "TRIGGER_RELAYS_RESULT";
      resp["success"] = ok;
      resp["triggered"] = triggered;
      String okMsg = String(triggered) + " relay/aktuator diaktifkan.";
      resp["message"] = ok ? okMsg : errMsg;
      serializeJson(resp, client);
      client.println();
    }
    return;
  }

  if (line.startsWith("TEST_RELAY:")) {
    String jsonPayload = line.substring(String("TEST_RELAY:").length());
    String errMsg;
    int testedPin = -1;
    uint32_t testedDur = 0;
    bool ok = startTestRelayFromJson(jsonPayload, errMsg, testedPin, testedDur);

    MAKE_STATIC_JSON_DOC(resp, 384);
    resp["type"] = "TEST_RELAY_RESULT";
    resp["success"] = ok;
    resp["pin"] = testedPin;
    resp["duration_ms"] = testedDur;
    resp["message"] = ok ? "Test relay diaktifkan." : errMsg;
    serializeJson(resp, client);
    client.println();
    return;
  }

  // Format event terstruktur JSON (v2/v3): {"type":"EVENT","event":"GIFT","value":5}
  if (line.startsWith("{") && line.indexOf("\"type\":\"EVENT\"") >= 0) {
    MAKE_STATIC_JSON_DOC(evDoc, 512);
    if (!deserializeJson(evDoc, line)) {
      String evType = String(evDoc["event"] | "");
      evType.toUpperCase();
      uint32_t evVal = evDoc["value"] | 1;
      enqueueRelayEvent(evType.c_str(), evVal);
      return;
    }
  }

  Serial.print("[TCP] Perintah: ");
  Serial.println(line);

  // =====================================================
  // HANDLER EVENT TIKTOK LIVE (FORMAT TEKS KOMPATIBEL v1/v2)
  // =====================================================

  if (line.startsWith("LIVE_TERDETEKSI :")) {
    Serial.println("[TIKTOK] Siaran LIVE terhubung.");
    return;
  }

  if (line.startsWith("LIKE :")) {
    uint32_t likeVal = extractNumericValueFromLine(line, "jumlah:");
    enqueueRelayEvent("LIKE", likeVal);
    return;
  }

  if (line.startsWith("GIFT :")) {
    uint32_t giftVal = extractNumericValueFromLine(line, "jumlah:");
    enqueueRelayEvent("GIFT", giftVal);
    return;
  }

  if (line.startsWith("FOLLOW :")) {
    enqueueRelayEvent("FOLLOW", 1);
    return;
  }

  if (line.startsWith("SHARE :")) {
    enqueueRelayEvent("SHARE", 1);
    return;
  }

  if (line.startsWith("COMMENT :")) {
    enqueueRelayEvent("COMMENT", 1);
    Serial.println("[TIKTOK] Komentar diterima.");
    return;
  }

  client.println("{\"type\":\"ERROR\",\"message\":\"UNKNOWN_COMMAND\"}");
}


// =========================================================
// HEARTBEAT PONG TCP
// =========================================================

void sendTcpPong() {
  if (!client || !client.connected()) {
    return;
  }

  MAKE_STATIC_JSON_DOC(response, 384);

  response["type"] = "PONG";
  response["device_id"] = DEVICE_ID;
  response["firmware"] = FIRMWARE_VERSION;
  response["comm_mode"] = commModeToString(currentCommMode);
  response["ip"] = WiFi.localIP().toString();
  response["ssid"] = WiFi.SSID();
  response["rssi"] = WiFi.RSSI();
  response["free_heap"] = ESP.getFreeHeap();
  response["relay_count"] = getRelayCount();

  serializeJson(response, client);
  client.println();
}


// =========================================================
// STATUS TCP
// =========================================================

void sendTcpStatus() {
  if (!client || !client.connected()) {
    return;
  }

  MAKE_STATIC_JSON_DOC(response, 512);

  response["type"] = "STATUS";
  response["connected"] = true;
  response["authenticated"] = clientAuthenticated;
  response["firmware"] = FIRMWARE_VERSION;
  response["comm_mode"] = commModeToString(currentCommMode);

  response["device_id"] = DEVICE_ID;
  response["hostname"] = MDNS_HOSTNAME;
  response["ip"] = WiFi.localIP().toString();
  response["mac"] = WiFi.macAddress();
  response["ssid"] = WiFi.SSID();
  response["rssi"] = WiFi.RSSI();
  response["free_heap"] = ESP.getFreeHeap();
  response["relay_count"] = getRelayCount();

  serializeJson(response, client);
  client.println();
}


// =========================================================
// MEMBACA SERIAL (BUFFER STATIS NON-BLOCKING)
// =========================================================

void handleSerialCommand() {
  while (Serial.available() > 0) {
    char receivedChar = (char)Serial.read();

    if (receivedChar == '\r') {
      continue;
    }

    if (receivedChar == '\n') {
      serialLineBuf[serialLineLen] = '\0';
      String command(serialLineBuf);
      serialLineLen = 0;
      command.trim();

      if (command.length() > 0) {
        processSerialCommand(command);
      }
      continue;
    }

    if (serialLineLen < MAX_SERIAL_COMMAND_LENGTH) {
      serialLineBuf[serialLineLen++] = receivedChar;
    } else {
      serialLineLen = 0;
      Serial.println("COMMAND_ERROR:TOO_LONG");
    }
  }
}


// =========================================================
// MEMPROSES SERIAL COMMAND (v2.0 + SMART HYBRID LIVE v3.0)
// =========================================================

void processSerialCommand(const String& command) {
  // Jalur panas Smart Hybrid v3.0: Event TikTok LIVE & Kombo via USB Direct (< 2 ms)
  if (command.startsWith("{") && command.indexOf("\"type\":\"EVENT\"") >= 0) {
    MAKE_STATIC_JSON_DOC(evDoc, 512);
    if (!deserializeJson(evDoc, command)) {
      String evType = String(evDoc["event"] | "");
      evType.toUpperCase();
      uint32_t evVal = evDoc["value"] | 1;
      enqueueRelayEvent(evType.c_str(), evVal);
      return;
    }
  }

  if (command.startsWith("{") && command.indexOf("\"type\":\"TRIGGER_RELAYS\"") >= 0) {
    String errMsg;
    size_t triggered = 0;
    bool ok = triggerRelaysFromJson(command, errMsg, triggered);
    bool wantAck = (command.indexOf("\"ack\":true") >= 0);
    if (wantAck) {
      MAKE_STATIC_JSON_DOC(resp, 384);
      if (ok) {
        resp["triggered"] = triggered;
        Serial.print("TRIGGER_RELAYS_OK:");
      } else {
        resp["message"] = errMsg;
        Serial.print("TRIGGER_RELAYS_ERROR:");
      }
      serializeJson(resp, Serial);
      Serial.println();
    }
    return;
  }

  if (command.startsWith("SET_COMM_MODE:")) {
    String jsonPayload = command.substring(String("SET_COMM_MODE:").length());
    MAKE_STATIC_JSON_DOC(doc, 256);
    MAKE_STATIC_JSON_DOC(resp, 320);
    if (deserializeJson(doc, jsonPayload)) {
      resp["message"] = "JSON SET_COMM_MODE tidak valid.";
      Serial.print("COMM_MODE_ERROR:");
      serializeJson(resp, Serial);
      Serial.println();
      return;
    }
    uint8_t targetMode = COMM_MODE_USB_DIRECT;
    if (!parseCommModeString(doc["mode"] | "", targetMode)) {
      resp["message"] = "Mode harus USB_DIRECT, WIFI_ONLY, atau HYBRID_FAILOVER.";
      Serial.print("COMM_MODE_ERROR:");
      serializeJson(resp, Serial);
      Serial.println();
      return;
    }
    applyCommMode(targetMode, true);
    resp["mode"] = commModeToString(currentCommMode);
    resp["wifi_off"] = (currentCommMode == COMM_MODE_USB_DIRECT);
    Serial.print("COMM_MODE_OK:");
    serializeJson(resp, Serial);
    Serial.println();
    return;
  }

  if (command == "GET_COMM_MODE") {
    MAKE_STATIC_JSON_DOC(resp, 256);
    resp["mode"] = commModeToString(currentCommMode);
    resp["wifi_off"] = (currentCommMode == COMM_MODE_USB_DIRECT);
    Serial.print("COMM_MODE_OK:");
    serializeJson(resp, Serial);
    Serial.println();
    return;
  }

  /*
   * Jangan tampilkan payload CHANGE_WIFI karena payload mengandung password.
   */
  if (command.startsWith("CHANGE_WIFI:")) {
    Serial.println("[Serial] RX: CHANGE_WIFI:[HIDDEN]");
    String jsonPayload = command.substring(String("CHANGE_WIFI:").length());

    MAKE_STATIC_JSON_DOC(document, 384);
    DeserializationError error = deserializeJson(document, jsonPayload);

    if (error) {
      Serial.print("COMMAND_ERROR:INVALID_JSON:");
      Serial.println(error.c_str());
      return;
    }

    const char* ssid = document["ssid"] | "";
    const char* password = document["password"] | "";
    changeWiFi(String(ssid), String(password));
    return;
  }

  if (command.startsWith("SET_RELAYS:")) {
    Serial.println("[Serial] RX: SET_RELAYS:[JSON]");
    String jsonPayload = command.substring(String("SET_RELAYS:").length());
    String errMsg;
    size_t count = 0;
    bool ok = applyRelaysConfigJson(jsonPayload, errMsg, count);

    MAKE_STATIC_JSON_DOC(resp, 384);
    if (ok) {
      resp["count"] = count;
      resp["saved"] = true;
      Serial.print("SET_RELAYS_OK:");
    } else {
      resp["message"] = errMsg;
      Serial.print("SET_RELAYS_ERROR:");
    }
    serializeJson(resp, Serial);
    Serial.println();
    return;
  }

  if (command == "GET_RELAYS") {
    Serial.print("RELAYS_CONFIG:");
    Serial.println(serializeRelaysConfigJson());
    return;
  }

  if (command == "STOP_ALL_RELAYS") {
    turnOffAllConfiguredRelays();
    Serial.println("STOP_ALL_OK:{\"stopped\":true}");
    return;
  }

  if (command.startsWith("TRIGGER_RELAYS:")) {
    String jsonPayload = command.substring(String("TRIGGER_RELAYS:").length());
    String errMsg;
    size_t triggered = 0;
    bool ok = triggerRelaysFromJson(jsonPayload, errMsg, triggered);

    MAKE_STATIC_JSON_DOC(resp, 384);
    if (ok) {
      resp["triggered"] = triggered;
      Serial.print("TRIGGER_RELAYS_OK:");
    } else {
      resp["message"] = errMsg;
      Serial.print("TRIGGER_RELAYS_ERROR:");
    }
    serializeJson(resp, Serial);
    Serial.println();
    return;
  }

  if (command.startsWith("TEST_RELAY:")) {
    String jsonPayload = command.substring(String("TEST_RELAY:").length());
    String errMsg;
    int testedPin = -1;
    uint32_t testedDur = 0;
    bool ok = startTestRelayFromJson(jsonPayload, errMsg, testedPin, testedDur);

    MAKE_STATIC_JSON_DOC(resp, 384);
    if (ok) {
      resp["pin"] = testedPin;
      resp["duration_ms"] = testedDur;
      Serial.print("TEST_RELAY_OK:");
    } else {
      resp["message"] = errMsg;
      Serial.print("TEST_RELAY_ERROR:");
    }
    serializeJson(resp, Serial);
    Serial.println();
    return;
  }

  // Heartbeat cepat via USB (tanpa spam log)
  if (command == "PING") {
    Serial.println("PONG");
    return;
  }

  if (command == "PING_JSON" || (command.startsWith("{") && command.indexOf("\"type\":\"PING\"") >= 0)) {
    MAKE_STATIC_JSON_DOC(resp, 320);
    resp["firmware"] = FIRMWARE_VERSION;
    resp["comm_mode"] = commModeToString(currentCommMode);
    resp["chip"] = ESP.getChipModel();
    resp["free_heap"] = ESP.getFreeHeap();
    resp["relay_count"] = getRelayCount();
    Serial.print("PONG:");
    serializeJson(resp, Serial);
    Serial.println();
    return;
  }

  Serial.print("[Serial] RX: ");
  Serial.println(command);

  if (command == "GET_INFO") {
    sendDeviceInfo();
    return;
  }

  if (command == "SCAN_WIFI") {
    sendWiFiScanResult();
    return;
  }

  if (command == "RESTART") {
    turnOffAllConfiguredRelays();
    Serial.println("RESTARTING");
    Serial.flush();
    vTaskDelay(pdMS_TO_TICKS(300));
    ESP.restart();
    return;
  }

  Serial.println("COMMAND_ERROR:UNKNOWN_COMMAND");
}
