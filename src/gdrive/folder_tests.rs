use super::folder_dedup::consolidate_at_base;
use super::folder_registry::ensure_account_folder_at_base;
use axum::extract::{Path, Query, State};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;

#[derive(Clone)]
struct MockNode {
    id: String,
    name: String,
    mime_type: String,
    parent_id: String,
    modified_time: String,
}

#[derive(Clone, Default)]
struct MockDriveState {
    nodes: Arc<Mutex<Vec<MockNode>>>,
    post_count: Arc<AtomicUsize>,
    next_id: Arc<AtomicUsize>,
}

#[derive(Deserialize)]
struct ListQ {
    q: Option<String>,
}

#[derive(Deserialize)]
struct PatchQ {
    #[serde(rename = "addParents")]
    add_parents: String,
    #[serde(rename = "removeParents")]
    remove_parents: String,
}

async fn mock_list(State(st): State<MockDriveState>, Query(q): Query<ListQ>) -> Json<Value> {
    let query = q.q.unwrap_or_default();
    let nodes = st.nodes.lock().unwrap();
    let mut matched: Vec<Value> = nodes
        .iter()
        .filter(|n| {
            let parent_match = query.contains(&format!("'{}' in parents", n.parent_id));
            let name_match = if let Some(rest) = query.split("name = '").nth(1) {
                let target = rest.split('\'').next().unwrap_or("");
                n.name == target
            } else {
                true
            };
            let folder_match = !query.contains("mimeType = 'application/vnd.google-apps.folder'")
                || n.mime_type == "application/vnd.google-apps.folder";
            parent_match && name_match && folder_match
        })
        .map(|n| {
            json!({
                "id": n.id,
                "name": n.name,
                "mimeType": n.mime_type,
                "modifiedTime": n.modified_time,
            })
        })
        .collect();
    if query.contains("name = ") {
        matched.truncate(10);
    }
    Json(json!({ "files": matched }))
}

async fn mock_create(
    State(st): State<MockDriveState>,
    Json(body): Json<Value>,
) -> Json<Value> {
    st.post_count.fetch_add(1, Ordering::SeqCst);
    let seq = st.next_id.fetch_add(1, Ordering::SeqCst) + 1;
    let id = format!("created_{seq}");
    let name = body["name"].as_str().unwrap_or("").to_string();
    let parent = body["parents"][0].as_str().unwrap_or("").to_string();
    let mime = body["mimeType"]
        .as_str()
        .unwrap_or("application/vnd.google-apps.folder")
        .to_string();
    st.nodes.lock().unwrap().push(MockNode {
        id: id.clone(),
        name,
        mime_type: mime,
        parent_id: parent,
        modified_time: format!("2026-12-09T00:00:{seq:02}Z"),
    });
    Json(json!({ "id": id }))
}

async fn mock_patch(
    State(st): State<MockDriveState>,
    Path(id): Path<String>,
    Query(q): Query<PatchQ>,
) -> Json<Value> {
    let mut nodes = st.nodes.lock().unwrap();
    if let Some(n) = nodes.iter_mut().find(|n| n.id == id && n.parent_id == q.remove_parents) {
        n.parent_id = q.add_parents;
    }
    Json(json!({ "id": id }))
}

async fn mock_delete(State(st): State<MockDriveState>, Path(id): Path<String>) -> Json<Value> {
    st.nodes.lock().unwrap().retain(|n| n.id != id);
    Json(json!({ "deleted": true }))
}

async fn spawn_mock_drive(initial: Vec<MockNode>) -> (String, MockDriveState) {
    let state = MockDriveState {
        nodes: Arc::new(Mutex::new(initial)),
        post_count: Arc::new(AtomicUsize::new(0)),
        next_id: Arc::new(AtomicUsize::new(0)),
    };
    let app = Router::new()
        .route("/files", get(mock_list).post(mock_create))
        .route("/files/{id}", patch(mock_patch).delete(mock_delete))
        .with_state(state.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (format!("http://{addr}"), state)
}

#[tokio::test]
async fn ensure_folder_serializes_concurrent_calls_single_post() {
    let (base, state) = spawn_mock_drive(vec![]).await;
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let mut handles = Vec::new();
    for _ in 0..6 {
        let b = base.clone();
        let c = http.clone();
        handles.push(tokio::spawn(async move {
            ensure_account_folder_at_base(&b, &c, "tok", 9901, "root_acc_1", "backups")
                .await
                .unwrap()
                .0
        }));
    }
    let mut ids = Vec::new();
    for h in handles {
        ids.push(h.await.unwrap());
    }
    assert!(ids.iter().all(|id| id == &ids[0]));
    assert_eq!(state.post_count.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn ensure_account_folder_isolates_root_across_accounts() {
    let (base1, _) = spawn_mock_drive(vec![MockNode {
        id: "root_folder_a".into(),
        name: "gDrive".into(),
        mime_type: "application/vnd.google-apps.folder".into(),
        parent_id: "root".into(),
        modified_time: "2026-12-08T00:00:00Z".into(),
    }])
    .await;
    let (base2, _) = spawn_mock_drive(vec![MockNode {
        id: "root_folder_b".into(),
        name: "gDrive".into(),
        mime_type: "application/vnd.google-apps.folder".into(),
        parent_id: "root".into(),
        modified_time: "2026-12-08T00:00:00Z".into(),
    }])
    .await;
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let (id_a, _) = ensure_account_folder_at_base(&base1, &http, "t1", 9902, "root", "gDrive")
        .await
        .unwrap();
    let (id_b, _) = ensure_account_folder_at_base(&base2, &http, "t2", 9903, "root", "gDrive")
        .await
        .unwrap();
    assert_eq!(id_a, "root_folder_a");
    assert_eq!(id_b, "root_folder_b");
}

#[tokio::test]
async fn consolidate_at_base_merges_duplicate_folders_and_nested_children() {
    let folder_mime = "application/vnd.google-apps.folder";
    let initial = vec![
        MockNode { id: "b1".into(), name: "backups".into(), mime_type: folder_mime.into(), parent_id: "root_g".into(), modified_time: "2026-12-08T13:13:01Z".into() },
        MockNode { id: "b2".into(), name: "backups".into(), mime_type: folder_mime.into(), parent_id: "root_g".into(), modified_time: "2026-12-08T13:13:02Z".into() },
        MockNode { id: "b3".into(), name: "backups".into(), mime_type: folder_mime.into(), parent_id: "root_g".into(), modified_time: "2026-12-08T13:13:03Z".into() },
        MockNode { id: "sub1".into(), name: "2026".into(), mime_type: folder_mime.into(), parent_id: "b1".into(), modified_time: "2026-12-08T13:13:04Z".into() },
        MockNode { id: "sub2".into(), name: "2026".into(), mime_type: folder_mime.into(), parent_id: "b2".into(), modified_time: "2026-12-08T13:13:05Z".into() },
        MockNode { id: "f1".into(), name: "a.zip".into(), mime_type: "application/zip".into(), parent_id: "sub1".into(), modified_time: "2026-12-08T13:13:06Z".into() },
        MockNode { id: "f2".into(), name: "b.zip".into(), mime_type: "application/zip".into(), parent_id: "sub2".into(), modified_time: "2026-12-08T13:13:07Z".into() },
        MockNode { id: "f3".into(), name: "c.zip".into(), mime_type: "application/zip".into(), parent_id: "b2".into(), modified_time: "2026-12-08T13:13:08Z".into() },
    ];
    let (base, state) = spawn_mock_drive(initial).await;
    let http = reqwest::Client::builder().no_proxy().build().unwrap();

    let removed = consolidate_at_base(&base, &http, "tok", "root_g").await.unwrap();
    assert_eq!(removed, 3);

    let nodes = state.nodes.lock().unwrap();
    let by_id: HashMap<&str, &MockNode> = nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    assert!(by_id.contains_key("b1"));
    assert!(!by_id.contains_key("b2"));
    assert!(!by_id.contains_key("b3"));
    assert!(by_id.contains_key("sub1"));
    assert!(!by_id.contains_key("sub2"));
    assert_eq!(by_id["f1"].parent_id, "sub1");
    assert_eq!(by_id["f2"].parent_id, "sub1");
    assert_eq!(by_id["f3"].parent_id, "b1");
}
