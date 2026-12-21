//! Whether a row is used by other records (M1-11, M1-12, decision 0013).
//!
//! A row is **used** when at least one row in any table refers to it
//! through a foreign key. The foreign keys are read from SQLite itself
//! (`pragma_foreign_key_list`), so tables added by later migrations, such
//! as official receipts or vouchers, are covered without changing this
//! code.

use std::collections::HashSet;

use rusqlite::Connection;

use crate::error::StorageResult;

/// `true` if any row in any table refers to row `id` of `table` through a
/// foreign key. `table` must be one of the app's own table names.
pub(crate) fn is_referenced(connection: &Connection, table: &str, id: i64) -> StorageResult<bool> {
    for (referencing, column) in foreign_keys_to(connection, table)? {
        let sql = format!(
            "SELECT EXISTS (SELECT 1 FROM {} WHERE {} = ?1)",
            quote_identifier(&referencing),
            quote_identifier(&column)
        );
        let used: bool = connection.query_row(&sql, [id], |row| row.get(0))?;
        if used {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Every id of `table` that some row refers to, read in one pass per
/// foreign key, for lists that show which rows are used.
pub(crate) fn referenced_ids(connection: &Connection, table: &str) -> StorageResult<HashSet<i64>> {
    let mut ids = HashSet::new();
    for (referencing, column) in foreign_keys_to(connection, table)? {
        let sql = format!(
            "SELECT DISTINCT {column} FROM {referencing} WHERE {column} IS NOT NULL",
            column = quote_identifier(&column),
            referencing = quote_identifier(&referencing),
        );
        let mut statement = connection.prepare(&sql)?;
        for id in statement.query_map([], |row| row.get::<_, i64>(0))? {
            ids.insert(id?);
        }
    }
    Ok(ids)
}

/// Every (table, column) whose foreign key points at `table`'s id.
fn foreign_keys_to(connection: &Connection, table: &str) -> StorageResult<Vec<(String, String)>> {
    let tables: Vec<String> = {
        let mut statement = connection.prepare(
            "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
        )?;
        statement
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?
    };
    let mut keys = Vec::new();
    for referencing in tables {
        let mut statement = connection.prepare(
            "SELECT \"from\" FROM pragma_foreign_key_list(?1) WHERE \"table\" = ?2 \
             AND (\"to\" IS NULL OR \"to\" = 'id')",
        )?;
        let columns: Vec<String> = statement
            .query_map((&referencing, table), |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        keys.extend(
            columns
                .into_iter()
                .map(|column| (referencing.clone(), column)),
        );
    }
    Ok(keys)
}

/// An SQL identifier in double quotes, with any quote doubled.
fn quote_identifier(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn finds_references_through_any_foreign_key() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(
            "CREATE TABLE funds (id INTEGER PRIMARY KEY);
             CREATE TABLE \"odd \"\"name\" (id INTEGER PRIMARY KEY,
                 \"fund ref\" INTEGER REFERENCES funds (id));
             CREATE TABLE other (fund_id INTEGER REFERENCES funds);
             INSERT INTO funds (id) VALUES (1), (2), (3);
             INSERT INTO \"odd \"\"name\" (\"fund ref\") VALUES (1);
             INSERT INTO other (fund_id) VALUES (2);",
        )
        .unwrap();
        assert!(is_referenced(&c, "funds", 1).unwrap());
        assert!(is_referenced(&c, "funds", 2).unwrap());
        assert!(!is_referenced(&c, "funds", 3).unwrap());
        assert_eq!(referenced_ids(&c, "funds").unwrap(), HashSet::from([1, 2]));
    }
}
