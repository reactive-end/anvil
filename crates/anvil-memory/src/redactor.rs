//! Secret and `<private>` block redaction executed before any disk or DB write.

mod credentials;
mod pairs;

use crate::model::{MemoryChunkRecord, ObservationInput};

/// Strips `<private>...</private>` blocks and redacts known credentials/tokens.
pub fn redact_text(input: &str) -> String {
    pairs::redact(&credentials::redact(input))
}

/// Redacts all free-text fields in an `ObservationInput`.
pub fn redact_input(input: &ObservationInput) -> ObservationInput {
    ObservationInput {
        topic_key: input.topic_key.as_deref().map(redact_text),
        kind: input.kind,
        title: redact_text(&input.title),
        what: redact_text(&input.what),
        why: redact_text(&input.why),
        location: redact_text(&input.location),
        learned: redact_text(&input.learned),
        related_files: input.related_files.clone(),
        related_symbols: input.related_symbols.clone(),
        ttl_seconds: input.ttl_seconds,
        quotes: redact_quotes(&input.quotes),
    }
}

/// Redacts the quoted text; a quote that held a secret then no longer matches its file and the
/// memory reads as stale, which is the right outcome for it.
fn redact_quotes(quotes: &[crate::model::SourceQuote]) -> Vec<crate::model::SourceQuote> {
    quotes
        .iter()
        .map(|q| crate::model::SourceQuote { file: q.file.clone(), text: redact_text(&q.text) })
        .collect()
}

/// Redacts all free-text fields in a `MemoryChunkRecord` before ingestion.
pub fn redact_record(record: &MemoryChunkRecord) -> MemoryChunkRecord {
    MemoryChunkRecord {
        id: record.id.clone(),
        topic_key: redact_text(&record.topic_key),
        kind: record.kind,
        title: redact_text(&record.title),
        what: redact_text(&record.what),
        why: redact_text(&record.why),
        location: redact_text(&record.location),
        learned: redact_text(&record.learned),
        related_files: record.related_files.clone(),
        related_symbols: record.related_symbols.clone(),
        author: record.author.clone(),
        created_at: record.created_at,
        updated_at: record.updated_at,
        expires_at: record.expires_at,
        quotes: redact_quotes(&record.quotes),
    }
}
