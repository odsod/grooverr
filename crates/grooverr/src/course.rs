//! `CourseService`: songs in a row from `.crs` files. The truth is in the files of the courses folder.

mod files;

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    Course, CourseService, CreateCourseRequest, DeleteCourseRequest, Difficulty, GetCourseRequest,
    ListCoursesRequest, ListCoursesResponse, UpdateCourseRequest,
    course::{Entry, entry::Pick},
};
use rusqlite::{Connection, OptionalExtension, Row};

pub use self::files::read_files;
use crate::{
    app::App,
    server::{
        error::{self, Error},
        media,
        page::{self, Page},
        row,
    },
};

const SELECT: &str = "SELECT course.*, created.create_time FROM course LEFT JOIN created ON created.path = course.path";

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl CourseService for App {
    async fn get_course(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetCourseRequest>,
    ) -> ServiceResult<Course> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_courses(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, ListCoursesRequest>,
    ) -> ServiceResult<ListCoursesResponse> {
        let request = request.to_owned_message();
        let page = Page::new(request.max_page_size, request.page_token.as_deref(), &[])?;
        Response::ok(self.db.read(move |conn| list(conn, &page)).await?)
    }

    #[expect(clippy::unused_async_trait_impl, reason = "it is not built yet")]
    async fn create_course(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, CreateCourseRequest>,
    ) -> ServiceResult<Course> {
        Err(error::not_built())
    }

    #[expect(clippy::unused_async_trait_impl, reason = "it is not built yet")]
    async fn update_course(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, UpdateCourseRequest>,
    ) -> ServiceResult<Course> {
        Err(error::not_built())
    }

    #[expect(clippy::unused_async_trait_impl, reason = "it is not built yet")]
    async fn delete_course(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, DeleteCourseRequest>,
    ) -> ServiceResult<Empty> {
        Err(error::not_built())
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Course> {
    let path = row.get::<_, String>("path")?;
    let url = |kind: &str| -> rusqlite::Result<Option<String>> {
        let file = row.get::<_, Option<String>>(kind)?;
        Ok(file.map(|_| media::url(&path, kind)))
    };
    let banner_url = url("banner")?;
    let background_url = url("background")?;
    Ok(Course {
        path: Some(path),
        create_time: row::time(row, "create_time")?.into(),
        update_time: row::time(row, "update_time")?.into(),
        display_name: row.get("display_name")?,
        etag: row.get("etag")?,
        problems: row::problems(row)?,
        translit_title: row.get("translit_title")?,
        scripter: row.get("scripter")?,
        description: row.get("description")?,
        levels: row::json(row, "levels")?.unwrap_or_default(),
        life_count: row.get("life_count")?,
        endless: Some(row.get::<_, bool>("endless")?),
        banner_url,
        background_url,
        ..Course::default()
    })
}

/// Reads one course.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<Course, Error> {
    let course = conn
        .query_row(&format!("{SELECT} WHERE course.path = ?"), [path], from_row)
        .optional()?;
    with_entries(conn, course.ok_or_else(|| error::not_found(path))?)
}

fn with_entries(conn: &Connection, course: Course) -> Result<Course, Error> {
    let sql = "SELECT entry.rule, entry.unresolved, entry.difficulty, entry.min_level, entry.max_level,
            entry.modifiers, entry.gain_life_count, entry.gain_seconds,
            song.path AS song_path, song.display_name AS song_display_name
        FROM course JOIN course_entry entry ON entry.course = course.id
            LEFT JOIN song ON song.path = (
                SELECT other.path FROM song other
                WHERE entry.song_folder IS NOT NULL
                    AND other.folder_name = entry.song_folder COLLATE NOCASE
                    AND (entry.pack_folder IS NULL OR other.pack_folder = entry.pack_folder COLLATE NOCASE)
                ORDER BY other.path LIMIT 1)
        WHERE course.path = ? ORDER BY entry.position";
    let mut entries = conn.prepare_cached(sql)?;
    let rows = entries.query_map([course.path.as_deref().unwrap_or_default()], entry_from_row)?;
    let entries = rows.collect::<Result<Vec<_>, _>>()?;
    Ok(Course { entries, ..course })
}

fn entry_from_row(row: &Row<'_>) -> rusqlite::Result<Entry> {
    let pick = if let Some(rule) = row.get::<_, Option<String>>("rule")? {
        Some(Pick::Rule(rule))
    } else if let Some(song) = row.get::<_, Option<String>>("song_path")? {
        Some(Pick::Song(song))
    } else {
        row.get::<_, Option<String>>("unresolved")?
            .map(Pick::UnresolvedSong)
    };
    let display_name = if matches!(&pick, Some(Pick::Song(_))) {
        row.get::<_, Option<String>>("song_display_name")?
    } else {
        None
    };
    Ok(Entry {
        display_name,
        difficulty: row::value::<Difficulty>(row, "difficulty")?,
        min_level: row.get("min_level")?,
        max_level: row.get("max_level")?,
        modifiers: row.get("modifiers")?,
        gain_life_count: row.get("gain_life_count")?,
        gain_seconds: row.get("gain_seconds")?,
        pick,
        ..Entry::default()
    })
}

fn list(conn: &Connection, page: &Page) -> Result<ListCoursesResponse, Error> {
    let total = conn.query_row("SELECT count(*) FROM course", [], |row| row.get(0))?;
    let sql = format!(
        "{SELECT} ORDER BY course.display_name IS NULL, course.display_name COLLATE NOCASE, course.path
            LIMIT ? OFFSET ?"
    );
    let mut courses = conn.prepare(&sql)?;
    let courses = courses.query_map([page.size, page.offset], from_row)?;
    let results = courses
        .map(|course| with_entries(conn, course?))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ListCoursesResponse {
        results,
        next_page_token: Some(page.next_token(total)),
        total_size: Some(page::total_size(total)),
        ..ListCoursesResponse::default()
    })
}
