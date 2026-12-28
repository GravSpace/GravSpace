use crate::error::{AppError, DbError};
use turso::Connection;

/// Adds `column` to `table` if absent, rebuilding the table without `ALTER TABLE`
/// when it contains `AUTOINCREMENT` or table-level `UNIQUE(...)` constraints.
/// Workaround for `turso_core` 0.4.4 `BTreeTable::to_sql()` dropping those clauses
/// during `ALTER TABLE ... ADD COLUMN` and leaving orphan `sqlite_autoindex_*` rows.
pub(crate) async fn ensure_column_exists(
    conn: &Connection,
    table: &str,
    column: &str,
    col_def: &str,
) -> Result<(), AppError> {
    let cols = table_columns(conn, table).await?;
    if cols.is_empty() || cols.iter().any(|c| c.eq_ignore_ascii_case(column)) {
        return Ok(());
    }

    let create_sql = table_create_sql(conn, table).await?;
    if let Some(sql) = create_sql.as_deref().filter(|s| needs_safe_rebuild(s)) {
        rebuild_table_with_column(conn, table, sql, &cols, column, col_def).await
    } else {
        let alter_sql = format!("ALTER TABLE {table} ADD COLUMN {column} {col_def};");
        exec_sql(conn, &alter_sql, "ALTER TABLE").await
    }
}

async fn exec_sql(conn: &Connection, sql: &str, ctx: &str) -> Result<(), AppError> {
    conn.execute(sql, ())
        .await
        .map(|_| ())
        .map_err(|e| DbError::Query(format!("{ctx} failed: {e}")).into())
}

async fn table_columns(conn: &Connection, table: &str) -> Result<Vec<String>, AppError> {
    let pragma_sql = format!("PRAGMA table_info({table});");
    let mut rows = conn
        .query(&pragma_sql, ())
        .await
        .map_err(|e| DbError::Query(format!("PRAGMA table_info({table}) failed: {e}")))?;
    let mut cols = Vec::new();
    while let Some(row) = rows
        .next()
        .await
        .map_err(|e| DbError::Query(format!("Reading table_info({table}) failed: {e}")))?
    {
        if let Ok(name) = row.get::<String>(1) {
            cols.push(name);
        }
    }
    Ok(cols)
}

async fn table_create_sql(conn: &Connection, table: &str) -> Result<Option<String>, AppError> {
    let mut rows = conn
        .query(
            "SELECT sql FROM sqlite_schema WHERE type = 'table' AND name = ?1;",
            [table],
        )
        .await
        .map_err(|e| DbError::Query(format!("Reading sqlite_schema for {table} failed: {e}")))?;
    if let Some(row) = rows
        .next()
        .await
        .map_err(|e| DbError::Query(format!("Reading sqlite_schema row for {table} failed: {e}")))?
    {
        return Ok(row.get::<String>(0).ok());
    }
    Ok(None)
}

async fn table_index_sqls(conn: &Connection, table: &str) -> Result<Vec<String>, AppError> {
    let mut rows = conn
        .query(
            "SELECT sql FROM sqlite_schema WHERE type = 'index' AND tbl_name = ?1 AND sql IS NOT NULL;",
            [table],
        )
        .await
        .map_err(|e| DbError::Query(format!("Reading indexes for {table} failed: {e}")))?;
    let mut out = Vec::new();
    while let Some(row) = rows
        .next()
        .await
        .map_err(|e| DbError::Query(format!("Reading index row for {table} failed: {e}")))?
    {
        if let Ok(sql) = row.get::<String>(0) {
            out.push(sql);
        }
    }
    Ok(out)
}

async fn read_sequence_value(conn: &Connection, table: &str) -> Option<i64> {
    let mut rows = conn
        .query("SELECT seq FROM sqlite_sequence WHERE name = ?1;", [table])
        .await
        .ok()?;
    rows.next().await.ok()??.get::<i64>(0).ok()
}

async fn rebuild_table_with_column(
    conn: &Connection,
    table: &str,
    create_sql: &str,
    old_cols: &[String],
    column: &str,
    col_def: &str,
) -> Result<(), AppError> {
    let indexes = table_index_sqls(conn, table).await?;
    let prev_seq = if has_autoincrement(create_sql) {
        read_sequence_value(conn, table).await
    } else {
        None
    };

    let tmp_table = format!("{table}__alter_tmp");
    let new_sql = splice_column_def(create_sql, column, col_def)?;
    let tmp_sql = rewrite_create_table_name(&new_sql, table, &tmp_table)?;
    let col_list = old_cols.join(", ");

    exec_sql(conn, "BEGIN IMMEDIATE;", "BEGIN IMMEDIATE").await?;
    let result = async {
        exec_sql(conn, &format!("DROP TABLE IF EXISTS {tmp_table};"), "drop tmp").await?;
        exec_sql(conn, &tmp_sql, "create tmp").await?;
        let copy_to_tmp =
            format!("INSERT INTO {tmp_table} ({col_list}) SELECT {col_list} FROM {table};");
        exec_sql(conn, &copy_to_tmp, "copy to tmp").await?;
        exec_sql(conn, &format!("DROP TABLE {table};"), "drop orig").await?;
        exec_sql(conn, &new_sql, "create rebuilt").await?;
        let copy_back =
            format!("INSERT INTO {table} ({col_list}) SELECT {col_list} FROM {tmp_table};");
        exec_sql(conn, &copy_back, "copy back").await?;
        exec_sql(conn, &format!("DROP TABLE {tmp_table};"), "cleanup tmp").await?;
        for idx_sql in &indexes {
            exec_sql(conn, idx_sql, "restore index").await?;
        }
        if let Some(seq) = prev_seq {
            restore_sequence_value(conn, table, seq).await?;
        }
        Ok::<(), AppError>(())
    }
    .await;

    match result {
        Ok(()) => exec_sql(conn, "COMMIT;", "COMMIT").await,
        Err(err) => {
            let _ = conn.execute("ROLLBACK;", ()).await;
            Err(err)
        }
    }
}

async fn restore_sequence_value(conn: &Connection, table: &str, seq: i64) -> Result<(), AppError> {
    if read_sequence_value(conn, table).await.is_some() {
        conn.execute(
            "UPDATE sqlite_sequence SET seq = MAX(seq, ?1) WHERE name = ?2;",
            turso::params![seq, table],
        )
        .await
        .map_err(|e| DbError::Query(format!("update sqlite_sequence failed: {e}")))?;
    } else {
        conn.execute(
            "INSERT INTO sqlite_sequence (name, seq) VALUES (?1, ?2);",
            turso::params![table, seq],
        )
        .await
        .map_err(|e| DbError::Query(format!("insert sqlite_sequence failed: {e}")))?;
    }
    Ok(())
}

fn has_autoincrement(create_sql: &str) -> bool {
    create_sql.to_ascii_uppercase().contains("AUTOINCREMENT")
}

fn needs_safe_rebuild(create_sql: &str) -> bool {
    has_autoincrement(create_sql) || scan_table_layout(create_sql).is_some_and(|l| l.has_unique_or_check)
}

struct TableLayout {
    constraint_pos: Option<usize>,
    close_paren: usize,
    has_unique_or_check: bool,
}

fn scan_table_layout(sql: &str) -> Option<TableLayout> {
    let bytes = sql.as_bytes();
    let mut depth = 0usize;
    let mut in_quote = false;
    let mut item_start: Option<usize> = None;
    let mut constraint_pos: Option<usize> = None;
    let mut has_unique_or_check = false;
    let mut i = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        if in_quote {
            if b == b'\'' {
                if bytes.get(i + 1) == Some(&b'\'') {
                    i += 1;
                } else {
                    in_quote = false;
                }
            }
            i += 1;
            continue;
        }
        match b {
            b'\'' => in_quote = true,
            b'(' => {
                depth += 1;
                if depth == 1 {
                    item_start = Some(i + 1);
                }
            }
            b',' if depth == 1 => {
                if let Some(start) = item_start {
                    inspect_item(sql, start, i, &mut constraint_pos, &mut has_unique_or_check);
                }
                item_start = Some(i + 1);
            }
            b')' if depth == 1 => {
                if let Some(start) = item_start {
                    inspect_item(sql, start, i, &mut constraint_pos, &mut has_unique_or_check);
                }
                return Some(TableLayout {
                    constraint_pos,
                    close_paren: i,
                    has_unique_or_check,
                });
            }
            b')' if depth > 1 => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    None
}

fn inspect_item(
    sql: &str,
    start: usize,
    end: usize,
    constraint_pos: &mut Option<usize>,
    has_unique_or_check: &mut bool,
) {
    let raw = &sql[start..end];
    let trimmed = raw.trim_start();
    let offset = start + (raw.len() - trimmed.len());
    let upper = trimmed.to_ascii_uppercase();
    let is_unique_or_check = starts_with_paren_keyword(&upper, "UNIQUE")
        || starts_with_paren_keyword(&upper, "CHECK");
    let is_constraint = is_unique_or_check
        || starts_with_keyword(&upper, "FOREIGN KEY")
        || starts_with_keyword(&upper, "PRIMARY KEY")
        || upper.starts_with("CONSTRAINT ");
    if is_unique_or_check {
        *has_unique_or_check = true;
    }
    if is_constraint && constraint_pos.is_none() {
        *constraint_pos = Some(offset);
    }
}

fn starts_with_paren_keyword(upper: &str, kw: &str) -> bool {
    upper
        .strip_prefix(kw)
        .is_some_and(|rest| rest.trim_start().starts_with('('))
}

fn starts_with_keyword(upper: &str, kw: &str) -> bool {
    upper
        .strip_prefix(kw)
        .is_some_and(|rest| rest.starts_with('(') || rest.starts_with(char::is_whitespace))
}

fn splice_column_def(create_sql: &str, column: &str, col_def: &str) -> Result<String, AppError> {
    let layout = scan_table_layout(create_sql)
        .ok_or_else(|| DbError::Query(format!("Cannot parse CREATE TABLE SQL: {create_sql}")))?;
    let mut out = String::with_capacity(create_sql.len() + column.len() + col_def.len() + 8);
    if let Some(pos) = layout.constraint_pos {
        out.push_str(&create_sql[..pos]);
        out.push_str(&format!("{column} {col_def}, "));
        out.push_str(&create_sql[pos..]);
    } else {
        let before = create_sql[..layout.close_paren].trim_end();
        out.push_str(before);
        out.push_str(&format!(", {column} {col_def}"));
        out.push_str(&create_sql[layout.close_paren..]);
    }
    Ok(out)
}

fn rewrite_create_table_name(
    create_sql: &str,
    table: &str,
    tmp_table: &str,
) -> Result<String, AppError> {
    let open = create_sql
        .find('(')
        .ok_or_else(|| DbError::Query(format!("Missing '(' in CREATE TABLE SQL: {create_sql}")))?;
    let header = &create_sql[..open];
    let idx = header
        .to_ascii_lowercase()
        .rfind(&table.to_ascii_lowercase())
        .ok_or_else(|| DbError::Query(format!("Table name '{table}' not found in SQL header")))?;
    let mut out = String::with_capacity(create_sql.len() + tmp_table.len());
    out.push_str(&create_sql[..idx]);
    out.push_str(tmp_table);
    out.push_str(&create_sql[idx + table.len()..]);
    Ok(out)
}

#[cfg(test)]
#[path = "schema_alter_tests.rs"]
mod tests;
