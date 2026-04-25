mod api;
mod crawler;
mod index;

use crate::index::SearchEngine;
use notify::{RecursiveMode, Watcher};
use std::path::Path;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Inicializar logs (útil para ver errores de Axum o Tantivy en la terminal)
    tracing_subscriber::fmt::init();

    // 1. Inicializar el motor de búsqueda en el directorio db_index
    let engine = SearchEngine::init("./db_index").expect("Fallo al iniciar el motor de búsqueda");
    let engine_arc = Arc::new(engine);

    // 2. Indexación Inicial
    // Escaneamos la carpeta al arrancar para asegurar que los archivos nuevos se incluyan
    println!("🚀 Iniciando escaneo de documentos en './mis_docs'...");
    if let Err(e) = crawler::scan_directory(&engine_arc, "./mis_docs") {
        eprintln!("❌ Error durante el escaneo inicial: {}", e);
    } else {
        println!("✅ Indexación completada con éxito.");
    }

    // 3. Configurar el Monitor de Archivos (Hot-Reload)
    // Clonamos el Arc para que el closure del watcher pueda usarlo
    let engine_for_watcher = Arc::clone(&engine_arc);
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        match res {
            Ok(event) => {
                // Solo re-indexamos si se crea o modifica un archivo
                if event.kind.is_create() || event.kind.is_modify() {
                    for path in event.paths {
                        if path.is_file() {
                            // Intentamos indexar el archivo individualmente
                            if let Err(e) = crawler::index_single_file(&engine_for_watcher, &path) {
                                eprintln!(
                                    "⚠️ Error al indexar archivo nuevo [{}]: {}",
                                    path.display(),
                                    e
                                );
                            }
                        }
                    }
                }
            }
            Err(e) => eprintln!("❌ Error en el monitor de archivos: {:?}", e),
        }
    })?;

    // Empezamos a vigilar la carpeta de documentos
    watcher.watch(Path::new("./mis_docs"), RecursiveMode::NonRecursive)?;
    println!("👀 Vigilando cambios en './mis_docs'...");

    // 4. Iniciar el servidor API (Axum)
    // Pasamos una copia del motor para que el servidor pueda realizar las búsquedas
    println!("🌐 Servidor DakSearch iniciándose...");
    api::run_server((*engine_arc).clone()).await;

    Ok(())
}
