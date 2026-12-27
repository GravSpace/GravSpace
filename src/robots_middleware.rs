use axum::{
    extract::Request,
    http::{HeaderName, HeaderValue},
    middleware::Next,
    response::Response,
};

const X_ROBOTS_TAG: HeaderName = HeaderName::from_static("x-robots-tag");
const NOINDEX_NOFOLLOW: HeaderValue = HeaderValue::from_static("noindex, nofollow");

/// Adds `X-Robots-Tag: noindex, nofollow` to all admin/API responses unless already set.
pub async fn admin_noindex_header(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    insert_noindex_if_absent(&mut response);
    response
}

/// Adds `X-Robots-Tag: noindex, nofollow` to S3 API responses except hosted `/website/` buckets.
pub async fn s3_noindex_header(request: Request, next: Next) -> Response {
    let is_website = is_s3_website_path(request.uri().path());
    let mut response = next.run(request).await;
    if !is_website {
        insert_noindex_if_absent(&mut response);
    }
    response
}

fn is_s3_website_path(path: &str) -> bool {
    path.starts_with("/website/")
}

fn insert_noindex_if_absent(response: &mut Response) {
    if !response.headers().contains_key(&X_ROBOTS_TAG) {
        response.headers_mut().insert(X_ROBOTS_TAG, NOINDEX_NOFOLLOW);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::StatusCode, middleware, routing::get, Router};
    use tower::ServiceExt;

    #[tokio::test]
    async fn admin_middleware_sets_noindex_header() {
        let app = Router::new()
            .route("/health", get(|| async { "ok" }))
            .layer(middleware::from_fn(admin_noindex_header));

        let resp = app
            .oneshot(Request::builder().uri("/health").body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(resp.headers().get("x-robots-tag").unwrap(), "noindex, nofollow");
    }

    #[tokio::test]
    async fn s3_middleware_sets_noindex_on_api_paths() {
        let app = Router::new()
            .route("/bucket/key", get(|| async { "data" }))
            .layer(middleware::from_fn(s3_noindex_header));

        let resp = app
            .oneshot(
                Request::builder()
                    .uri("/bucket/key")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(resp.headers().get("x-robots-tag").unwrap(), "noindex, nofollow");
    }

    #[tokio::test]
    async fn s3_middleware_skips_hosted_website_paths() {
        let app = Router::new()
            .route("/website/demo", get(|| async { "<html></html>" }))
            .layer(middleware::from_fn(s3_noindex_header));

        let resp = app
            .oneshot(
                Request::builder()
                    .uri("/website/demo")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert!(resp.headers().get("x-robots-tag").is_none());
    }
}
