use crate::db::gdrive_accounts::GDriveAccountRecord;
use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutingStrategy {
    MostAvailable,
    RoundRobin,
    PriorityOrder,
}

impl RoutingStrategy {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "round_robin" | "round-robin" => Self::RoundRobin,
            "priority_order" | "priority-order" | "priority" => Self::PriorityOrder,
            _ => Self::MostAvailable,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::MostAvailable => "most_available",
            Self::RoundRobin => "round_robin",
            Self::PriorityOrder => "priority_order",
        }
    }
}

/// Remaining capacity in bytes (`None` means unlimited Google Workspace storage).
pub fn available_bytes(acc: &GDriveAccountRecord) -> Option<i64> {
    if acc.quota_limit_bytes <= 0 {
        None
    } else {
        Some((acc.quota_limit_bytes - acc.quota_usage_bytes).max(0))
    }
}

fn has_capacity(acc: &GDriveAccountRecord, required_bytes: i64) -> bool {
    if !acc.enabled || acc.status == "auth_error" {
        return false;
    }
    match available_bytes(acc) {
        None => true,
        Some(free) => free >= required_bytes.max(0),
    }
}

/// Selects the destination Google Drive account using the active routing strategy.
pub fn pick_account_for_upload(
    strategy: RoutingStrategy,
    required_bytes: i64,
    accounts: &[GDriveAccountRecord],
    last_routed_account_id: Option<i64>,
) -> Result<&GDriveAccountRecord, AppError> {
    let mut eligible: Vec<&GDriveAccountRecord> = accounts
        .iter()
        .filter(|a| has_capacity(a, required_bytes))
        .collect();

    if eligible.is_empty() {
        return Err(AppError::BadRequest(
            "No connected Google Drive account has sufficient free quota".to_string(),
        ));
    }

    // Ensure canonical ordering by priority_order ASC, id ASC
    eligible.sort_by_key(|a| (a.priority_order, a.id));

    match strategy {
        RoutingStrategy::PriorityOrder => Ok(eligible[0]),
        RoutingStrategy::MostAvailable => {
            let best = eligible
                .into_iter()
                .max_by_key(|a| available_bytes(a).unwrap_or(i64::MAX))
                .ok_or_else(|| AppError::Internal("Empty eligible list".to_string()))?;
            Ok(best)
        }
        RoutingStrategy::RoundRobin => {
            if let Some(last_id) = last_routed_account_id {
                if let Some(pos) = eligible.iter().position(|a| a.id == last_id) {
                    let next_idx = (pos + 1) % eligible.len();
                    return Ok(eligible[next_idx]);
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

    fn mk_acc(id: i64, limit: i64, usage: i64, priority: i64, enabled: bool) -> GDriveAccountRecord {
        GDriveAccountRecord {
            id,
            email: format!("acct{id}@gmail.com"),
            display_name: format!("Account {id}"),
            avatar_url: String::new(),
            root_folder_id: format!("root_{id}"),
            quota_limit_bytes: limit,
            quota_usage_bytes: usage,
            quota_drive_bytes: usage,
            quota_trash_bytes: 0,
            priority_order: priority,
            enabled,
            status: "healthy".to_string(),
            last_error: None,
            last_synced_at: None,
            created_at: String::new(),
        }
    }

    #[test]
    fn most_available_picks_account_with_highest_free_space() {
        let accounts = vec![
            mk_acc(1, 15_000, 12_000, 1, true), // 3,000 free
            mk_acc(2, 15_000, 2_000, 2, true),  // 13,000 free
            mk_acc(3, 15_000, 14_800, 3, true), // 200 free
        ];
        let picked = pick_account_for_upload(RoutingStrategy::MostAvailable, 1_000, &accounts, None).unwrap();
        assert_eq!(picked.id, 2);
    }

    #[test]
    fn round_robin_cycles_across_accounts_with_space() {
        let accounts = vec![
            mk_acc(1, 10_000, 2_000, 1, true),
            mk_acc(2, 10_000, 9_500, 2, true), // too small for 1000
            mk_acc(3, 10_000, 3_000, 3, true),
        ];
        let first = pick_account_for_upload(RoutingStrategy::RoundRobin, 1_000, &accounts, None).unwrap();
        assert_eq!(first.id, 1);
        let second = pick_account_for_upload(RoutingStrategy::RoundRobin, 1_000, &accounts, Some(1)).unwrap();
        assert_eq!(second.id, 3);
        let third = pick_account_for_upload(RoutingStrategy::RoundRobin, 1_000, &accounts, Some(3)).unwrap();
        assert_eq!(third.id, 1);
    }

    #[test]
    fn priority_order_spills_over_when_primary_account_is_full() {
        let accounts = vec![
            mk_acc(10, 10_000, 9_800, 1, true), // only 200 free -> cannot fit 500
            mk_acc(20, 10_000, 5_000, 2, true), // 5000 free -> spillover target
            mk_acc(30, 10_000, 1_000, 3, true),
        ];
        let picked = pick_account_for_upload(RoutingStrategy::PriorityOrder, 500, &accounts, None).unwrap();
        assert_eq!(picked.id, 20);
    }

    #[test]
    fn unlimited_workspace_account_is_always_eligible() {
        let accounts = vec![
            mk_acc(1, 15_000, 14_999, 1, true),
            mk_acc(2, 0, 50_000, 2, true), // unlimited (limit == 0)
        ];
        let picked = pick_account_for_upload(RoutingStrategy::MostAvailable, 1_000_000, &accounts, None).unwrap();
        assert_eq!(picked.id, 2);
    }
}
