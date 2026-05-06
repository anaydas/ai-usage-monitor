# CLI Configuration Guide

This guide details how to point different AI coding CLI tools to `AI-Monitor-Local`.

The monitor listens on port `8080`, so the OTLP exporter endpoint will be `http://localhost:8080/v1/traces`.

## Gemini CLI
Gemini CLI requires enabling telemetry explicitly inside your `~/.gemini/settings.json` file.

Add the following block to your `settings.json`:
```json
  "telemetry": {
    "enabled": true,
    "target": "local",
    "otlpEndpoint": "http://localhost:8080/v1/traces",
    "otlpProtocol": "http"
  }
```
After modifying the JSON, any future `gemini` commands will automatically route telemetry to the ingestor!

## Claude Code
For Anthropic's Claude Code, export the standard variables before executing the commands.
```bash
export OTEL_TRACES_EXPORTER=otlp
export OTEL_EXPORTER_OTLP_ENDPOINT="http://localhost:8080"
export OTEL_SERVICE_NAME="claude-code-dev"
claude <commands>
```

## Codex
Configuring the `OTEL_EXPORTER_OTLP_ENDPOINT` handles the destination for traces.
```bash
export OTEL_EXPORTER_OTLP_TRACES_ENDPOINT="http://localhost:8080/v1/traces"
export OTEL_SERVICE_NAME="codex-local"
# execute codex script
```

> Note: `AI-Monitor-Local` specifically scans spans for attributes starting with `gen_ai.` to extract Prompt/Completion tokens. Ensure your tracing instrumentation conforms to the semantic conventions.
