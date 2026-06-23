#pragma once

#include <Arduino.h>
#include <stdint.h>

#define RUVIEW_RSSI_NODE_MAGIC 0xC5110008UL
#define RUVIEW_RSSI_NODE_VERSION 1
#define RUVIEW_RSSI_FLAG_CONNECTED (1u << 0)
#define RUVIEW_RSSI_FLAG_BSSID_VALID (1u << 1)

typedef struct __attribute__((packed)) {
  uint32_t magic;
  uint8_t version;
  uint8_t node_id;
  uint16_t flags;
  uint32_t sequence;
  uint32_t timestamp_ms;
  uint8_t channel;
  int8_t rssi_dbm;
  int8_t noise_floor_dbm;
  uint8_t reserved0;
  uint8_t bssid[6];
  uint16_t reserved1;
} ruview_rssi_packet_t;

static_assert(sizeof(ruview_rssi_packet_t) == 28,
              "RuView RSSI packet must stay 28 bytes");
