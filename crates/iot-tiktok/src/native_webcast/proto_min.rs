//! Skema Protobuf v3 minimal untuk TikTok LIVE Webcast (100% hand-written `prost`, nol `protoc`).
//!
//! Seluruh nomor tag wire diverifikasi langsung dari `TikTokLiveProto 0.2.2` (v3) yang digunakan
//! oleh `TikTokLive v7.0.1`. Field tambahan yang tidak dibutuhkan aplikasi diabaikan otomatis oleh
//! `prost` (*forward-compatible*), sehingga kebal terhadap regresi schema pada event lain.

use std::collections::HashMap;
use std::io::Read;

use flate2::read::GzDecoder;
use prost::Message;
use tracing::{debug, warn};

use crate::error::TikTokError;
use crate::provider::TikTokEvent;

/// Header key-value pada [`WebcastPushFrame`].
#[derive(Clone, PartialEq, Message)]
pub struct PushHeader {
    #[prost(string, tag = "1")]
    pub key: String,
    #[prost(string, tag = "2")]
    pub value: String,
}

/// Frame pembungkus biner pada koneksi WebSocket Webcast TikTok.
#[derive(Clone, PartialEq, Message)]
pub struct WebcastPushFrame {
    #[prost(int64, tag = "1")]
    pub seq_id: i64,
    #[prost(int64, tag = "2")]
    pub log_id: i64,
    #[prost(int64, tag = "3")]
    pub service: i64,
    #[prost(int64, tag = "4")]
    pub method: i64,
    #[prost(message, repeated, tag = "5")]
    pub headers: Vec<PushHeader>,
    #[prost(string, tag = "6")]
    pub payload_encoding: String,
    #[prost(string, tag = "7")]
    pub payload_type: String,
    #[prost(bytes = "vec", tag = "8")]
    pub payload: Vec<u8>,
}

/// Pesan individual di dalam [`ProtoMessageFetchResult`].
#[derive(Clone, PartialEq, Message)]
pub struct BaseProtoMessage {
    #[prost(string, tag = "1")]
    pub method: String,
    #[prost(bytes = "vec", tag = "2")]
    pub payload: Vec<u8>,
    #[prost(int64, tag = "3")]
    pub msg_id: i64,
    #[prost(int32, tag = "4")]
    pub msg_type: i32,
}

/// Respons batch pesan Webcast beserta parameter routing WebSocket.
#[derive(Clone, PartialEq, Message)]
pub struct ProtoMessageFetchResult {
    #[prost(message, repeated, tag = "1")]
    pub messages: Vec<BaseProtoMessage>,
    #[prost(string, tag = "2")]
    pub cursor: String,
    #[prost(int64, tag = "3")]
    pub fetch_interval: i64,
    #[prost(int64, tag = "4")]
    pub now: i64,
    #[prost(string, tag = "5")]
    pub internal_ext: String,
    #[prost(int32, tag = "6")]
    pub fetch_type: i32,
    #[prost(map = "string, string", tag = "7")]
    pub route_params: HashMap<String, String>,
    #[prost(int64, tag = "8")]
    pub heartbeat_duration: i64,
    #[prost(bool, tag = "9")]
    pub need_ack: bool,
    #[prost(string, tag = "10")]
    pub push_server: String,
    #[prost(bool, tag = "11")]
    pub is_first: bool,
}

/// Pesan masuk room yang dikirim segera setelah koneksi WebSocket terbuka.
#[derive(Clone, PartialEq, Message)]
pub struct WebcastImEnterRoomMessage {
    #[prost(int64, tag = "1")]
    pub room_id: i64,
    #[prost(string, tag = "2")]
    pub room_tag: String,
    #[prost(string, tag = "3")]
    pub live_region: String,
    #[prost(int64, tag = "4")]
    pub live_id: i64,
    #[prost(string, tag = "5")]
    pub identity: String,
    #[prost(string, tag = "6")]
    pub cursor: String,
    #[prost(int64, tag = "7")]
    pub account_type: i64,
    #[prost(int64, tag = "8")]
    pub enter_unique_id: i64,
    #[prost(string, tag = "9")]
    pub filter_welcome_msg: String,
    #[prost(bool, tag = "10")]
    pub is_anchor_continue_keep_msg: bool,
}

/// Pesan heartbeat WebSocket Webcast (dikirim berkala tiap 5–10 detik).
#[derive(Clone, PartialEq, Message)]
pub struct HeartBeatMessage {
    #[prost(int64, tag = "1")]
    pub room_id: i64,
    #[prost(int64, tag = "2")]
    pub send_packet_seq_id: i64,
}

/// Struktur `webcast.model.message.common.Text` (field 1 = `key` dipakai untuk Follow vs Share).
#[derive(Clone, PartialEq, Message)]
pub struct ProtoText {
    #[prost(string, tag = "1")]
    pub key: String,
    #[prost(string, tag = "2")]
    pub default_pattern: String,
}

/// Metadata umum di field tag 1 pada seluruh pesan Webcast.
#[derive(Clone, PartialEq, Message)]
pub struct CommonMessageData {
    #[prost(string, tag = "1")]
    pub method: String,
    #[prost(int64, tag = "2")]
    pub msg_id: i64,
    #[prost(int64, tag = "3")]
    pub room_id: i64,
    #[prost(message, optional, tag = "8")]
    pub display_text: Option<ProtoText>,
}

/// Representasi minimal `webcast.model.base.user.User`.
#[derive(Clone, PartialEq, Message)]
pub struct ProtoUser {
    #[prost(int64, tag = "1")]
    pub id: i64,
    #[prost(string, tag = "3")]
    pub nickname: String,
    /// Handle `@username` (v3 menggunakan nama `display_id` di tag 38).
    #[prost(string, tag = "38")]
    pub display_id: String,
}

impl ProtoUser {
    /// Menentukan nama tampilan pengguna: `nickname` -> `display_id` -> `"Pengguna"`.
    pub fn display_name(&self) -> String {
        if !self.nickname.trim().is_empty() {
            self.nickname.clone()
        } else if !self.display_id.trim().is_empty() {
            self.display_id.clone()
        } else {
            "Pengguna".to_string()
        }
    }
}

/// Representasi minimal `webcast.model.Gift`.
#[derive(Clone, PartialEq, Message)]
pub struct ProtoGift {
    #[prost(int64, tag = "5")]
    pub id: i64,
    #[prost(bool, tag = "10")]
    pub combo: bool,
    /// Tipe gift: `1` berarti dapat melakukan streak (`streakable`).
    #[prost(int32, tag = "11")]
    pub gift_type: i32,
    #[prost(int32, tag = "12")]
    pub diamond_count: i32,
    #[prost(string, tag = "16")]
    pub name: String,
}

impl ProtoGift {
    /// Apakah gift ini mendukung streak beruntun (identik `ExtendedGift.streakable`).
    pub const fn is_streakable(&self) -> bool {
        self.gift_type == 1
    }
}

/// `WebcastChatMessage` -> [`TikTokEvent::Comment`].
#[derive(Clone, PartialEq, Message)]
pub struct WebcastChatMessage {
    #[prost(message, optional, tag = "1")]
    pub common: Option<CommonMessageData>,
    #[prost(message, optional, tag = "2")]
    pub user: Option<ProtoUser>,
    #[prost(string, tag = "3")]
    pub content: String,
}

/// `WebcastLikeMessage` -> [`TikTokEvent::Like`].
#[derive(Clone, PartialEq, Message)]
pub struct WebcastLikeMessage {
    #[prost(message, optional, tag = "1")]
    pub common: Option<CommonMessageData>,
    #[prost(int32, tag = "2")]
    pub count: i32,
    #[prost(int64, tag = "3")]
    pub total: i64,
    #[prost(message, optional, tag = "5")]
    pub user: Option<ProtoUser>,
}

/// `WebcastGiftMessage` -> [`TikTokEvent::Gift`].
#[derive(Clone, PartialEq, Message)]
pub struct WebcastGiftMessage {
    #[prost(message, optional, tag = "1")]
    pub common: Option<CommonMessageData>,
    #[prost(int64, tag = "2")]
    pub gift_id: i64,
    #[prost(int32, tag = "5")]
    pub repeat_count: i32,
    #[prost(int32, tag = "6")]
    pub combo_count: i32,
    #[prost(message, optional, tag = "7")]
    pub user: Option<ProtoUser>,
    /// `0` saat streak masih berjalan; non-zero saat streak berakhir.
    #[prost(int32, tag = "9")]
    pub repeat_end: i32,
    #[prost(int64, tag = "11")]
    pub group_id: i64,
    #[prost(message, optional, tag = "15")]
    pub gift: Option<ProtoGift>,
}

/// `WebcastSocialMessage` -> [`TikTokEvent::Follow`] / [`TikTokEvent::Share`].
#[derive(Clone, PartialEq, Message)]
pub struct WebcastSocialMessage {
    #[prost(message, optional, tag = "1")]
    pub common: Option<CommonMessageData>,
    #[prost(message, optional, tag = "2")]
    pub user: Option<ProtoUser>,
    #[prost(int64, tag = "3")]
    pub share_type: i64,
    #[prost(int64, tag = "4")]
    pub action: i64,
}

/// `WebcastControlMessage` -> [`TikTokEvent::StreamEnded`] / `StreamPaused` / `StreamUnpaused`.
#[derive(Clone, PartialEq, Message)]
pub struct WebcastControlMessage {
    #[prost(message, optional, tag = "1")]
    pub common: Option<CommonMessageData>,
    /// 1 = STREAM_PAUSED, 2 = STREAM_UNPAUSED, 3 = STREAM_ENDED, 4 = STREAM_SUSPENDED
    #[prost(int32, tag = "2")]
    pub action: i32,
}

/// Mengekstrak [`ProtoMessageFetchResult`] dari [`WebcastPushFrame`] (otomatis dekompresi gzip).
pub fn extract_fetch_result(
    push_frame: &WebcastPushFrame,
) -> Result<ProtoMessageFetchResult, TikTokError> {
    let compress_type = push_frame
        .headers
        .iter()
        .find(|h| h.key == "compress_type")
        .map(|h| h.value.as_str());

    match compress_type {
        None | Some("" | "none") => Ok(ProtoMessageFetchResult::decode(
            push_frame.payload.as_slice(),
        )?),
        Some("gzip") => {
            let mut decoder = GzDecoder::new(push_frame.payload.as_slice());
            let mut decompressed = Vec::new();
            decoder
                .read_to_end(&mut decompressed)
                .map_err(|e| TikTokError::GzipDecompress(e.to_string()))?;
            Ok(ProtoMessageFetchResult::decode(decompressed.as_slice())?)
        }
        Some(other) => {
            warn!(
                compress_type = other,
                "Tipe kompresi Webcast tidak dikenal; mencoba decode langsung"
            );
            Ok(ProtoMessageFetchResult::decode(
                push_frame.payload.as_slice(),
            )?)
        }
    }
}

/// Menerjemahkan batch pesan biner di dalam [`ProtoMessageFetchResult`] menjadi daftar [`TikTokEvent`].
pub fn decode_fetch_events(fetch_result: &ProtoMessageFetchResult) -> Vec<TikTokEvent> {
    decode_fetch_events_with_ids(fetch_result)
        .into_iter()
        .map(|(_, ev)| ev)
        .collect()
}

/// Menerjemahkan batch pesan beserta `msg_id` untuk deduplikasi paket ulang saat masuk room.
pub fn decode_fetch_events_with_ids(
    fetch_result: &ProtoMessageFetchResult,
) -> Vec<(i64, TikTokEvent)> {
    let mut events = Vec::new();

    for msg in &fetch_result.messages {
        if let Some(ev) = decode_single_message(msg) {
            events.push((msg.msg_id, ev));
        }
    }

    events
}

fn user_name(user: Option<&ProtoUser>) -> String {
    user.map_or_else(|| "Pengguna".to_string(), ProtoUser::display_name)
}

fn common_display_key(common: Option<&CommonMessageData>) -> &str {
    common
        .and_then(|c| c.display_text.as_ref())
        .map_or("", |t| t.key.as_str())
}

fn decode_single_message(msg: &BaseProtoMessage) -> Option<TikTokEvent> {
    match msg.method.as_str() {
        "WebcastChatMessage" => match WebcastChatMessage::decode(msg.payload.as_slice()) {
            Ok(chat) => Some(TikTokEvent::Comment {
                user: user_name(chat.user.as_ref()),
                comment: chat.content,
            }),
            Err(e) => {
                debug!(error = %e, "Gagal decode WebcastChatMessage");
                None
            }
        },

        "WebcastLikeMessage" => match WebcastLikeMessage::decode(msg.payload.as_slice()) {
            Ok(like) => Some(TikTokEvent::Like {
                user: user_name(like.user.as_ref()),
                count: u32::try_from(like.count).unwrap_or(1).max(1),
            }),
            Err(e) => {
                debug!(error = %e, "Gagal decode WebcastLikeMessage");
                None
            }
        },

        "WebcastGiftMessage" => match WebcastGiftMessage::decode(msg.payload.as_slice()) {
            Ok(gift_msg) => {
                let gift_ref = gift_msg.gift.as_ref();
                let gift_name = gift_ref
                    .map(|g| g.name.as_str())
                    .filter(|n| !n.is_empty())
                    .unwrap_or("Gift")
                    .to_string();
                let diamond_count = gift_ref
                    .and_then(|g| u32::try_from(g.diamond_count).ok())
                    .unwrap_or(0);
                let streakable = gift_ref.is_some_and(ProtoGift::is_streakable);
                let streaking = streakable && gift_msg.repeat_end == 0;
                let repeat_count = u32::try_from(gift_msg.repeat_count).unwrap_or(1).max(1);
                let gift_id = u64::try_from(gift_msg.gift_id).unwrap_or_else(|_| {
                    gift_ref.and_then(|g| u64::try_from(g.id).ok()).unwrap_or(0)
                });
                let group_id = u64::try_from(gift_msg.group_id).unwrap_or(0);

                Some(TikTokEvent::Gift {
                    user: user_name(gift_msg.user.as_ref()),
                    gift_id,
                    gift_name,
                    diamond_count,
                    repeat_count,
                    streaking,
                    group_id,
                })
            }
            Err(e) => {
                debug!(error = %e, "Gagal decode WebcastGiftMessage");
                None
            }
        },

        "WebcastSocialMessage" => match WebcastSocialMessage::decode(msg.payload.as_slice()) {
            Ok(social) => {
                let key = common_display_key(social.common.as_ref()).to_lowercase();
                let sender = user_name(social.user.as_ref());
                if key.contains("follow") || (key.is_empty() && social.action == 1) {
                    Some(TikTokEvent::Follow { user: sender })
                } else if key.contains("share") || (key.is_empty() && social.action == 3) {
                    Some(TikTokEvent::Share { user: sender })
                } else {
                    None
                }
            }
            Err(e) => {
                debug!(error = %e, "Gagal decode WebcastSocialMessage");
                None
            }
        },

        "WebcastControlMessage" => match WebcastControlMessage::decode(msg.payload.as_slice()) {
            Ok(ctrl) => match ctrl.action {
                1 => Some(TikTokEvent::StreamPaused),
                2 => Some(TikTokEvent::StreamUnpaused),
                3 | 4 => Some(TikTokEvent::StreamEnded),
                _ => None,
            },
            Err(e) => {
                debug!(error = %e, "Gagal decode WebcastControlMessage");
                None
            }
        },

        _ => None,
    }
}

/// Membentuk frame `WebcastImEnterRoomMessage` terbungkus `WebcastPushFrame`.
pub fn build_enter_room_frame(room_id: i64) -> WebcastPushFrame {
    let enter = WebcastImEnterRoomMessage {
        room_id,
        room_tag: String::new(),
        live_region: String::new(),
        live_id: 12,
        identity: "audience".to_string(),
        cursor: String::new(),
        account_type: 0,
        enter_unique_id: 0,
        filter_welcome_msg: "0".to_string(),
        is_anchor_continue_keep_msg: false,
    };
    WebcastPushFrame {
        payload_type: "im_enter_room".to_string(),
        payload_encoding: "pb".to_string(),
        payload: enter.encode_to_vec(),
        ..WebcastPushFrame::default()
    }
}

/// Membentuk frame heartbeat `hb` terbungkus `WebcastPushFrame`.
pub fn build_heartbeat_frame(room_id: i64, seq_id: i64) -> WebcastPushFrame {
    let hb = HeartBeatMessage {
        room_id,
        send_packet_seq_id: seq_id,
    };
    WebcastPushFrame {
        payload_type: "hb".to_string(),
        payload_encoding: "pb".to_string(),
        payload: hb.encode_to_vec(),
        ..WebcastPushFrame::default()
    }
}

/// Membentuk frame `ack` untuk respons Webcast yang memiliki `need_ack == true`.
pub fn build_ack_frame(log_id: i64, internal_ext: &str) -> WebcastPushFrame {
    let ack_payload = if internal_ext.is_empty() {
        b"-".to_vec()
    } else {
        internal_ext.as_bytes().to_vec()
    };
    WebcastPushFrame {
        log_id,
        payload_type: "ack".to_string(),
        payload_encoding: "pb".to_string(),
        payload: ack_payload,
        ..WebcastPushFrame::default()
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::write::GzEncoder;
    use flate2::Compression;

    use super::*;

    #[test]
    fn decode_gzipped_push_frame_extracts_all_core_events() {
        let chat = WebcastChatMessage {
            common: None,
            user: Some(ProtoUser {
                id: 101,
                nickname: "Budi".to_string(),
                display_id: "budi_live".to_string(),
            }),
            content: "Mantap studio!".to_string(),
        };
        let like = WebcastLikeMessage {
            common: None,
            count: 15,
            total: 500,
            user: Some(ProtoUser {
                id: 102,
                nickname: String::new(),
                display_id: "siti_tap".to_string(),
            }),
        };
        let gift_streaking = WebcastGiftMessage {
            common: None,
            gift_id: 5655,
            repeat_count: 5,
            combo_count: 5,
            user: Some(ProtoUser {
                id: 103,
                nickname: "Ani".to_string(),
                display_id: "ani_gift".to_string(),
            }),
            repeat_end: 0,
            group_id: 999_001,
            gift: Some(ProtoGift {
                id: 5655,
                combo: true,
                gift_type: 1,
                diamond_count: 1,
                name: "Rose".to_string(),
            }),
        };
        let gift_done = WebcastGiftMessage {
            repeat_end: 1,
            repeat_count: 10,
            ..gift_streaking.clone()
        };
        let follow = WebcastSocialMessage {
            common: Some(CommonMessageData {
                method: "WebcastSocialMessage".to_string(),
                msg_id: 1,
                room_id: 42,
                display_text: Some(ProtoText {
                    key: "pm_main_follow_message_viewer_2".to_string(),
                    default_pattern: String::new(),
                }),
            }),
            user: Some(ProtoUser {
                id: 104,
                nickname: "Citra".to_string(),
                display_id: "citra".to_string(),
            }),
            share_type: 0,
            action: 1,
        };
        let share = WebcastSocialMessage {
            common: Some(CommonMessageData {
                method: "WebcastSocialMessage".to_string(),
                msg_id: 2,
                room_id: 42,
                display_text: Some(ProtoText {
                    key: "pm_mt_guidance_viewer_1_share".to_string(),
                    default_pattern: String::new(),
                }),
            }),
            user: Some(ProtoUser {
                id: 105,
                nickname: "Doni".to_string(),
                display_id: "doni".to_string(),
            }),
            share_type: 1,
            action: 3,
        };
        let end_ctrl = WebcastControlMessage {
            common: None,
            action: 3,
        };

        let fetch = ProtoMessageFetchResult {
            messages: vec![
                BaseProtoMessage {
                    method: "WebcastChatMessage".to_string(),
                    payload: chat.encode_to_vec(),
                    msg_id: 1,
                    msg_type: 1,
                },
                BaseProtoMessage {
                    method: "WebcastLikeMessage".to_string(),
                    payload: like.encode_to_vec(),
                    msg_id: 2,
                    msg_type: 1,
                },
                BaseProtoMessage {
                    method: "WebcastGiftMessage".to_string(),
                    payload: gift_streaking.encode_to_vec(),
                    msg_id: 3,
                    msg_type: 1,
                },
                BaseProtoMessage {
                    method: "WebcastGiftMessage".to_string(),
                    payload: gift_done.encode_to_vec(),
                    msg_id: 4,
                    msg_type: 1,
                },
                BaseProtoMessage {
                    method: "WebcastSocialMessage".to_string(),
                    payload: follow.encode_to_vec(),
                    msg_id: 5,
                    msg_type: 1,
                },
                BaseProtoMessage {
                    method: "WebcastSocialMessage".to_string(),
                    payload: share.encode_to_vec(),
                    msg_id: 6,
                    msg_type: 1,
                },
                BaseProtoMessage {
                    method: "WebcastControlMessage".to_string(),
                    payload: end_ctrl.encode_to_vec(),
                    msg_id: 7,
                    msg_type: 1,
                },
                BaseProtoMessage {
                    method: "WebcastUnknownFutureMessage".to_string(),
                    payload: vec![0xDE, 0xAD, 0xBE, 0xEF],
                    msg_id: 8,
                    msg_type: 1,
                },
            ],
            cursor: "cursor_123".to_string(),
            need_ack: true,
            internal_ext: "ext_abc".to_string(),
            ..ProtoMessageFetchResult::default()
        };

        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        assert!(encoder.write_all(&fetch.encode_to_vec()).is_ok());
        let compressed = encoder.finish();
        assert!(compressed.is_ok());
        let compressed_bytes = compressed.unwrap_or_default();

        let frame = WebcastPushFrame {
            log_id: 777,
            headers: vec![PushHeader {
                key: "compress_type".to_string(),
                value: "gzip".to_string(),
            }],
            payload_type: "msg".to_string(),
            payload: compressed_bytes,
            ..WebcastPushFrame::default()
        };

        let extracted = extract_fetch_result(&frame);
        assert!(extracted.is_ok());
        let fetch_out = extracted.unwrap_or_default();
        assert_eq!(fetch_out.cursor, "cursor_123");
        assert!(fetch_out.need_ack);

        let events = decode_fetch_events(&fetch_out);
        assert_eq!(
            events,
            vec![
                TikTokEvent::Comment {
                    user: "Budi".to_string(),
                    comment: "Mantap studio!".to_string(),
                },
                TikTokEvent::Like {
                    user: "siti_tap".to_string(),
                    count: 15,
                },
                TikTokEvent::Gift {
                    user: "Ani".to_string(),
                    gift_id: 5655,
                    gift_name: "Rose".to_string(),
                    diamond_count: 1,
                    repeat_count: 5,
                    streaking: true,
                    group_id: 999_001,
                },
                TikTokEvent::Gift {
                    user: "Ani".to_string(),
                    gift_id: 5655,
                    gift_name: "Rose".to_string(),
                    diamond_count: 1,
                    repeat_count: 10,
                    streaking: false,
                    group_id: 999_001,
                },
                TikTokEvent::Follow {
                    user: "Citra".to_string(),
                },
                TikTokEvent::Share {
                    user: "Doni".to_string(),
                },
                TikTokEvent::StreamEnded,
            ]
        );
    }
}
