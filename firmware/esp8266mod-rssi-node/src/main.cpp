#include <Arduino.h>
#include <ESP8266WiFi.h>
#include <WiFiUdp.h>
#include <string.h>

#include "ruview_rssi_packet.h"

#ifndef RUVIEW_WIFI_SSID
#define RUVIEW_WIFI_SSID ""
#endif

#ifndef RUVIEW_WIFI_PASSWORD
#define RUVIEW_WIFI_PASSWORD ""
#endif

#ifndef RUVIEW_TARGET_IP
#define RUVIEW_TARGET_IP "192.168.1.20"
#endif

#ifndef RUVIEW_TARGET_PORT
#define RUVIEW_TARGET_PORT 5005
#endif

#ifndef RUVIEW_NODE_ID
#define RUVIEW_NODE_ID 86
#endif

#ifndef RUVIEW_SAMPLE_INTERVAL_MS
#define RUVIEW_SAMPLE_INTERVAL_MS 250
#endif

namespace {

WiFiUDP udp;
IPAddress target_ip;
bool target_valid = false;
uint32_t sequence = 0;
uint32_t last_sample_ms = 0;
uint32_t last_reconnect_ms = 0;

int8_t clamp_rssi(long value) {
  if (value > 0) {
    return 0;
  }
  if (value < -127) {
    return -127;
  }
  return static_cast<int8_t>(value);
}

void connect_wifi() {
  if (RUVIEW_WIFI_SSID[0] == '\0') {
    Serial.println("RUVIEW_WIFI_SSID is empty; set build_flags before upload");
    return;
  }

  WiFi.mode(WIFI_STA);
  WiFi.setAutoReconnect(true);
  WiFi.persistent(false);
  WiFi.begin(RUVIEW_WIFI_SSID, RUVIEW_WIFI_PASSWORD);
  Serial.printf("Connecting to WiFi SSID '%s'\n", RUVIEW_WIFI_SSID);
}

void fill_bssid(ruview_rssi_packet_t &packet) {
  memset(packet.bssid, 0, sizeof(packet.bssid));

  if (WiFi.status() != WL_CONNECTED) {
    return;
  }

  const uint8_t *bssid = WiFi.BSSID();
  if (bssid == nullptr) {
    return;
  }

  memcpy(packet.bssid, bssid, sizeof(packet.bssid));
  packet.flags |= RUVIEW_RSSI_FLAG_BSSID_VALID;
}

void send_rssi_packet() {
  ruview_rssi_packet_t packet = {};
  packet.magic = RUVIEW_RSSI_NODE_MAGIC;
  packet.version = RUVIEW_RSSI_NODE_VERSION;
  packet.node_id = static_cast<uint8_t>(RUVIEW_NODE_ID);
  packet.sequence = sequence++;
  packet.timestamp_ms = millis();
  packet.noise_floor_dbm = -127;

  if (WiFi.status() == WL_CONNECTED) {
    packet.flags |= RUVIEW_RSSI_FLAG_CONNECTED;
    packet.channel = static_cast<uint8_t>(WiFi.channel());
    packet.rssi_dbm = clamp_rssi(WiFi.RSSI());
    fill_bssid(packet);
  } else {
    packet.channel = 0;
    packet.rssi_dbm = -127;
  }

  udp.beginPacket(target_ip, RUVIEW_TARGET_PORT);
  udp.write(reinterpret_cast<const uint8_t *>(&packet), sizeof(packet));
  udp.endPacket();

  Serial.printf("rssi seq=%lu connected=%u channel=%u rssi=%d target=%s:%u\n",
                static_cast<unsigned long>(packet.sequence),
                (packet.flags & RUVIEW_RSSI_FLAG_CONNECTED) ? 1 : 0,
                packet.channel,
                packet.rssi_dbm,
                RUVIEW_TARGET_IP,
                static_cast<unsigned>(RUVIEW_TARGET_PORT));
}

}  // namespace

void setup() {
  Serial.begin(115200);
  delay(50);
  Serial.println();
  Serial.println("RuView ESP8266MOD RSSI observer starting");

  target_valid = target_ip.fromString(RUVIEW_TARGET_IP);
  if (!target_valid) {
    Serial.printf("Invalid RUVIEW_TARGET_IP '%s'\n", RUVIEW_TARGET_IP);
  }

  udp.begin(0);
  connect_wifi();
}

void loop() {
  const uint32_t now = millis();

  if (WiFi.status() != WL_CONNECTED &&
      now - last_reconnect_ms > 5000) {
    last_reconnect_ms = now;
    connect_wifi();
  }

  if (target_valid && now - last_sample_ms >= RUVIEW_SAMPLE_INTERVAL_MS) {
    last_sample_ms = now;
    send_rssi_packet();
  }
}
