use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};


#[derive(Debug, Serialize, Deserialize)]
pub struct ImageFile {
    pub id: String,
    pub user_id: String,
    pub size: usize,
    pub file_name: String,
    pub r2_path: String,
    pub created_at: DateTime<Utc>,
}