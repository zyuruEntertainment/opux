/// Basic configuration for px.
#[derive(Debug, Clone)]
pub struct Config {
    pub repo_url: String,
    pub root_dir: String,
    pub db_path: String,
    pub repo_cache_db_path: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            repo_url: "file:///var/lib/px/repo".to_string(),
            root_dir: "/".to_string(),
            db_path: "/var/lib/px/installed.db".to_string(),
            repo_cache_db_path: "/var/cache/px/repo.db".to_string(),
        }
    }
}

impl Config {
    pub fn from_env() -> Self {
        let mut c = Self::default();
        if let Ok(v) = std::env::var("PX_REPO_URL") {
            c.repo_url = v;
        }
        if let Ok(v) = std::env::var("PX_ROOT") {
            c.root_dir = v;
        }
        if let Ok(v) = std::env::var("PX_DB_PATH") {
            c.db_path = v;
        }
        if let Ok(v) = std::env::var("PX_REPO_CACHE_DB") {
            c.repo_cache_db_path = v;
        }
        c
    }
}
