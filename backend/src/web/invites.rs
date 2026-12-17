use std::sync::Arc;

use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::Response,
};
use serde::{Deserialize, Serialize};

use crate::{scheduling::cron, state::AppState, storage::models::InviteCodeRow, util::now_ms};

use super::common::{AdminUser, app_error, json_error, no_store};

#[derive(Debug, Deserialize)]
pub struct DeleteInviteQuery {
    code: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct InviteResponse {
    code: String,
    used_by: Option<String>,
    created_at: String,
}

pub async fn list(State(state): State<Arc<AppState>>, AdminUser(admin): AdminUser) -> Response {
    let rows = match sqlx::query_as::<_, InviteCodeRow>(
        "SELECT code, used_by, created_at FROM invite_codes WHERE created_by = ? ORDER BY created_at DESC, code DESC",
    )
    .bind(&admin.id)
    .fetch_all(&state.db)
    .await
    {
        Ok(rows) => rows,
        Err(error) => return app_error(error),
    };

    no_store(
        rows.into_iter()
            .map(|row| InviteResponse {
                code: row.code,
                used_by: row.used_by,
                created_at: cron::timestamp_to_iso_or_raw(row.created_at),
            })
            .collect::<Vec<_>>(),
    )
}

pub async fn create(State(state): State<Arc<AppState>>, AdminUser(admin): AdminUser) -> Response {
    let now = now_ms();
    for _ in 0..5 {
        let code = uuid::Uuid::new_v4().simple().to_string()[..8].to_ascii_uppercase();
        match sqlx::query(
            "INSERT INTO invite_codes (code, created_by, created_at) VALUES (?, ?, ?)",
        )
        .bind(&code)
        .bind(&admin.id)
        .bind(now)
        .execute(&state.db)
        .await
        {
            Ok(_) => return no_store(serde_json::json!({ "code": code })),
            Err(error)
                if error
                    .as_database_error()
                    .is_some_and(|db_error| db_error.is_unique_violation()) =>
            {
                continue;
            }
            Err(error) => return app_error(error),
        }
    }
    json_error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "邀请码生成冲突，请重试",
        "CODE_COLLISION",
    )
}

pub async fn delete(
    State(state): State<Arc<AppState>>,
    AdminUser(admin): AdminUser,
    Query(query): Query<DeleteInviteQuery>,
) -> Response {
    let Some(code) = query
        .code
        .map(|value| value.trim().to_ascii_uppercase())
        .filter(|value| !value.is_empty())
    else {
        return json_error(StatusCode::BAD_REQUEST, "缺少 code", "MISSING_CODE");
    };

    let deleted = match sqlx::query(
        "DELETE FROM invite_codes WHERE code = ? AND created_by = ? AND used_by IS NULL",
    )
    .bind(&code)
    .bind(&admin.id)
    .execute(&state.db)
    .await
    {
        Ok(result) => result.rows_affected(),
        Err(error) => return app_error(error),
    };
    if deleted == 1 {
        return no_store(serde_json::json!({ "success": true }));
    }

    match sqlx::query("SELECT 1 FROM invite_codes WHERE code = ? AND created_by = ? LIMIT 1")
        .bind(&code)
        .bind(&admin.id)
        .fetch_optional(&state.db)
        .await
    {
        Ok(Some(_)) => json_error(
            StatusCode::BAD_REQUEST,
            "只能删除未使用的邀请码",
            "CODE_ONLY_DELETE_UNUSED",
        ),
        Ok(None) => json_error(StatusCode::NOT_FOUND, "邀请码不存在", "CODE_NOT_FOUND"),
        Err(error) => app_error(error),
    }
}
