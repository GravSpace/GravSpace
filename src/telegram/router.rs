use crate::db::telegram_accounts::TelegramAccountRecord;
use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TelegramRoutingStrategy {
    LeastUsed,
    RoundRobin,
    PriorityOrder,
}

impl TelegramRoutingStrategy {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "round_robin" | "round-robin" => Self::RoundRobin,
            "priority_order" | "priority-order" | "priority" => Self::PriorityOrder,
            _ => Self::LeastUsed,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::LeastUsed => "least_used",
            Self::RoundRobin => "round_robin",
            Self::PriorityOrder => "priority_order",
        }
    }
}

fn is_eligible(acc: &TelegramAccountRecord, now_unix: i64) -> bool {
    acc.enabled && acc.status != "auth_error" && acc.flood_wait_until <= now_unix
}

pub fn pick_account_for_upload(
    strategy: TelegramRoutingStrategy,
    accounts: &[TelegramAccountRecord],
    last_routed_account_id: Option<i64>,
    now_unix: i64,
) -> Result<&TelegramAccountRecord, AppError> {
    let mut eligible: Vec<&TelegramAccountRecord> = accounts
        .iter()
        .filter(|a| is_eligible(a, now_unix))
        .collect();

    if eligible.is_empty() {
        return Err(AppError::BadRequest(
            "No connected Telegram account is currently available for upload".to_string(),
        ));
    }

    eligible.sort_by_key(|a| (a.priority_order, a.id));

    match strategy {
        TelegramRoutingStrategy::PriorityOrder => Ok(eligible[0]),
        TelegramRoutingStrategy::LeastUsed => eligible
            .into_iter()
            .min_by_key(|a| (a.used_bytes, a.priority_order, a.id))
            .ok_or_else(|| AppError::Internal("Empty eligible account list".to_string())),
        TelegramRoutingStrategy::RoundRobin => {
            if let Some(last_id) = last_routed_account_id {
                if let Some(pos) = eligible.iter().position(|a| a.id == last_id) {
                    return Ok(eligible[(pos + 1) % eligible.len()]);
                }
                if let Some(next_after) = eligible.iter().find(|a| a.id > last_id) {
                    return Ok(next_after);
                }
            }
            Ok(eligible[0])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_acc(id: i64, used: i64, priority: i64, status: &str, flood_until: i64) -> TelegramAccountRecord {
        TelegramAccountRecord {
            id, tg_user_id: id, phone_masked: String::new(), username: format!("u{id}"),
            display_name: format!("TG {id}"), storage_peer_type: "channel".to_string(),
            storage_channel_id: id, storage_access_hash: 0, storage_channel_title: "Backup".to_string(),
            is_premium: false, max_part_bytes: 1_900_000_000, used_bytes: used,
            priority_order: priority, enabled: true, status: status.to_string(),
            flood_wait_until: flood_until, last_error: None, last_synced_at: None, created_at: String::new(),
        }
    }

    #[test]
    fn least_used_skips_flood_wait_and_auth_error() {
        let accounts = vec![
            mk_acc(1, 10, 1, "auth_error", 0),
            mk_acc(2, 20, 2, "healthy", 9999),
            mk_acc(3, 500, 3, "healthy", 0),
            mk_acc(4, 100, 4, "healthy", 0),
        ];
        let picked = pick_account_for_upload(TelegramRoutingStrategy::LeastUsed, &accounts, None, 100).unwrap();
        assert_eq!(picked.id, 4);
    }

    #[test]
    fn round_robin_and_priority_work() {
        let accounts = vec![mk_acc(1, 0, 2, "healthy", 0), mk_acc(2, 0, 1, "healthy", 0)];
        let prio = pick_account_for_upload(TelegramRoutingStrategy::PriorityOrder, &accounts, None, 0).unwrap();
        assert_eq!(prio.id, 2);
        let rr = pick_account_for_upload(TelegramRoutingStrategy::RoundRobin, &accounts, Some(2), 0).unwrap();
        assert_eq!(rr.id, 1);
    }
}
