// =========================================================
// MEMULAI SERVICE JARINGAN
// =========================================================

void startNetworkServices() {
  if (currentCommMode == COMM_MODE_USB_DIRECT || WiFi.status() != WL_CONNECTED) {
    return;
  }

  if (networkServicesStarted) {
    return;
  }

  startMDNS();

  if (announceUdp.begin(ANNOUNCE_PORT)) {
    Serial.print("[UDP] Aktif pada port ");
    Serial.println(ANNOUNCE_PORT);
  } else {
    Serial.println("[UDP] Gagal memulai UDP announce.");
  }

  server.begin();
  server.setNoDelay(true);

  Serial.print("[TCP] Server aktif pada port ");
  Serial.println(TCP_PORT);

  lastAnnounceTime = 0;
  networkServicesStarted = true;
}


// =========================================================
// MENGHENTIKAN SERVICE JARINGAN
// =========================================================

void stopNetworkServices() {
  if (client) {
    client.stop();
  }

  clientAuthenticated = false;
  tcpLineLen = 0;

  if (networkServicesStarted) {
    announceUdp.stop();
    MDNS.end();
    Serial.println("[NETWORK] Service jaringan dihentikan.");
  }

  networkServicesStarted = false;
}


// =========================================================
// MDNS
// =========================================================

void startMDNS() {
  MDNS.end();

  if (!MDNS.begin(MDNS_HOSTNAME)) {
    Serial.println("[mDNS] Gagal memulai mDNS.");
    return;
  }

  MDNS.addService("tiktok-esp32", "tcp", TCP_PORT);
  MDNS.addServiceTxt("tiktok-esp32", "tcp", "device_id", DEVICE_ID);
  MDNS.addServiceTxt("tiktok-esp32", "tcp", "version", "3");

  Serial.print("[mDNS] Aktif: ");
  Serial.print(MDNS_HOSTNAME);
  Serial.println(".local");
}


// =========================================================
// UDP ANNOUNCEMENT
// =========================================================

void sendAnnouncement() {
  if (currentCommMode == COMM_MODE_USB_DIRECT || WiFi.status() != WL_CONNECTED) {
    return;
  }

  if (client && client.connected() && clientAuthenticated) {
    return;
  }

  unsigned long now = millis();
  if (now - lastAnnounceTime < ANNOUNCE_INTERVAL_MS) {
    return;
  }
  lastAnnounceTime = now;

  IPAddress localIP = WiFi.localIP();
  IPAddress subnetMask = WiFi.subnetMask();
  IPAddress broadcastIP;
  for (int i = 0; i < 4; i++) {
    broadcastIP[i] = localIP[i] | (~subnetMask[i] & 0xFF);
  }

  MAKE_STATIC_JSON_DOC(document, 384);
  document["type"] = "ESP32_ANNOUNCE_V1";
  document["device_id"] = DEVICE_ID;

  String completeHostname = String(MDNS_HOSTNAME);
  completeHostname += ".local";

  document["hostname"] = completeHostname;
  document["ip"] = WiFi.localIP().toString();
  document["mac"] = WiFi.macAddress();
  document["tcp_port"] = TCP_PORT;
  document["firmware"] = FIRMWARE_VERSION;

  announceUdp.beginPacket(broadcastIP, ANNOUNCE_PORT);
  serializeJson(document, announceUdp);
  announceUdp.endPacket();
}


// =========================================================
// MENERIMA TCP CLIENT
// =========================================================

void acceptClient() {
  if (client && client.connected()) {
    return;
  }

  if (client) {
    client.stop();
  }

  clientAuthenticated = false;
  tcpLineLen = 0;

  WiFiClient incoming = server.available();
  if (!incoming) {
    return;
  }

  client = incoming;
  client.setNoDelay(true);
  clientConnectedAt = millis();

  Serial.print("[TCP] Client masuk dari ");
  Serial.println(client.remoteIP());
}


// =========================================================
// AUTENTIKASI TCP
// =========================================================

bool authenticateClient(const String& line) {
  String expectedDevice = "\"device_id\":\"";
  expectedDevice += DEVICE_ID;
  expectedDevice += "\"";

  String expectedAuth = "\"auth_key\":\"";
  expectedAuth += AUTH_KEY;
  expectedAuth += "\"";

  bool deviceMatches = line.indexOf(expectedDevice) >= 0;
  bool authMatches = line.indexOf(expectedAuth) >= 0;

  if (!deviceMatches || !authMatches) {
    sendAuthResult(false, "Autentikasi ditolak");
    vTaskDelay(pdMS_TO_TICKS(20));
    client.stop();
    clientAuthenticated = false;
    Serial.println("[AUTH] Client ditolak.");
    return false;
  }

  clientAuthenticated = true;
  sendAuthResult(true, "Autentikasi berhasil");
  Serial.println("[AUTH] Client berhasil diautentikasi.");
  return true;
}


// =========================================================
// HASIL AUTENTIKASI
// =========================================================

void sendAuthResult(bool success, const char* message) {
  if (!client || !client.connected()) {
    return;
  }

  MAKE_STATIC_JSON_DOC(response, 256);
  response["type"] = "AUTH_RESULT";
  response["success"] = success;
  response["message"] = message;
  response["device_id"] = DEVICE_ID;
  response["firmware"] = FIRMWARE_VERSION;

  serializeJson(response, client);
  client.println();
}
