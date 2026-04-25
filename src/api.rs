use crate::index::SearchEngine;
use axum::{
    extract::{Query, State},
    response::Html,
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use std::fs;
use std::net::SocketAddr;
use tower_http::services::ServeDir;

#[derive(Deserialize)]
pub struct SearchParams {
    pub q: Option<String>,
    pub ext: Option<String>,
    pub sort: Option<String>,
    pub page: Option<usize>,
}

pub async fn handle_search(
    State(engine): State<SearchEngine>,
    Query(params): Query<SearchParams>,
) -> Json<serde_json::Value> {
    let query_str = params.q.unwrap_or_default();
    let ext_filter = params.ext.unwrap_or_else(|| "all".to_string());
    let sort_by = params.sort.unwrap_or_else(|| "relevance".to_string());
    let page = params.page.unwrap_or(1);

    match engine.search(query_str, ext_filter, sort_by, page) {
        Ok(data) => Json(data), // 'data' ya incluye results, total y time
        Err(e) => {
            eprintln!("❌ Error en la búsqueda: {}", e);
            Json(serde_json::json!({ "results": [], "total": 0, "time": 0.0 }))
        }
    }
}

pub async fn index() -> Html<String> {
    fs::read_to_string("static/index.html")
        .map(Html)
        .unwrap_or_else(|_| Html("<h1>Error: No se encontró static/index.html</h1>".into()))
}

pub async fn run_server(engine: SearchEngine) {
    let docs_path = "/home/b/Proyectos/daksearch/mis_docs";
    let app = Router::new()
        .route("/", get(index))
        .route("/search", get(handle_search))
        .nest_service("/static", ServeDir::new("static"))
        .nest_service("/view", ServeDir::new(docs_path))
        .with_state(engine);

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("🚀 DakSearch EcoHuaura listo en http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
