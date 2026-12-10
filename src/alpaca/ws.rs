use crate::alpaca::QuoteDetail;
use crate::config::AlpacaCredentials;
use futures_util::{SinkExt, StreamExt};
use rust_decimal::Decimal;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, Notify};
use tokio::time::sleep;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tracing::{debug, info, warn};

pub const WS_CRYPTO_URL: &str = "wss://stream.data.alpaca.markets/v1beta3/crypto/us";
pub const WS_STOCK_URL: &str = "wss://stream.data.alpaca.markets/v2/iex";
pub const DEFAULT_WS_STALE_SECS: u64 = 10;
const MAX_RECONNECT_BACKOFF_SECS: u64 = 30;

#[derive(Debug, Clone)]
struct CachedQuote {
    quote: QuoteDetail,
    received_at: Instant,
}

/// Thread-safe in-memory NBBO quote cache fed by the Alpaca WebSocket stream.
/// Supports multi-symbol subscriptions (ready for Phase 3 cross-sectional checks)
/// with sub-millisecond reads and instant waiter notification.
#[derive(Debug, Default)]
pub struct QuoteCache {
    quotes: RwLock<HashMap<String, CachedQuote>>,
    connected: AtomicBool,
    notify: Notify,
}

impl QuoteCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_connected(&self, connected: bool) {
        self.connected.store(connected, Ordering::Relaxed);
    }

    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }

    /// Inserts a validated NBBO quote (`0 < bid < ask`) and wakes any waiting consumers.
    pub fn update(&self, symbol: String, quote: QuoteDetail) -> bool {
        if quote.bid_price <= Decimal::ZERO || quote.ask_price <= quote.bid_price {
            return false;
        }
        if let Ok(mut guard) = self.quotes.write() {
            guard.insert(
                symbol,
                CachedQuote {
                    quote,
                    received_at: Instant::now(),
                },
            );
        }
        self.notify.notify_waiters();
        true
    }

    /// Returns the latest cached quote for `symbol` if it is fresher than `max_age`.
    pub fn get_fresh(&self, symbol: &str, max_age: Duration) -> Option<QuoteDetail> {
        let guard = self.quotes.read().ok()?;
        let entry = guard.get(symbol)?;
        if entry.received_at.elapsed() <= max_age {
            Some(entry.quote.clone())
        } else {
            None
        }
    }

    /// Waits until the next valid quote update arrives on the cache.
    pub async fn notified(&self) {
        self.notify.notified().await;
    }
}

#[derive(Debug, Deserialize)]
struct WsRawQuote {
    #[serde(rename = "T")]
    msg_type: String,
    #[serde(rename = "S")]
    symbol: Option<String>,
    #[serde(rename = "bp", default)]
    bid_price: Option<Decimal>,
    #[serde(rename = "ap", default)]
    ask_price: Option<Decimal>,
    #[serde(rename = "bs", default)]
    bid_size: Option<Decimal>,
    #[serde(rename = "as", default)]
    ask_size: Option<Decimal>,
    #[serde(rename = "t", default)]
    timestamp: Option<String>,
}

/// Parses an Alpaca WebSocket text frame (JSON array of messages) and applies any valid
/// `"T": "q"` quote updates into `cache`. Returns the number of valid quotes ingested.
pub fn ingest_ws_frame(text: &str, cache: &QuoteCache) -> usize {
    let Ok(items) = serde_json::from_str::<Vec<WsRawQuote>>(text) else {
        return 0;
    };
    let mut updated = 0usize;
    for item in items {
        if item.msg_type != "q" {
            continue;
        }
        let (Some(sym), Some(bp), Some(ap)) = (item.symbol, item.bid_price, item.ask_price) else {
            continue;
        };
        let detail = QuoteDetail {
            bid_price: bp,
            ask_price: ap,
            bid_size: item.bid_size,
            ask_size: item.ask_size,
            timestamp: item.timestamp,
        };
        if cache.update(sym, detail) {
            updated += 1;
        }
    }
    updated
}

/// Spawns a resilient background Tokio task that maintains an authenticated Alpaca WebSocket
/// quote stream for `symbols`, feeding `cache` with automatic exponential-backoff reconnection
/// and graceful shutdown support.
pub fn spawn_quote_stream(
    credentials: AlpacaCredentials,
    symbols: Vec<String>,
    cache: Arc<QuoteCache>,
    mut shutdown_rx: broadcast::Receiver<()>,
    shutdown_flag: Arc<AtomicBool>,
) -> tokio::task::JoinHandle<()> {
    let is_crypto = symbols.iter().any(|s| s.contains('/'));
    let ws_url = if is_crypto {
        WS_CRYPTO_URL.to_string()
    } else {
        WS_STOCK_URL.to_string()
    };

    tokio::spawn(async move {
        let mut backoff_secs = 1u64;

        loop {
            if shutdown_flag.load(Ordering::Relaxed) || shutdown_rx.try_recv().is_ok() {
                cache.set_connected(false);
                info!("[WS] Shutdown signaled; stopping Alpaca WebSocket quote stream.");
                break;
            }

            info!(
                "[WS] Connecting to Alpaca quote stream {} for {:?}...",
                ws_url, symbols
            );

            match connect_async(&ws_url).await {
                Ok((mut ws_stream, _)) => {
                    // 1. Authenticate
                    let auth_msg = serde_json::json!({
                        "action": "auth",
                        "key": credentials.key,
                        "secret": credentials.secret,
                    })
                    .to_string();
                    if let Err(e) = ws_stream.send(Message::Text(auth_msg.into())).await {
                        warn!("[WS] Failed to send auth frame: {}", e);
                        cache.set_connected(false);
                        sleep(Duration::from_secs(backoff_secs)).await;
                        backoff_secs = (backoff_secs * 2).min(MAX_RECONNECT_BACKOFF_SECS);
                        continue;
                    }

                    // 2. Subscribe to quotes
                    let sub_msg = serde_json::json!({
                        "action": "subscribe",
                        "quotes": symbols,
                    })
                    .to_string();
                    if let Err(e) = ws_stream.send(Message::Text(sub_msg.into())).await {
                        warn!("[WS] Failed to send subscribe frame: {}", e);
                        cache.set_connected(false);
                        sleep(Duration::from_secs(backoff_secs)).await;
                        backoff_secs = (backoff_secs * 2).min(MAX_RECONNECT_BACKOFF_SECS);
                        continue;
                    }

                    cache.set_connected(true);
                    backoff_secs = 1;
                    info!("[WS] Connected and subscribed to quotes for {:?}", symbols);

                    loop {
                        tokio::select! {
                            _ = shutdown_rx.recv() => {
                                let _ = ws_stream.close(None).await;
                                cache.set_connected(false);
                                info!("[WS] Graceful shutdown closed WebSocket stream.");
                                return;
                            }
                            maybe_msg = ws_stream.next() => {
                                match maybe_msg {
                                    Some(Ok(Message::Text(text))) => {
                                        let n = ingest_ws_frame(&text, &cache);
                                        if n == 0 {
                                            debug!("[WS] Control frame: {}", text);
                                        }
                                    }
                                    Some(Ok(Message::Ping(payload))) => {
                                        let _ = ws_stream.send(Message::Pong(payload)).await;
                                    }
                                    Some(Ok(Message::Close(frame))) => {
                                        warn!("[WS] Server closed stream: {:?}", frame);
                                        break;
                                    }
                                    Some(Err(e)) => {
                                        warn!("[WS] Stream read error: {}", e);
                                        break;
                                    }
                                    None => {
                                        warn!("[WS] Stream ended unexpectedly.");
                                        break;
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }

                    cache.set_connected(false);
                }
                Err(e) => {
                    warn!("[WS] Connection failed: {}", e);
                    cache.set_connected(false);
                }
            }

            if shutdown_flag.load(Ordering::Relaxed) {
                break;
            }
            warn!("[WS] Reconnecting in {}s (REST fallback active)...", backoff_secs);
            tokio::select! {
                _ = shutdown_rx.recv() => break,
                _ = sleep(Duration::from_secs(backoff_secs)) => {}
            }
            backoff_secs = (backoff_secs * 2).min(MAX_RECONNECT_BACKOFF_SECS);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn test_ingest_ws_frame_updates_cache_and_rejects_crossed_quotes() {
        let cache = QuoteCache::new();
        let valid_frame = r#"[{"T":"q","S":"SOL/USD","bp":62.10,"ap":62.15,"bs":10.5,"as":8.2,"t":"2026-12-10T21:00:00Z"}]"#;
        assert_eq!(ingest_ws_frame(valid_frame, &cache), 1);

        let q = cache
            .get_fresh("SOL/USD", Duration::from_secs(10))
            .expect("fresh quote");
        assert_eq!(q.bid_price, Decimal::from_str("62.10").unwrap());
        assert_eq!(q.ask_price, Decimal::from_str("62.15").unwrap());

        // Crossed quote must be rejected without overwriting valid quote
        let bad_frame = r#"[{"T":"q","S":"SOL/USD","bp":62.20,"ap":62.15}]"#;
        assert_eq!(ingest_ws_frame(bad_frame, &cache), 0);
        let q2 = cache
            .get_fresh("SOL/USD", Duration::from_secs(10))
            .expect("original quote preserved");
        assert_eq!(q2.bid_price, Decimal::from_str("62.10").unwrap());
    }
}
