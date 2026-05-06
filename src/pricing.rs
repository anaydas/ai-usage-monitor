pub fn calculate_cost(provider: &str, model: &str, prompt_tokens: i32, completion_tokens: i32) -> f64 {
    let p_tokens = prompt_tokens as f64;
    let c_tokens = completion_tokens as f64;

    let provider_lower = provider.to_lowercase();
    let model_lower = model.to_lowercase();

    match (provider_lower.as_str(), model_lower.as_str()) {
        ("openai", "gpt-4o") | ("openai", "gpt-4o-2024-05-13") => {
            // $5.00 per 1M prompt, $15.00 per 1M completion
            (p_tokens / 1_000_000.0) * 5.0 + (c_tokens / 1_000_000.0) * 15.0
        }
        ("openai", "gpt-4-turbo") | ("openai", "gpt-4-turbo-preview") => {
            // $10.00 per 1M prompt, $30.00 per 1M completion
            (p_tokens / 1_000_000.0) * 10.0 + (c_tokens / 1_000_000.0) * 30.0
        }
        ("openai", m) if m.contains("gpt-3.5-turbo") => {
            // $0.50 per 1M prompt, $1.50 per 1M completion
            (p_tokens / 1_000_000.0) * 0.5 + (c_tokens / 1_000_000.0) * 1.5
        }
        ("google", m) if m.contains("gemini-1.5-pro") => {
            // $3.50 per 1M prompt, $10.50 per 1M completion
            (p_tokens / 1_000_000.0) * 3.5 + (c_tokens / 1_000_000.0) * 10.5
        }
        ("google", m) if m.contains("gemini-1.5-flash") => {
            // $0.075 per 1M prompt, $0.30 per 1M completion
            (p_tokens / 1_000_000.0) * 0.075 + (c_tokens / 1_000_000.0) * 0.30
        }
        ("anthropic", m) if m.contains("claude-3-opus") => {
            // $15.00 per 1M prompt, $75.00 per 1M completion
            (p_tokens / 1_000_000.0) * 15.0 + (c_tokens / 1_000_000.0) * 75.0
        }
        ("anthropic", m) if m.contains("claude-3-5-sonnet") || m.contains("claude-3-sonnet") => {
            // $3.00 per 1M prompt, $15.00 per 1M completion
            (p_tokens / 1_000_000.0) * 3.0 + (c_tokens / 1_000_000.0) * 15.0
        }
        ("anthropic", m) if m.contains("claude-3-haiku") => {
            // $0.25 per 1M prompt, $1.25 per 1M completion
            (p_tokens / 1_000_000.0) * 0.25 + (c_tokens / 1_000_000.0) * 1.25
        }
        _ => 0.0,
    }
}
