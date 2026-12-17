use sqlx::{Row, sqlite::SqlitePoolOptions};

use crate::config::Config;

use super::{apply_legacy_compatible_migrations, initialize_admin};

#[tokio::test]
async fn applies_the_legacy_schema_and_is_idempotent() {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();

    apply_legacy_compatible_migrations(&pool).await.unwrap();
    apply_legacy_compatible_migrations(&pool).await.unwrap();

    let users =
        sqlx::query("SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'users'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(users.get::<String, _>("name"), "users");
    let migration_count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM _mimotion_migrations")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(migration_count, 3);

    let calendar_mode =
        sqlx::query_scalar::<_, String>("SELECT calendar_mode FROM schedules LIMIT 1")
            .fetch_optional(&pool)
            .await;
    assert!(calendar_mode.is_ok());

    let due_index = sqlx::query(
        "SELECT name FROM sqlite_master WHERE type = 'index' AND name = 'schedules_due_idx'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(due_index.get::<String, _>("name"), "schedules_due_idx");
}

#[tokio::test]
async fn initialize_admin_does_not_recreate_default_admin_after_rename() {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    apply_legacy_compatible_migrations(&pool).await.unwrap();

    let config = Config {
        web_bind_address: "127.0.0.1:3000".parse().unwrap(),
        database_path: "data/test.db".into(),
        jwt_secret: "a".repeat(64),
        encryption_key: "b".repeat(64),
        admin_username: "admin".into(),
        admin_password: "password".into(),
    };

    initialize_admin(&config, &pool).await.unwrap();
    sqlx::query("UPDATE users SET username = 'renamed_admin' WHERE username = 'admin'")
        .execute(&pool)
        .await
        .unwrap();

    initialize_admin(&config, &pool).await.unwrap();

    let usernames = sqlx::query_scalar::<_, String>("SELECT username FROM users")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(usernames, vec!["renamed_admin".to_owned()]);
}
