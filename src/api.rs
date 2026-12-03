use js_sys::{Function, Promise, Reflect};
use lectra_shared::{
    ApiErrorPayload, AppSettings, Course, CourseInput, GpaSummary, GradeOverride,
    GradeScaleEntry, Task, TaskInput, TaskStatus,
};
use serde::{de::DeserializeOwned, Serialize};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    pub code: String,
    pub message: String,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

fn get_invoke_fn() -> Result<(JsValue, Function), ApiError> {
    let window = web_sys::window().ok_or_else(|| ApiError {
        code: "NO_WINDOW".into(),
        message: "Browser window tidak tersedia".into(),
    })?;

    let tauri_obj = Reflect::get(&window, &JsValue::from_str("__TAURI__")).map_err(|_| ApiError {
        code: "NO_TAURI".into(),
        message: "Runtime Tauri (__TAURI__) tidak ditemukan. Jalankan melalui aplikasi desktop Lectra.".into(),
    })?;

    if tauri_obj.is_undefined() || tauri_obj.is_null() {
        return Err(ApiError {
            code: "NO_TAURI".into(),
            message: "Runtime Tauri (__TAURI__) tidak ditemukan. Jalankan melalui aplikasi desktop Lectra.".into(),
        });
    }

    let core_obj = Reflect::get(&tauri_obj, &JsValue::from_str("core")).map_err(|_| ApiError {
        code: "NO_TAURI_CORE".into(),
        message: "API Tauri core tidak tersedia".into(),
    })?;

    let invoke_val = Reflect::get(&core_obj, &JsValue::from_str("invoke")).map_err(|_| ApiError {
        code: "NO_TAURI_INVOKE".into(),
        message: "Fungsi Tauri invoke tidak tersedia".into(),
    })?;

    let invoke_fn = invoke_val.dyn_into::<Function>().map_err(|_| ApiError {
        code: "INVALID_INVOKE".into(),
        message: "Tauri invoke bukan fungsi yang valid".into(),
    })?;

    Ok((core_obj, invoke_fn))
}

fn parse_js_error(err: JsValue) -> ApiError {
    if let Ok(payload) = serde_wasm_bindgen::from_value::<ApiErrorPayload>(err.clone()) {
        return ApiError {
            code: payload.code,
            message: payload.message,
        };
    }

    if let Some(s) = err.as_string() {
        if let Ok(payload) = serde_json::from_str::<ApiErrorPayload>(&s) {
            return ApiError {
                code: payload.code,
                message: payload.message,
            };
        }
        return ApiError {
            code: "IPC_ERROR".into(),
            message: s,
        };
    }

    if let Ok(msg) = Reflect::get(&err, &JsValue::from_str("message")) {
        if let Some(s) = msg.as_string() {
            return ApiError {
                code: "IPC_ERROR".into(),
                message: s,
            };
        }
    }

    ApiError {
        code: "IPC_ERROR".into(),
        message: format!("{err:?}"),
    }
}

async fn invoke<A, R>(cmd: &str, args: &A) -> Result<R, ApiError>
where
    A: Serialize + ?Sized,
    R: DeserializeOwned,
{
    let (core_obj, invoke_fn) = get_invoke_fn()?;
    let serializer = serde_wasm_bindgen::Serializer::json_compatible();
    let js_args = args.serialize(&serializer).map_err(|e| ApiError {
        code: "SERIALIZE_ERROR".into(),
        message: format!("Gagal serialisasi argumen IPC: {e}"),
    })?;

    let promise_val = invoke_fn
        .call2(&core_obj, &JsValue::from_str(cmd), &js_args)
        .map_err(parse_js_error)?;

    let promise = promise_val.dyn_into::<Promise>().map_err(|_| ApiError {
        code: "INVALID_PROMISE".into(),
        message: "Respon Tauri invoke bukan Promise".into(),
    })?;

    let resolved = JsFuture::from(promise).await.map_err(parse_js_error)?;
    serde_wasm_bindgen::from_value::<R>(resolved).map_err(|e| ApiError {
        code: "DESERIALIZE_ERROR".into(),
        message: format!("Gagal membaca respon IPC ({cmd}): {e}"),
    })
}

async fn invoke_unit<A>(cmd: &str, args: &A) -> Result<(), ApiError>
where
    A: Serialize + ?Sized,
{
    let (core_obj, invoke_fn) = get_invoke_fn()?;
    let serializer = serde_wasm_bindgen::Serializer::json_compatible();
    let js_args = args.serialize(&serializer).map_err(|e| ApiError {
        code: "SERIALIZE_ERROR".into(),
        message: format!("Gagal serialisasi argumen IPC: {e}"),
    })?;

    let promise_val = invoke_fn
        .call2(&core_obj, &JsValue::from_str(cmd), &js_args)
        .map_err(parse_js_error)?;

    let promise = promise_val.dyn_into::<Promise>().map_err(|_| ApiError {
        code: "INVALID_PROMISE".into(),
        message: "Respon Tauri invoke bukan Promise".into(),
    })?;

    JsFuture::from(promise).await.map_err(parse_js_error)?;
    Ok(())
}

#[derive(Serialize)]
struct EmptyArgs {}

#[derive(Serialize)]
struct IdArg {
    id: i64,
}

#[derive(Serialize)]
struct InputArg<T> {
    input: T,
}

#[derive(Serialize)]
struct UpdateArg<T> {
    id: i64,
    input: T,
}

#[derive(Serialize)]
struct UpdateGradeArg {
    id: i64,
    grade: Option<String>,
}

#[derive(Serialize)]
struct UpdateStatusArg {
    id: i64,
    status: TaskStatus,
}

#[derive(Serialize)]
struct CalculateGpaArg {
    semester: Option<i64>,
    overrides: Vec<GradeOverride>,
}

#[derive(Serialize)]
struct SettingsArg {
    settings: AppSettings,
}

#[derive(Serialize)]
struct GradeScalesArg {
    entries: Vec<GradeScaleEntry>,
}

pub async fn get_courses() -> Result<Vec<Course>, ApiError> {
    invoke("get_courses", &EmptyArgs {}).await
}

pub async fn create_course(input: CourseInput) -> Result<Course, ApiError> {
    invoke("create_course", &InputArg { input }).await
}

pub async fn update_course(id: i64, input: CourseInput) -> Result<Course, ApiError> {
    invoke("update_course", &UpdateArg { id, input }).await
}

pub async fn update_course_grade(id: i64, grade: Option<String>) -> Result<Course, ApiError> {
    invoke("update_course_grade", &UpdateGradeArg { id, grade }).await
}

pub async fn delete_course(id: i64) -> Result<(), ApiError> {
    invoke_unit("delete_course", &IdArg { id }).await
}

pub async fn get_tasks() -> Result<Vec<Task>, ApiError> {
    invoke("get_tasks", &EmptyArgs {}).await
}

pub async fn create_task(input: TaskInput) -> Result<Task, ApiError> {
    invoke("create_task", &InputArg { input }).await
}

pub async fn update_task(id: i64, input: TaskInput) -> Result<Task, ApiError> {
    invoke("update_task", &UpdateArg { id, input }).await
}

pub async fn update_task_status(id: i64, status: TaskStatus) -> Result<Task, ApiError> {
    invoke("update_task_status", &UpdateStatusArg { id, status }).await
}

pub async fn delete_task(id: i64) -> Result<(), ApiError> {
    invoke_unit("delete_task", &IdArg { id }).await
}

pub async fn calculate_gpa(
    semester: Option<i64>,
    overrides: Vec<GradeOverride>,
) -> Result<GpaSummary, ApiError> {
    invoke(
        "calculate_gpa",
        &CalculateGpaArg {
            semester,
            overrides,
        },
    )
    .await
}

pub async fn get_settings() -> Result<AppSettings, ApiError> {
    invoke("get_settings", &EmptyArgs {}).await
}

pub async fn update_settings(settings: AppSettings) -> Result<AppSettings, ApiError> {
    invoke("update_settings", &SettingsArg { settings }).await
}

pub async fn send_test_notification() -> Result<(), ApiError> {
    invoke_unit("send_test_notification", &EmptyArgs {}).await
}

pub async fn seed_demo_data() -> Result<(), ApiError> {
    invoke_unit("seed_demo_data", &EmptyArgs {}).await
}

pub async fn get_grade_scales() -> Result<Vec<GradeScaleEntry>, ApiError> {
    invoke("get_grade_scales", &EmptyArgs {}).await
}

pub async fn update_grade_scales(
    entries: Vec<GradeScaleEntry>,
) -> Result<Vec<GradeScaleEntry>, ApiError> {
    invoke("update_grade_scales", &GradeScalesArg { entries }).await
}

pub async fn reset_grade_scales() -> Result<Vec<GradeScaleEntry>, ApiError> {
    invoke("reset_grade_scales", &EmptyArgs {}).await
}

pub async fn shutdown_app() -> Result<(), ApiError> {
    invoke_unit("shutdown_app", &EmptyArgs {}).await
}
