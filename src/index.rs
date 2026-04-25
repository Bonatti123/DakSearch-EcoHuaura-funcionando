use std::fs;
use std::path::Path;
use std::time::Instant; // Para medir el tiempo
use tantivy::schema::*;
use tantivy::{
    collector::{Count, TopDocs},
    query::QueryParser,
    DateTime, Index, Order, SnippetGenerator, TantivyDocument, TantivyError,
};

#[derive(Clone)]
pub struct SearchEngine {
    pub index: Index,
    pub schema: Schema,
}

impl SearchEngine {
    pub fn init(index_path: &str) -> tantivy::Result<Self> {
        let path = Path::new(index_path);
        if !path.exists() {
            fs::create_dir_all(path).map_err(|e| {
                TantivyError::SystemError(format!("Error creando directorio {}: {}", index_path, e))
            })?;
        }

        let mut schema_builder = Schema::builder();
        let text_options = TextOptions::default()
            .set_indexing_options(
                TextFieldIndexing::default()
                    .set_tokenizer("default")
                    .set_index_option(IndexRecordOption::WithFreqsAndPositions),
            )
            .set_stored();

        schema_builder.add_text_field("title", text_options.clone());
        schema_builder.add_text_field("content", text_options);
        schema_builder.add_text_field("location", STORED);
        schema_builder.add_text_field("extension", STRING | STORED);
        schema_builder.add_date_field("modified", DateOptions::default().set_fast().set_stored());

        let schema = schema_builder.build();
        let index = Index::open_or_create(
            tantivy::directory::MmapDirectory::open(path)?,
            schema.clone(),
        )?;
        Ok(SearchEngine { index, schema })
    }

    pub fn search(
        &self,
        query_str: String,
        ext_filter: String,
        sort_by: String,
        page: usize,
    ) -> tantivy::Result<serde_json::Value> {
        let start_time = Instant::now(); // ⏱️ EMPIEZA EL RELOJ

        let reader = self.index.reader()?;
        let searcher = reader.searcher();

        let title_field = self.schema.get_field("title").unwrap();
        let content_field = self.schema.get_field("content").unwrap();
        let location_field = self.schema.get_field("location").unwrap();
        let extension_field = self.schema.get_field("extension").unwrap();
        let modified_field = self.schema.get_field("modified").unwrap();

        let limit = 10;
        let offset = (page - 1) * limit;

        let mut final_query_str = if query_str.trim().is_empty() {
            "*".to_string()
        } else {
            query_str
        };
        if !ext_filter.is_empty() && ext_filter != "all" {
            final_query_str = format!(
                "({}) AND extension:{}",
                final_query_str,
                ext_filter.to_lowercase()
            );
        }

        let query_parser = QueryParser::for_index(
            &self.index,
            vec![title_field, content_field, extension_field],
        );
        let query = query_parser.parse_query(&final_query_str)?;

        // 1. Contar total de resultados (sin límite)
        let total_found = searcher.search(&query, &Count)?;

        // 2. Obtener documentos paginados
        let mut results_docs = Vec::new();
        if sort_by == "date" {
            let top_docs = searcher.search(
                &query,
                &TopDocs::with_limit(limit)
                    .and_offset(offset)
                    .order_by_fast_field::<DateTime>("modified", Order::Desc),
            )?;
            for (_date, doc_address) in top_docs {
                results_docs.push(doc_address);
            }
        } else {
            let top_docs =
                searcher.search(&query, &TopDocs::with_limit(limit).and_offset(offset))?;
            for (_score, doc_address) in top_docs {
                results_docs.push(doc_address);
            }
        }

        let snippet_generator = SnippetGenerator::create(&searcher, &query, content_field)?;
        let mut results_list = Vec::new();

        for doc_address in results_docs {
            let retrieved_doc: TantivyDocument = searcher.doc(doc_address)?;
            let title = retrieved_doc
                .get_first(title_field)
                .and_then(|v| v.as_str())
                .unwrap_or("Sin título");
            let location = retrieved_doc
                .get_first(location_field)
                .and_then(|v| v.as_str())
                .unwrap_or("Ruta desconocida");
            let date_val = retrieved_doc
                .get_first(modified_field)
                .and_then(|v| v.as_datetime())
                .map(|d| format!("{:?}", d))
                .unwrap_or_default();
            let snippet_html = snippet_generator.snippet_from_doc(&retrieved_doc).to_html();

            results_list.push(serde_json::json!({
                "title": title, "location": location, "snippet": snippet_html, "date": date_val
            }));
        }

        let duration = start_time.elapsed().as_secs_f64(); // ⏱️ FINALIZA EL RELOJ

        // Devolvemos un objeto con toda la metadata
        Ok(serde_json::json!({
            "results": results_list,
            "total": total_found,
            "time": duration
        }))
    }
}
