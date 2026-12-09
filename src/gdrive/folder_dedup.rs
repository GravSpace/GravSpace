use crate::error::AppError;
use crate::gdrive::client::DRIVE_API_BASE;
use serde::Deserialize;
use std::collections::BTreeMap;

const FOLDER_MIME: &str = "application/vnd.google-apps.folder";

#[derive(Debug, Clone, Deserialize)]
struct DriveChildApi {
    id: String,
    name: String,
    #[serde(rename = "mimeType")]
    mime_type: Option<String>,
    #[serde(rename = "modifiedTime")]
    modified_time: Option<String>,
}

#[derive(Deserialize)]
struct DriveChildListResp {
    #[serde(rename = "nextPageToken")]
    next_page_token: Option<String>,
    files: Option<Vec<DriveChildApi>>,
}

#[derive(Debug, Clone)]
struct ChildEntry {
    id: String,
    name: String,
    is_folder: bool,
    modified_time: String,
}

fn escape_query_literal(val: &str) -> String {
    val.replace('\\', "\\\\").replace('\'', "\\'")
}

async fn list_direct_children(
    api_base: &str,
    http: &reqwest::Client,
    token: &str,
    parent_id: &str,
) -> Result<Vec<ChildEntry>, AppError> {
    let mut out = Vec::new();
    let mut page_token: Option<String> = None;
    let escaped_parent = escape_query_literal(parent_id);
    let q = format!("'{escaped_parent}' in parents and trashed = false");

    loop {
        let mut req = http
            .get(format!("{api_base}/files"))
            .bearer_auth(token)
            .query(&[
                ("q", q.as_str()),
                ("fields", "nextPageToken,files(id,name,mimeType,modifiedTime)"),
                ("pageSize", "200"),
            ]);
        if let Some(ref pt) = page_token {
            req = req.query(&[("pageToken", pt.as_str())]);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("Google Drive list children failed: {e}")))?;
        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AppError::Internal(format!(
                "Google Drive list children error: {body}"
            )));
        }
        let parsed: DriveChildListResp = resp
            .json()
            .await
            .map_err(|e| AppError::Internal(format!("Invalid Drive child list JSON: {e}")))?;

        for f in parsed.files.unwrap_or_default() {
            out.push(ChildEntry {
                id: f.id,
                name: f.name,
                is_folder: f.mime_type.as_deref() == Some(FOLDER_MIME),
                modified_time: f.modified_time.unwrap_or_default(),
            });
        }
        match parsed.next_page_token {
            Some(pt) if !pt.is_empty() => page_token = Some(pt),
            _ => break,
        }
    }
    Ok(out)
}

async fn reparent_drive_item(
    api_base: &str,
    http: &reqwest::Client,
    token: &str,
    item_id: &str,
    add_parent_id: &str,
    remove_parent_id: &str,
) -> Result<(), AppError> {
    let resp = http
        .patch(format!("{api_base}/files/{item_id}"))
        .bearer_auth(token)
        .query(&[
            ("addParents", add_parent_id),
            ("removeParents", remove_parent_id),
            ("fields", "id"),
        ])
        .json(&serde_json::json!({}))
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Google Drive reparent failed: {e}")))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Internal(format!(
            "Google Drive reparent error for '{item_id}': {body}"
        )));
    }
    Ok(())
}

async fn delete_empty_drive_folder(
    api_base: &str,
    http: &reqwest::Client,
    token: &str,
    folder_id: &str,
) -> Result<(), AppError> {
    let resp = http
        .delete(format!("{api_base}/files/{folder_id}"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Google Drive folder delete failed: {e}")))?;
    if !resp.status().is_success() && resp.status().as_u16() != 404 {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Internal(format!(
            "Google Drive folder delete error for '{folder_id}': {body}"
        )));
    }
    Ok(())
}

/// Consolidates duplicate sibling folders under `root_folder_id`, moving children to the oldest folder before removing empty duplicates.
pub async fn consolidate_duplicate_folders(
    http: &reqwest::Client,
    token: &str,
    root_folder_id: &str,
) -> Result<usize, AppError> {
    consolidate_at_base(DRIVE_API_BASE, http, token, root_folder_id).await
}

pub async fn consolidate_at_base(
    api_base: &str,
    http: &reqwest::Client,
    token: &str,
    root_folder_id: &str,
) -> Result<usize, AppError> {
    let mut queue = vec![root_folder_id.to_string()];
    let mut removed = 0usize;

    while let Some(parent_id) = queue.pop() {
        let children = list_direct_children(api_base, http, token, &parent_id).await?;
        let mut folders_by_name: BTreeMap<String, Vec<ChildEntry>> = BTreeMap::new();
        for child in children {
            if child.is_folder {
                folders_by_name
                    .entry(child.name.clone())
                    .or_default()
                    .push(child);
            }
        }

        for (_, mut group) in folders_by_name {
            group.sort_by(|a, b| {
                (a.modified_time.is_empty(), &a.modified_time, &a.id)
                    .cmp(&(b.modified_time.is_empty(), &b.modified_time, &b.id))
            });
            let canonical_id = group[0].id.clone();

            for dup in group.into_iter().skip(1) {
                let dup_children = list_direct_children(api_base, http, token, &dup.id).await?;
                for ch in dup_children {
                    reparent_drive_item(api_base, http, token, &ch.id, &canonical_id, &dup.id)
                        .await?;
                }
                let remaining = list_direct_children(api_base, http, token, &dup.id).await?;
                if remaining.is_empty() {
                    delete_empty_drive_folder(api_base, http, token, &dup.id).await?;
                    removed += 1;
                }
            }
            queue.push(canonical_id);
        }
    }

    Ok(removed)
}
