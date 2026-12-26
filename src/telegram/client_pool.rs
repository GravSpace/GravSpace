use crate::telegram::mtproto_client::connect_client;
use crate::telegram::transport::TransportError;
use grammers_client::Client;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

const IDLE_TTL: Duration = Duration::from_secs(300);

struct PooledClient {
    client: Client,
    api_id: i32,
    last_used: Instant,
}

static CLIENT_POOL: OnceLock<Mutex<HashMap<PathBuf, PooledClient>>> = OnceLock::new();

fn pool() -> &'static Mutex<HashMap<PathBuf, PooledClient>> {
    CLIENT_POOL.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Returns a reused MTProto `Client` for `session_path`, avoiding leaking a new `SenderPool` runner per call.
pub async fn get_or_connect_client(session_path: &Path, api_id: i32) -> Result<Client, TransportError> {
    let key = session_path.to_path_buf();
    {
        let mut map = pool().lock().await;
        evict_idle_locked(&mut map);
        if let Some(entry) = map.get_mut(&key) {
            if entry.api_id == api_id {
                entry.last_used = Instant::now();
                return Ok(entry.client.clone());
            }
            let old = map.remove(&key);
            if let Some(o) = old {
                o.client.disconnect();
            }
        }
    }

    let client = connect_client(session_path, api_id).await?;
    let mut map = pool().lock().await;
    map.insert(
        key,
        PooledClient {
            client: client.clone(),
            api_id,
            last_used: Instant::now(),
        },
    );
    Ok(client)
}

/// Drops and disconnects a cached client (e.g. on auth failure or account removal).
pub async fn evict_client(session_path: &Path) {
    let mut map = pool().lock().await;
    if let Some(entry) = map.remove(session_path) {
        entry.client.disconnect();
    }
}

/// Disconnects clients idle beyond `IDLE_TTL` to bound RAM and sockets.
pub async fn sweep_idle_clients() {
    let mut map = pool().lock().await;
    evict_idle_locked(&mut map);
}

fn evict_idle_locked(map: &mut HashMap<PathBuf, PooledClient>) {
    let now = Instant::now();
    let expired: Vec<PathBuf> = map
        .iter()
        .filter(|(_, v)| now.duration_since(v.last_used) >= IDLE_TTL)
        .map(|(k, _)| k.clone())
        .collect();
    for key in expired {
        if let Some(entry) = map.remove(&key) {
            entry.client.disconnect();
        }
    }
}
