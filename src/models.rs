use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// ---- DB Models ----

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct TelemetryRecordDb {
    pub id: i64,
    pub created_timestamp: DateTime<Utc>,
    pub service_name: String,
    pub model_name: String,
    pub provider: String,
    pub prompt_tokens: Option<i32>,
    pub completion_tokens: Option<i32>,
    pub total_tokens: Option<i32>,
    pub latency_ms: Option<f64>,
    pub session_id: Option<String>,
    pub is_main_interaction: Option<bool>,
    pub raw_payload: Option<serde_json::Value>,
    pub prompt_text: Option<String>,
    pub response_text: Option<String>,
    pub estimated_cost: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct MetricsResponse {
    pub total_requests: i64,
    pub total_tokens: i64,
    pub total_cost: f64,
    pub avg_latency_ms: f64,
    pub recent_traces: Vec<TelemetryRecordDb>,
    pub total_pages: i64,
    pub current_page: i64,
}

#[derive(Debug, Deserialize)]
pub struct MetricFilter {
    pub service_name: Option<String>,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
    pub is_main_only: Option<bool>,
}

// ---- Internal Model for Insertion ----
#[derive(Debug)]
pub struct TelemetryRecord {
    pub service_name: String,
    pub model_name: String,
    pub provider: String,
    pub prompt_tokens: i32,
    pub completion_tokens: i32,
    pub latency_ms: f64,
    pub raw_attributes: serde_json::Value,
    pub content_events: serde_json::Value,
    pub session_id: Option<String>,
    pub is_main_interaction: bool,
    pub raw_payload: serde_json::Value,
    pub prompt_text: Option<String>,
    pub response_text: Option<String>,
    pub estimated_cost: f64,
}

// ---- OTLP JSON Models (simplified) ----
#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct OltpExportRequest {
    pub resource_spans: Option<Vec<ResourceSpans>>,
    pub resource_metrics: Option<Vec<ResourceMetrics>>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ResourceSpans {
    pub resource: Option<Resource>,
    pub scope_spans: Option<Vec<ScopeSpans>>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ResourceMetrics {
    pub resource: Option<Resource>,
    pub scope_metrics: Option<Vec<ScopeMetrics>>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Resource {
    pub attributes: Option<Vec<KeyValue>>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ScopeSpans {
    pub spans: Option<Vec<Span>>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ScopeMetrics {
    pub metrics: Option<Vec<Metric>>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Metric {
    pub name: String,
    pub description: Option<String>,
    pub unit: Option<String>,
    pub sum: Option<MetricSum>,
    pub histogram: Option<MetricHistogram>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MetricSum {
    pub data_points: Vec<SumDataPoint>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SumDataPoint {
    pub as_int: Option<i64>,
    pub attributes: Option<Vec<KeyValue>>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MetricHistogram {
    pub data_points: Vec<HistogramDataPoint>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HistogramDataPoint {
    pub sum: Option<f64>,
    pub count: Option<u64>,
    pub attributes: Option<Vec<KeyValue>>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Span {
    pub name: Option<String>,
    #[serde(default)]
    pub start_time_unix_nano: u64,
    #[serde(default)]
    pub end_time_unix_nano: u64,
    pub attributes: Option<Vec<KeyValue>>,
    pub events: Option<Vec<serde_json::Value>>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct KeyValue {
    pub key: String,
    pub value: AnyValue,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AnyValue {
    pub string_value: Option<String>,
    pub int_value: Option<i64>,
    pub double_value: Option<f64>,
    pub bool_value: Option<bool>,
}
