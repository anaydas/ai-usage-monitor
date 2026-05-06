use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use sqlx::{PgPool, Row};
use std::sync::Arc;
use tracing::error;
use std::fs;

use crate::models::{
    MetricFilter, MetricsResponse, OltpExportRequest, TelemetryRecord, TelemetryRecordDb,
};
use crate::pricing;

pub struct AppState {
    pub db: PgPool,
}

fn extract_session_content(session_id: &str) -> Option<(String, String)> {
    let home = home::home_dir()?;
    let tmp_dir = home.join(".gemini/tmp");
    
    if !tmp_dir.exists() {
        return None;
    }

    // Check subdirectories like "user", "hlsserver", etc.
    let subdirs = fs::read_dir(tmp_dir).ok()?;
    for subdir in subdirs {
        let subdir = subdir.ok()?;
        let chat_dir = subdir.path().join("chats");
        if !chat_dir.exists() { continue; }

        let entries = fs::read_dir(chat_dir).ok()?;
        for entry in entries {
            let entry = entry.ok()?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                let filename = path.file_name()?.to_str()?;
                if filename.contains(session_id) {
                    let content = fs::read_to_string(path).ok()?;
                    let json: serde_json::Value = serde_json::from_str(&content).ok()?;
                    
                    let mut prompt = String::new();
                    let mut response = String::new();

                    if let Some(messages) = json.get("messages").and_then(|m| m.as_array()) {
                        for msg in messages {
                            if prompt.is_empty() && msg.get("type").and_then(|t| t.as_str()) == Some("user") {
                                if let Some(contents) = msg.get("content").and_then(|c| c.as_array()) {
                                    for c in contents {
                                        if let Some(text) = c.get("text").and_then(|t| t.as_str()) {
                                            prompt = text.to_string();
                                            break;
                                        }
                                    }
                                }
                            }
                            if response.is_empty() && msg.get("type").and_then(|t| t.as_str()) == Some("gemini") {
                                if let Some(text) = msg.get("content").and_then(|t| t.as_str()) {
                                    response = text.to_string();
                                }
                            }
                            if !prompt.is_empty() && !response.is_empty() {
                                break;
                            }
                        }
                    }
                    if !prompt.is_empty() || !response.is_empty() {
                        return Some((prompt, response));
                    }
                }
            }
        }
    }
    None
}

pub fn parse_otlp(payload: OltpExportRequest, raw_payload: serde_json::Value) -> Vec<TelemetryRecord> {
    let mut records = Vec::new();

    // 1. Process Spans (standard OTLP Traces)
    if let Some(resource_spans_list) = payload.resource_spans {
        for resource_spans in resource_spans_list {
            let resource = resource_spans.resource;
            let mut service_name = "unknown_service".to_string();

            if let Some(res) = resource {
                if let Some(attrs) = res.attributes {
                    for attr in attrs {
                        if attr.key == "service.name" {
                            if let Some(v) = attr.value.string_value { service_name = v; }
                        }
                    }
                }
            }

            for scope_spans in resource_spans.scope_spans.unwrap_or_default() {
                for span in scope_spans.spans.unwrap_or_default() {
                    let mut model_name = "unknown_model".to_string();
                    let mut provider = "unknown_provider".to_string();
                    let mut prompt_tokens = 0;
                    let mut completion_tokens = 0;
                    let mut raw_attributes = serde_json::Map::new();
                    let mut is_genai = false;

                    if let Some(attrs) = span.attributes {
                        for attr in attrs {
                            if attr.key.starts_with("gen_ai.") { is_genai = true; }

                            if let Some(sv) = &attr.value.string_value {
                                raw_attributes.insert(attr.key.clone(), serde_json::Value::String(sv.clone()));
                            } else if let Some(iv) = attr.value.int_value {
                                raw_attributes.insert(attr.key.clone(), serde_json::Value::Number(serde_json::Number::from(iv)));
                            }

                            match attr.key.as_str() {
                                "gen_ai.response.model" | "gen_ai.request.model" => {
                                    if let Some(v) = attr.value.string_value { model_name = v; }
                                }
                                "gen_ai.system" | "gen_ai.provider.name" => {
                                    if let Some(v) = attr.value.string_value { provider = v; }
                                }
                                "gen_ai.usage.input_tokens" => {
                                    if let Some(v) = attr.value.int_value { prompt_tokens = v as i32; }
                                }
                                "gen_ai.usage.output_tokens" => {
                                    if let Some(v) = attr.value.int_value { completion_tokens = v as i32; }
                                }
                                _ => {}
                            }
                        }
                    }

                    if is_genai {
                        let latency_ms = if span.end_time_unix_nano >= span.start_time_unix_nano {
                            (span.end_time_unix_nano - span.start_time_unix_nano) as f64 / 1_000_000.0
                        } else { 0.0 };

                        let estimated_cost = pricing::calculate_cost(&provider, &model_name, prompt_tokens, completion_tokens);

                        records.push(TelemetryRecord {
                            service_name: service_name.clone(),
                            model_name,
                            provider,
                            prompt_tokens,
                            completion_tokens,
                            latency_ms,
                            raw_attributes: serde_json::Value::Object(raw_attributes),
                            content_events: serde_json::to_value(&span.events).unwrap_or(serde_json::Value::Null),
                            session_id: None,
                            is_main_interaction: true,
                            raw_payload: raw_payload.clone(),
                            prompt_text: None,
                            response_text: None,
                            estimated_cost,
                        });
                    }
                }
            }
        }
    }

    // 2. Process Metrics (Gemini CLI format)
    if let Some(resource_metrics_list) = payload.resource_metrics {
        use std::collections::HashMap;
        let mut session_map: HashMap<String, TelemetryRecord> = HashMap::new();

        for resource_metrics in resource_metrics_list {
            let mut service_name = "gemini-cli".to_string();
            if let Some(res) = resource_metrics.resource {
                if let Some(attrs) = res.attributes {
                    for attr in attrs {
                        if attr.key == "service.name" {
                            if let Some(v) = attr.value.string_value { service_name = v; }
                        }
                    }
                }
            }

            for scope_metrics in resource_metrics.scope_metrics.unwrap_or_default() {
                for metric in scope_metrics.metrics.unwrap_or_default() {
                    if let Some(histogram) = metric.histogram {
                        for dp in histogram.data_points {
                            let mut session_id = "unknown_session".to_string();
                            let mut model = "unknown".to_string();
                            let mut provider = "google".to_string();
                            let mut token_type = "unknown".to_string();

                            if let Some(attrs) = dp.attributes {
                                for attr in attrs {
                                    match attr.key.as_str() {
                                        "session.id" => { if let Some(v) = attr.value.string_value { session_id = v; } }
                                        "gen_ai.request.model" | "model" => { if let Some(v) = attr.value.string_value { model = v; } }
                                        "gen_ai.provider.name" => { if let Some(v) = attr.value.string_value { provider = v; } }
                                        "gen_ai.token.type" => { if let Some(v) = attr.value.string_value { token_type = v; } }
                                        _ => {}
                                    }
                                }
                            }

                            let entry = session_map.entry(session_id.clone()).or_insert(TelemetryRecord {
                                service_name: service_name.clone(),
                                model_name: model.clone(),
                                provider: provider.clone(),
                                prompt_tokens: 0,
                                completion_tokens: 0,
                                latency_ms: 0.0,
                                raw_attributes: serde_json::Value::Null,
                                content_events: serde_json::Value::Null,
                                session_id: Some(session_id),
                                is_main_interaction: false,
                                raw_payload: raw_payload.clone(),
                                prompt_text: None,
                                response_text: None,
                                estimated_cost: 0.0,
                            });

                            let m_lower = model.to_lowercase();
                            let em_lower = entry.model_name.to_lowercase();
                            if em_lower == "unknown" || (em_lower.contains("flash") && (m_lower.contains("pro") || m_lower.contains("ultra") || m_lower.contains("gemini-3"))) {
                                entry.model_name = model;
                            }
                            if entry.provider == "google" && provider != "google" { entry.provider = provider; }

                            match metric.name.as_str() {
                                "gen_ai.client.token.usage" => {
                                    if let Some(sum) = dp.sum {
                                        if token_type == "input" { 
                                            entry.prompt_tokens += sum as i32; 
                                            if sum > 100.0 { entry.is_main_interaction = true; }
                                        }
                                        else if token_type == "output" { entry.completion_tokens += sum as i32; }
                                    }
                                }
                                "gen_ai.api.request.latency" | "gen_ai.client.operation.duration" => {
                                    if let Some(sum) = dp.sum {
                                        let count = dp.count.unwrap_or(1);
                                        let val = if count > 0 { sum / count as f64 } else { sum };
                                        entry.latency_ms = if metric.name.contains("duration") { val * 1000.0 } else { val };
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
        for (_, mut record) in session_map {
            if record.prompt_tokens > 0 || record.completion_tokens > 0 { 
                record.estimated_cost = pricing::calculate_cost(&record.provider, &record.model_name, record.prompt_tokens, record.completion_tokens);
                records.push(record); 
            }
        }
    }

    records
}

pub async fn ingest_traces(
    State(state): State<Arc<AppState>>,
    Json(payload_value): Json<serde_json::Value>,
) -> impl IntoResponse {
    let payload_res: Result<OltpExportRequest, _> = serde_json::from_value(payload_value.clone());
    if let Err(e) = payload_res {
        error!("OTLP Parse Error: {}", e);
        return (StatusCode::BAD_REQUEST, "Invalid OTLP").into_response();
    }
    let payload = payload_res.unwrap();
    let records = parse_otlp(payload, payload_value);

    if records.is_empty() {
        return (StatusCode::OK, "No relevant AI data found").into_response();
    }

    let mut success_count = 0;
    for record in records {
        let res = sqlx::query(
            r#"
            INSERT INTO ai_obs.telemetry_records (
                service_name, model_name, provider, prompt_tokens, 
                completion_tokens, latency_ms, raw_attributes, content_events,
                session_id, is_main_interaction, raw_payload, estimated_cost
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            ON CONFLICT (session_id) DO UPDATE SET
                prompt_tokens = EXCLUDED.prompt_tokens,
                completion_tokens = EXCLUDED.completion_tokens,
                latency_ms = COALESCE(EXCLUDED.latency_ms, telemetry_records.latency_ms),
                model_name = CASE 
                    WHEN EXCLUDED.model_name != 'unknown' THEN EXCLUDED.model_name 
                    ELSE telemetry_records.model_name 
                END,
                is_main_interaction = EXCLUDED.is_main_interaction OR telemetry_records.is_main_interaction,
                raw_payload = EXCLUDED.raw_payload,
                created_timestamp = EXCLUDED.created_timestamp,
                estimated_cost = EXCLUDED.estimated_cost
            "#,
        )
        .bind(&record.service_name)
        .bind(&record.model_name)
        .bind(&record.provider)
        .bind(record.prompt_tokens)
        .bind(record.completion_tokens)
        .bind(record.latency_ms)
        .bind(&record.raw_attributes)
        .bind(&record.content_events)
        .bind(&record.session_id)
        .bind(record.is_main_interaction)
        .bind(&record.raw_payload)
        .bind(record.estimated_cost)
        .execute(&state.db)
        .await;

        match res {
            Ok(_) => success_count += 1,
            Err(e) => error!("Failed to insert telemetry record: {}", e),
        }
    }

    (StatusCode::OK, format!("Processed {} records", success_count)).into_response()
}

pub async fn get_metrics(
    State(state): State<Arc<AppState>>,
    Query(filter): Query<MetricFilter>,
) -> impl IntoResponse {
    let page = filter.page.unwrap_or(1);
    let page_size = filter.page_size.unwrap_or(20);
    let offset = (page - 1) * page_size;

    // Helper to build WHERE clause dynamically
    let build_where = |builder: &mut sqlx::QueryBuilder<sqlx::Postgres>| {
        let mut first = true;
        if let Some(s) = &filter.service_name {
            if first { builder.push(" WHERE "); first = false; } else { builder.push(" AND "); }
            builder.push("service_name = ").push_bind(s.clone());
        }
        if let Some(t) = filter.start_time {
            if first { builder.push(" WHERE "); first = false; } else { builder.push(" AND "); }
            builder.push("created_timestamp >= ").push_bind(t);
        }
        if let Some(t) = filter.end_time {
            if first { builder.push(" WHERE "); first = false; } else { builder.push(" AND "); }
            builder.push("created_timestamp <= ").push_bind(t);
        }
        if let Some(true) = filter.is_main_only {
            if first { builder.push(" WHERE "); first = false; } else { builder.push(" AND "); }
            builder.push("is_main_interaction = true");
        }
    };

    // 1. Total count
    let mut count_builder = sqlx::QueryBuilder::new("SELECT COUNT(*) FROM ai_obs.telemetry_records");
    build_where(&mut count_builder);
    let total_records: i64 = match count_builder.build_query_scalar().fetch_one(&state.db).await {
        Ok(c) => c,
        Err(e) => {
            error!("Count error: {}", e);
            0
        }
    };
    let total_pages = (total_records as f64 / page_size as f64).ceil() as i64;

    // 2. Stats
    let mut stats_builder = sqlx::QueryBuilder::new("SELECT SUM(total_tokens) as tokens, AVG(latency_ms) as latency, SUM(estimated_cost) as cost FROM ai_obs.telemetry_records");
    build_where(&mut stats_builder);
    let (total_tokens, avg_latency, total_cost) = match stats_builder.build().fetch_one(&state.db).await {
        Ok(row) => (
            row.get::<Option<i64>, _>(0).unwrap_or(0), 
            row.get::<Option<f64>, _>(1).unwrap_or(0.0),
            row.get::<Option<f64>, _>(2).unwrap_or(0.0)
        ),
        Err(_) => (0, 0.0, 0.0),
    };

    // 3. List
    let mut list_builder = sqlx::QueryBuilder::new("SELECT * FROM ai_obs.telemetry_records");
    build_where(&mut list_builder);
    list_builder.push(" ORDER BY created_timestamp DESC LIMIT ").push_bind(page_size).push(" OFFSET ").push_bind(offset);

    let mut recent_traces = match list_builder.build_query_as::<TelemetryRecordDb>().fetch_all(&state.db).await {
        Ok(traces) => traces,
        Err(e) => {
            error!("Error fetching metrics: {}", e);
            return (StatusCode::INTERNAL_SERVER_ERROR, "Failed to fetch metrics").into_response();
        }
    };

    // Enrich records with prompt/response text from local files if missing
    for record in &mut recent_traces {
        if record.prompt_text.is_none() && record.is_main_interaction.unwrap_or(false) {
            if let Some(sid) = &record.session_id {
                let short_sid = sid.split('-').next().unwrap_or(sid);
                if let Some((p, r)) = extract_session_content(short_sid) {
                    record.prompt_text = Some(p.clone());
                    record.response_text = Some(r.clone());
                    
                    let db_clone = state.db.clone();
                    let record_id = record.id;
                    tokio::spawn(async move {
                        let _ = sqlx::query(
                            "UPDATE ai_obs.telemetry_records SET prompt_text = $1, response_text = $2 WHERE id = $3"
                        )
                        .bind(p)
                        .bind(r)
                        .bind(record_id)
                        .execute(&db_clone)
                        .await;
                    });
                }
            }
        }
    }

    Json(MetricsResponse {
        total_requests: total_records,
        total_tokens,
        total_cost,
        avg_latency_ms: avg_latency,
        recent_traces,
        total_pages,
        current_page: page,
    }).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        AnyValue, KeyValue, MetricFilter, OltpExportRequest, Resource, ResourceSpans, ScopeSpans,
        Span, TelemetryRecordDb,
    };
    use sqlx::postgres::PgPoolOptions;

    #[test]
    fn test_extract_tokens_and_model() {
        let payload = OltpExportRequest {
            resource_spans: Some(vec![ResourceSpans {
                resource: Some(Resource {
                    attributes: Some(vec![KeyValue {
                        key: "service.name".to_string(),
                        value: AnyValue {
                            string_value: Some("test-service".to_string()),
                            int_value: None,
                            double_value: None,
                        },
                    }]),
                }),
                scope_spans: Some(vec![ScopeSpans {
                    spans: Some(vec![Span {
                        name: Some("test-span".to_string()),
                        start_time_unix_nano: 1000000000,
                        end_time_unix_nano: 2000000000,
                        events: None,
                        attributes: Some(vec![
                            KeyValue {
                                key: "gen_ai.system".to_string(),
                                value: AnyValue {
                                    string_value: Some("openai".to_string()),
                                    int_value: None,
                                    double_value: None,
                                },
                            },
                            KeyValue {
                                key: "gen_ai.request.model".to_string(),
                                value: AnyValue {
                                    string_value: Some("gpt-4".to_string()),
                                    int_value: None,
                                    double_value: None,
                                },
                            },
                            KeyValue {
                                key: "gen_ai.usage.input_tokens".to_string(),
                                value: AnyValue {
                                    string_value: None,
                                    int_value: Some(10),
                                    double_value: None,
                                },
                            },
                            KeyValue {
                                key: "gen_ai.usage.output_tokens".to_string(),
                                value: AnyValue {
                                    string_value: None,
                                    int_value: Some(25),
                                    double_value: None,
                                },
                            },
                        ]),
                    }]),
                }]),
            }]),
        };

        let records = parse_otlp(payload, serde_json::json!({}));
        assert_eq!(records.len(), 1);
        let rec = &records[0];

        assert_eq!(rec.service_name, "test-service");
        assert_eq!(rec.provider, "openai");
        assert_eq!(rec.model_name, "gpt-4");
        assert_eq!(rec.prompt_tokens, 10);
        assert_eq!(rec.completion_tokens, 25);
        assert_eq!(rec.latency_ms, 1000.0);
    }

    #[tokio::test]
    async fn test_sqlx_queries_and_filters() {
        let _ = dotenvy::dotenv(); // Load .env file
        let db_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| "".to_string());
        if db_url.is_empty() {
            println!("Skipping DB test, no DATABASE_URL provided.");
            return;
        }

        let pool = PgPoolOptions::new().connect(&db_url).await;
        if pool.is_err() {
            println!("Skipping DB test, could not connect to database.");
            return;
        }
        let pool = pool.unwrap();

        // Ensure table exists (tests might run before migrations complete but we assume migrations ran)
        let _ = sqlx::migrate!("./migrations").run(&pool).await;

        let service = "test_service_db";
        let now = chrono::Utc::now();

        // 1. Insert a record
        sqlx::query(
            r#"
            INSERT INTO ai_obs.telemetry_records (
                service_name, model_name, provider, prompt_tokens, 
                completion_tokens, latency_ms, raw_attributes, content_events, created_timestamp, estimated_cost
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            "#,
        )
        .bind(service)
        .bind("test-model")
        .bind("test-provider")
        .bind(10)
        .bind(20)
        .bind(150.5_f64)
        .bind(serde_json::json!({}))
        .bind(serde_json::Value::Null)
        .bind(now)
        .bind(0.005)
        .execute(&pool)
        .await
        .expect("Failed to insert record");

        // 2. Query with filters (timestamp + service)
        let mut qb = sqlx::QueryBuilder::new(
            "SELECT id, created_timestamp, service_name, model_name, provider, prompt_tokens, completion_tokens, total_tokens, latency_ms FROM ai_obs.telemetry_records WHERE 1=1"
        );
        qb.push(" AND service_name = ");
        qb.push_bind(service);
        qb.push(" AND created_timestamp <= ");
        let future_time = chrono::Utc::now();
        qb.push_bind(future_time);

        let query = qb.build_query_as::<TelemetryRecordDb>();
        let records = query.fetch_all(&pool).await.expect("Failed to fetch");

        assert!(!records.is_empty(), "Should return at least one record");
        
        let inserted = records.iter().find(|r| r.service_name == service).unwrap();
        // BIGINT ID should map to i64
        let id: i64 = inserted.id;
        assert!(id > 0);
        assert_eq!(inserted.prompt_tokens, Some(10));
        assert_eq!(inserted.completion_tokens, Some(20));
        // total_tokens is STORED generated column
        assert_eq!(inserted.total_tokens, Some(30));
    }
}
