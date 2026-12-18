use crate::core::errors::Result;
use crate::persistence::Database;
use crate::search::reliability::Reliability;
use std::collections::HashMap;

/// Persisted reliability of a search engine for one Nova category.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedReliability {
    pub engine: String,
    pub category: String,
    pub score: f32,
    pub samples: u32,
    pub latency_ms: u64,
    pub updated_at: i64,
}

impl Database {
    /// Every stored `(engine, category)` reliability row.
    pub fn load_engine_reliability(&self) -> Result<Vec<SavedReliability>> {
        let conn = self.lock()?;
        let mut statement = conn.prepare(
            "SELECT engine, category, score, samples, latency_ms, updated_at
             FROM engine_reliability",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(SavedReliability {
                engine: row.get(0)?,
                category: row.get(1)?,
                score: row.get(2)?,
                samples: row.get::<_, i64>(3)? as u32,
                latency_ms: row.get::<_, i64>(4)? as u64,
                updated_at: row.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Insert or replace one engine's score for one category.
    pub fn save_engine_reliability(&self, row: &SavedReliability) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO engine_reliability
                (engine, category, score, samples, latency_ms, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(engine, category) DO UPDATE SET
                score = excluded.score,
                samples = excluded.samples,
                latency_ms = excluded.latency_ms,
                updated_at = excluded.updated_at",
            rusqlite::params![
                row.engine,
                row.category,
                row.score,
                row.samples as i64,
                row.latency_ms as i64,
                row.updated_at,
            ],
        )?;
        Ok(())
    }

    /// Forget the score of one engine (all categories), e.g. on removal.
    pub fn clear_engine_reliability(&self, engine: &str) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM engine_reliability WHERE engine = ?1",
            rusqlite::params![engine],
        )?;
        Ok(())
    }
}

/// Turn stored rows into the in-memory map the scheduler orders by.
pub fn reliability_map(rows: Vec<SavedReliability>) -> HashMap<(String, String), Reliability> {
    rows.into_iter()
        .map(|row| {
            (
                (row.engine, row.category),
                Reliability::from_parts(row.score, row.samples, row.latency_ms),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_db() -> Database {
        Database::open_in_memory().expect("in-memory database")
    }

    #[test]
    fn reliability_rows_round_trip() {
        let db = test_db();
        assert!(db.load_engine_reliability().unwrap().is_empty());
        db.save_engine_reliability(&SavedReliability {
            engine: "minimal".into(),
            category: "movies".into(),
            score: 0.72,
            samples: 4,
            latency_ms: 1_500,
            updated_at: 1_700_000_000,
        })
        .unwrap();
        db.save_engine_reliability(&SavedReliability {
            engine: "minimal".into(),
            category: "movies".into(),
            score: 0.8,
            samples: 5,
            latency_ms: 1_200,
            updated_at: 1_700_000_100,
        })
        .unwrap();
        let rows = db.load_engine_reliability().unwrap();
        assert_eq!(rows.len(), 1, "one row per engine and category");
        assert_eq!(rows[0].score, 0.8);
        assert_eq!(rows[0].samples, 5);
        assert_eq!(rows[0].latency_ms, 1_200);
        let map = reliability_map(rows);
        let score = map[&("minimal".to_string(), "movies".to_string())];
        assert_eq!(score.ordering_key(), 0.8);
        db.clear_engine_reliability("minimal").unwrap();
        assert!(db.load_engine_reliability().unwrap().is_empty());
    }
}
