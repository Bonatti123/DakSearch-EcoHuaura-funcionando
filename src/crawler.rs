use crate::index::SearchEngine;
use pdf_extract::extract_text;
use std::fs;
use std::path::Path;
// Añadimos 'Field' a las importaciones de tantivy
use tantivy::schema::Field;
use tantivy::{doc, DateTime, IndexWriter, TantivyDocument};

/// Función principal que limpia el índice y re-escanea la carpeta especificada
pub fn scan_directory(engine: &SearchEngine, dir_path: &str) -> tantivy::Result<()> {
    // 1. Bloque de limpieza: eliminamos documentos previos
    {
        let mut cleaner: IndexWriter<TantivyDocument> = engine.index.writer(20_000_000)?;
        let _ = cleaner.delete_all_documents();
        cleaner.commit()?;
    }

    // 2. Bloque de indexación inicial
    let mut index_writer: IndexWriter<TantivyDocument> = engine.index.writer(50_000_000)?;

    // Obtenemos los manejadores de campos definidos en el esquema
    let title_field = engine.schema.get_field("title").unwrap();
    let content_field = engine.schema.get_field("content").unwrap();
    let location_field = engine.schema.get_field("location").unwrap();
    let extension_field = engine.schema.get_field("extension").unwrap();
    let modified_field = engine.schema.get_field("modified").unwrap();

    if let Ok(entries) = fs::read_dir(dir_path) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                // Procesamos cada archivo individualmente
                let _ = process_and_index_file(
                    &mut index_writer,
                    &path,
                    title_field,
                    content_field,
                    location_field,
                    extension_field,
                    modified_field,
                );
            }
        }
    }

    index_writer.commit()?;
    println!("✅ Escaneo de directorio completado.");
    Ok(())
}

/// Función diseñada para el monitor de archivos (cuando un archivo cambia)
pub fn index_single_file(engine: &SearchEngine, path: &Path) -> tantivy::Result<()> {
    let mut index_writer: IndexWriter<TantivyDocument> = engine.index.writer(20_000_000)?;

    let title_field = engine.schema.get_field("title").unwrap();
    let content_field = engine.schema.get_field("content").unwrap();
    let location_field = engine.schema.get_field("location").unwrap();
    let extension_field = engine.schema.get_field("extension").unwrap();
    let modified_field = engine.schema.get_field("modified").unwrap();

    process_and_index_file(
        &mut index_writer,
        path,
        title_field,
        content_field,
        location_field,
        extension_field,
        modified_field,
    )?;

    index_writer.commit()?;
    println!("⚡ Archivo actualizado: {}", path.display());
    Ok(())
}

/// Lógica interna compartida para extraer datos y añadir documentos al índice
fn process_and_index_file(
    writer: &mut IndexWriter<TantivyDocument>,
    path: &Path,
    f_title: Field,
    f_content: Field,
    f_location: Field,
    f_extension: Field,
    f_modified: Field,
) -> tantivy::Result<()> {
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    let title = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    let location = path.to_string_lossy().to_string();

    // Captura de fecha de modificación (Metadata del sistema)
    let modified_time = fs::metadata(path)
        .and_then(|m| m.modified())
        .unwrap_or_else(|_| std::time::SystemTime::now());

    // Conversión a segundos Unix i64 para Tantivy 0.22
    let seconds = modified_time
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;

    let tantivy_date = DateTime::from_timestamp_secs(seconds);

    let mut content = String::new();
    match extension.as_str() {
        "txt" => {
            if let Ok(c) = fs::read_to_string(path) {
                content = c;
            }
        }
        "pdf" => {
            // Extracción de texto desde PDF
            if let Ok(c) = extract_text(path) {
                content = c.replace('\n', " ").replace('\r', " ");
            }
        }
        _ => return Ok(()), // Ignorar otros formatos
    }

    // Solo indexamos si el contenido no está vacío
    if !content.trim().is_empty() {
        writer.add_document(doc!(
            f_title => title,
            f_content => content,
            f_location => location,
            f_extension => extension,
            f_modified => tantivy_date,
        ))?;
    }

    Ok(())
}
