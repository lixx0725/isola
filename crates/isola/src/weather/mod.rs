//! 独立天气线程，网络超时不阻塞闹钟调度。只在成功时替换各自的数据集。
mod budget;
mod data;
mod host;
#[cfg(windows)]
use budget::reserve;
#[cfg(windows)]
pub(crate) mod client;
#[cfg(windows)]
mod worker;
use isola_components::weather::Snapshot;
#[cfg(windows)]
use isola_components::weather::WeatherSettings;
use rusqlite::{Connection, OptionalExtension};
#[cfg(windows)]
pub(crate) use worker::{Command, start};
/// 地点与天气同一事务写入。演示数据不得持久化。
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Cache {
    /// 位置查找结果。
    place: Option<data::Place>,
    /// 包含已收起记录的业务快照。
    state: Snapshot,
}
impl Cache {
    /// 共享 isola.db，但不接管宿主版本号。
    fn load(db: &Connection, key: &str) -> rusqlite::Result<Self> {
        db.execute_batch("CREATE TABLE IF NOT EXISTS weather_cache(city TEXT PRIMARY KEY, payload TEXT NOT NULL)")?;
        let json: Option<String> = db
            .query_row(
                "SELECT payload FROM weather_cache WHERE city=?1",
                [key],
                |row| row.get(0),
            )
            .optional()?;
        Ok(json
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }
    /// 单次原子替换，不保存认证和原始响应。
    fn save(&self, db: &Connection) -> rusqlite::Result<()> {
        if self.state.data.simulated {
            return Ok(());
        }
        let value = serde_json::to_string(self)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        db.execute(
            "INSERT OR REPLACE INTO weather_cache VALUES(?1,?2)",
            [&self.state.data.location, &value],
        )?;
        Ok(())
    }
}
#[test]
fn city_and_request_budget_are_isolated() {
    let db = Connection::open_in_memory().unwrap();
    let mut cache = Cache::load(&db, "a").unwrap();
    cache.state.data.location = "a".into();
    cache.state.updated = 5;
    cache.save(&db).unwrap();
    assert_eq!(Cache::load(&db, "a").unwrap().state.updated, 5);
    assert_eq!(Cache::load(&db, "b").unwrap().state.updated, 0);
    let d = tempfile::tempdir().unwrap();
    budget::reserve(d.path(), 2, 1, 20261230).unwrap();
    assert!(budget::reserve(d.path(), 2, 1, 20261230).is_err());
    budget::reserve(d.path(), 2, 1, 20261231).unwrap();
}
