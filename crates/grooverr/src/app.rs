//! What each call needs.

use std::sync::Arc;

use connectrpc::Router;
use grooverr_proto::v1::{
    ActivityServiceExt, ApiKeyServiceExt, ChartServiceExt, CourseServiceExt, DownloadServiceExt,
    FavoriteServiceExt, HealthIssueServiceExt, IndexerServiceExt, LibraryServiceExt,
    PackServiceExt, PlayerServiceExt, PlaylistServiceExt, ProjectionServiceExt, ReleaseServiceExt,
    ScoreServiceExt, SeriesServiceExt, SessionServiceExt, SongServiceExt, UserServiceExt,
};

use crate::server::{config::Config, database::Db, files::Files, schema::Schema, work::Signals};

/// What each call needs. It implements all services of the schema, each in the module with its name. A clone is the same
/// server.
#[derive(Debug, Clone)]
pub struct App {
    /// The folders and the waiting times.
    pub config: Arc<Config>,
    /// The database.
    pub db: Db,
    /// Changes files.
    pub files: Files,
    /// Wakes the workers.
    pub signals: Signals,
    /// What the schema says.
    pub schema: Arc<Schema>,
}

impl App {
    /// All services of the schema.
    #[must_use]
    pub fn services(&self) -> Router {
        let app = Arc::new(self.clone());
        let mut router = Router::new();
        router = ActivityServiceExt::register(Arc::clone(&app), router);
        router = ApiKeyServiceExt::register(Arc::clone(&app), router);
        router = ChartServiceExt::register(Arc::clone(&app), router);
        router = CourseServiceExt::register(Arc::clone(&app), router);
        router = DownloadServiceExt::register(Arc::clone(&app), router);
        router = FavoriteServiceExt::register(Arc::clone(&app), router);
        router = HealthIssueServiceExt::register(Arc::clone(&app), router);
        router = IndexerServiceExt::register(Arc::clone(&app), router);
        router = LibraryServiceExt::register(Arc::clone(&app), router);
        router = PackServiceExt::register(Arc::clone(&app), router);
        router = PlayerServiceExt::register(Arc::clone(&app), router);
        router = PlaylistServiceExt::register(Arc::clone(&app), router);
        router = ProjectionServiceExt::register(Arc::clone(&app), router);
        router = ReleaseServiceExt::register(Arc::clone(&app), router);
        router = ScoreServiceExt::register(Arc::clone(&app), router);
        router = SeriesServiceExt::register(Arc::clone(&app), router);
        router = SessionServiceExt::register(Arc::clone(&app), router);
        router = SongServiceExt::register(Arc::clone(&app), router);
        router = UserServiceExt::register(Arc::clone(&app), router);
        router
    }
}
