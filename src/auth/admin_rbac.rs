use crate::auth::middleware::AuthContext;
use crate::auth::policy::{evaluate_policies, Policy};
use crate::error::AppError;
use crate::storage::FileStorage;
use axum::{
    extract::{Request, State},
    http::Method,
    middleware::Next,
    response::Response,
};

pub const ALL_ADMIN_ACTIONS: &[&str] = &[
    "admin:stats",
    "admin:audit",
    "admin:users",
    "admin:policies",
    "admin:settings",
    "admin:vault",
    "admin:presign",
    "admin:explorer",
    "admin:gdrive",
    "admin:telegram",
];

fn normalize_admin_subpath(path: &str) -> &str {
    let trimmed = path
        .strip_prefix("/api/admin")
        .or_else(|| path.strip_prefix("/admin"))
        .unwrap_or(path);
    if trimmed.is_empty() {
        "/"
    } else {
        trimmed
    }
}

/// Maps an IAM/admin console request path & HTTP method to its canonical `admin:<scope>` action.
pub fn required_admin_action(_method: &Method, path: &str) -> &'static str {
    let sub = normalize_admin_subpath(path);
    if sub == "/stats"
        || sub.starts_with("/analytics/")
        || sub == "/system/network"
        || sub == "/system/database-stats"
    {
        "admin:stats"
    } else if sub == "/audit-logs" {
        "admin:audit"
    } else if sub == "/settings" || sub == "/system/db-checkpoint" {
        "admin:settings"
    } else if sub == "/users" || sub.starts_with("/users/") {
        "admin:users"
    } else if sub == "/policies" || sub.starts_with("/policies/") {
        "admin:policies"
    } else if sub == "/vault" || sub.starts_with("/vault/") {
        "admin:vault"
    } else if sub == "/presign" {
        "admin:presign"
    } else if sub == "/s3-explorer" || sub.starts_with("/s3-explorer/") {
        "admin:explorer"
    } else if sub == "/gdrive" || sub.starts_with("/gdrive/") {
        "admin:gdrive"
    } else if sub == "/telegram" || sub.starts_with("/telegram/") {
        "admin:telegram"
    } else {
        "admin:*"
    }
}

pub async fn load_user_policies(
    storage: &FileStorage,
    username: &str,
) -> Result<Vec<Policy>, AppError> {
    let conn = storage.db.conn()?;
    let records = crate::db::policies::list_user_policies(&conn, username).await?;
    let mut parsed = Vec::with_capacity(records.len());
    for rec in records {
        if let Ok(mut policy) = serde_json::from_str::<Policy>(&rec.data) {
            if policy.name.is_empty() {
                policy.name = rec.name;
            }
            parsed.push(policy);
        }
    }
    Ok(parsed)
}

/// Evaluates whether a set of parsed IAM policies grants the given `admin:*` action.
/// Uses the action itself (e.g. `"admin:stats"`) as the canonical resource so `Resource: "*"`
/// and `Resource: "admin:*"` match while S3-only `"arn:aws:s3:::*"` policies do not accidentally
/// unlock admin console endpoints.
pub fn policies_allow_admin(policies: &[Policy], action: &str) -> bool {
    evaluate_policies(policies, action, action)
}

pub async fn has_admin_permission(
    storage: &FileStorage,
    username: &str,
    action: &str,
) -> Result<bool, AppError> {
    if username == "admin" {
        return Ok(true);
    }
    let policies = load_user_policies(storage, username).await?;
    Ok(policies_allow_admin(&policies, action))
}

pub async fn granted_admin_permissions(
    storage: &FileStorage,
    username: &str,
) -> Result<Vec<&'static str>, AppError> {
    if username == "admin" {
        return Ok(ALL_ADMIN_ACTIONS.to_vec());
    }
    let policies = load_user_policies(storage, username).await?;
    Ok(ALL_ADMIN_ACTIONS
        .iter()
        .copied()
        .filter(|action| policies_allow_admin(&policies, action))
        .collect())
}

/// Middleware enforcing policy-based admin permissions across IAM/console routes.
pub async fn admin_rbac_middleware(
    State(storage): State<FileStorage>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let username = request
        .extensions()
        .get::<AuthContext>()
        .map(|ctx| ctx.username.clone());

    let Some(username) = username else {
        return Err(AppError::Forbidden(
            "Administrator access required".to_string(),
        ));
    };

    let action = required_admin_action(request.method(), request.uri().path());
    if has_admin_permission(&storage, &username, action).await? {
        return Ok(next.run(request).await);
    }

    Err(AppError::Forbidden(format!(
        "Administrator access required ({action})"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::AuditLogger;
    use crate::auth::jwt::create_jwt;
    use crate::auth::policy::Statement;
    use crate::MemoryCache;
    use crate::config::Config;
    use crate::db::{self, Database};
    use axum::body::Body;
    use axum::http::{header, Request as HttpRequest, StatusCode};
    use std::sync::Arc;
    use tower::ServiceExt;

    #[test]
    fn maps_admin_routes_to_expected_actions() {
        assert_eq!(required_admin_action(&Method::GET, "/stats"), "admin:stats");
        assert_eq!(
            required_admin_action(&Method::GET, "/api/admin/stats"),
            "admin:stats"
        );
        assert_eq!(
            required_admin_action(&Method::GET, "/analytics/storage"),
            "admin:stats"
        );
        assert_eq!(
            required_admin_action(&Method::GET, "/audit-logs"),
            "admin:audit"
        );
        assert_eq!(required_admin_action(&Method::POST, "/users"), "admin:users");
        assert_eq!(
            required_admin_action(&Method::POST, "/users/alwan/policies/attach"),
            "admin:users"
        );
        assert_eq!(
            required_admin_action(&Method::GET, "/policies"),
            "admin:policies"
        );
        assert_eq!(
            required_admin_action(&Method::GET, "/vault/secrets"),
            "admin:vault"
        );
        assert_eq!(
            required_admin_action(&Method::POST, "/settings"),
            "admin:settings"
        );
    }

    #[test]
    fn s3_only_policy_does_not_grant_admin_routes_and_deny_wins() {
        let s3_only = vec![Policy {
            name: "S3Only".to_string(),
            version: None,
            statement: vec![Statement {
                effect: "Allow".to_string(),
                action: vec!["s3:*".to_string()],
                resource: vec!["*".to_string()],
            }],
        }];
        assert!(!policies_allow_admin(&s3_only, "admin:stats"));

        let stats_reader = vec![Policy {
            name: "StatsReader".to_string(),
            version: None,
            statement: vec![Statement {
                effect: "Allow".to_string(),
                action: vec!["admin:stats".to_string()],
                resource: vec!["*".to_string()],
            }],
        }];
        assert!(policies_allow_admin(&stats_reader, "admin:stats"));
        assert!(!policies_allow_admin(&stats_reader, "admin:users"));

        let admin_with_deny = vec![Policy {
            name: "AdminExceptUsers".to_string(),
            version: None,
            statement: vec![
                Statement {
                    effect: "Allow".to_string(),
                    action: vec!["admin:*".to_string()],
                    resource: vec!["*".to_string()],
                },
                Statement {
                    effect: "Deny".to_string(),
                    action: vec!["admin:users".to_string()],
                    resource: vec!["*".to_string()],
                },
            ],
        }];
        assert!(policies_allow_admin(&admin_with_deny, "admin:stats"));
        assert!(!policies_allow_admin(&admin_with_deny, "admin:users"));
    }

    #[tokio::test]
    async fn attach_policy_accepts_template_name_and_grants_non_admin_stats_access() {
        let tmp = std::env::temp_dir().join(format!("grav_rbac_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();

        let turso = Database::open_turso(tmp.join("turso.db").to_str().unwrap())
            .await
            .unwrap();
        let vault = Database::open_vault(tmp.join("vault.db").to_str().unwrap())
            .await
            .unwrap();
        let fed = Database::open_federation(tmp.join("fed.db").to_str().unwrap())
            .await
            .unwrap();
        let mut cfg = Config::load();
        cfg.redis_url = None;
        let cfg = Arc::new(cfg);

        let audit = Arc::new(AuditLogger::new(tmp.join("audit.log"), turso.clone()));
        let storage = FileStorage::new(
            tmp.join("data"),
            turso.clone(),
            vault,
            fed,
            Arc::new(MemoryCache::default()),
            cfg.clone(),
            Some(audit.clone()),
        );

        {
            let conn = turso.conn().unwrap();
            db::users::upsert_user(&conn, "alwan", "hash").await.unwrap();
            let stats_policy = serde_json::json!({
                "Version": "2012-10-17",
                "Statement": [{
                    "Effect": "Allow",
                    "Action": ["admin:stats", "admin:audit"],
                    "Resource": ["*"]
                }]
            });
            db::policies::upsert_global_policy(
                &conn,
                "AdminAnalyticsReadOnly",
                &stats_policy.to_string(),
            )
            .await
            .unwrap();
        }

        let app = crate::admin::routes::admin_router(storage, cfg.clone(), audit);
        let admin_jwt = create_jwt("admin", &cfg.jwt_secret).unwrap();
        let alwan_jwt = create_jwt("alwan", &cfg.jwt_secret).unwrap();

        // Before policy attach: alwan gets 403 on /api/admin/stats, 200 on /api/admin/auth/session
        let stats_before = app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method("GET")
                    .uri("/api/admin/stats")
                    .header(header::AUTHORIZATION, format!("Bearer {alwan_jwt}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(stats_before.status(), StatusCode::FORBIDDEN);

        let session_req = app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method("GET")
                    .uri("/api/admin/auth/session")
                    .header(header::AUTHORIZATION, format!("Bearer {alwan_jwt}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(session_req.status(), StatusCode::OK);

        // Attach via camelCase `templateName` (matching previous frontend bug payload)
        let attach_resp = app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/admin/users/alwan/policies/attach")
                    .header(header::AUTHORIZATION, format!("Bearer {admin_jwt}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"templateName":"AdminAnalyticsReadOnly"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(attach_resp.status(), StatusCode::OK);

        // Unknown global policy returns 404 Not Found
        let missing_attach = app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/admin/users/alwan/policies/attach")
                    .header(header::AUTHORIZATION, format!("Bearer {admin_jwt}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"policy_name":"DoesNotExist"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing_attach.status(), StatusCode::NOT_FOUND);

        // After attach: alwan can access /api/admin/stats and /api/admin/audit-logs, still 403 on /users
        let stats_after = app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method("GET")
                    .uri("/api/admin/stats")
                    .header(header::AUTHORIZATION, format!("Bearer {alwan_jwt}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(stats_after.status(), StatusCode::OK);

        let users_denied = app
            .oneshot(
                HttpRequest::builder()
                    .method("GET")
                    .uri("/api/admin/users")
                    .header(header::AUTHORIZATION, format!("Bearer {alwan_jwt}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(users_denied.status(), StatusCode::FORBIDDEN);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
