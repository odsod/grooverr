//! `CourseService`. It is not built yet.

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    Course, CourseService, CreateCourseRequest, DeleteCourseRequest, GetCourseRequest,
    ListCoursesRequest, ListCoursesResponse, UpdateCourseRequest,
};

use crate::{app::App, server::error};

#[expect(
    clippy::unused_async_trait_impl,
    reason = "the methods are not built yet"
)]
#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl CourseService for App {
    async fn get_course(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetCourseRequest>,
    ) -> ServiceResult<Course> {
        Err(error::not_built())
    }

    async fn list_courses(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListCoursesRequest>,
    ) -> ServiceResult<ListCoursesResponse> {
        Err(error::not_built())
    }

    async fn create_course(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, CreateCourseRequest>,
    ) -> ServiceResult<Course> {
        Err(error::not_built())
    }

    async fn update_course(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, UpdateCourseRequest>,
    ) -> ServiceResult<Course> {
        Err(error::not_built())
    }

    async fn delete_course(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, DeleteCourseRequest>,
    ) -> ServiceResult<Empty> {
        Err(error::not_built())
    }
}
