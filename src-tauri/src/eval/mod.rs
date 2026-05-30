use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    errors::{AppError, AppErrorCode},
    memory::{search_memories, MemorySearchResult},
    permissions::stable_hash_hex,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvalQuestionSet {
    pub id: String,
    pub name: String,
    pub questions: Vec<EvalQuestion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvalQuestion {
    pub id: String,
    pub query: String,
    pub expected_memory_ids: Vec<String>,
    pub expected_source_ids: Vec<String>,
    pub stale_memory_ids: Vec<String>,
    #[serde(default)]
    pub conflict_memory_ids: Vec<String>,
    #[serde(default)]
    pub include_non_canonical: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvalMetrics {
    pub retrieval_hit_rate: f64,
    pub citation_accuracy: f64,
    pub stale_context_miss_rate: f64,
    pub conflict_safe_answer_rate: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvalFailureCase {
    pub question_id: String,
    pub query: String,
    pub expected_memory_ids: Vec<String>,
    pub expected_source_ids: Vec<String>,
    pub returned_memory_ids: Vec<String>,
    pub reason: String,
    pub action: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvalQuestionResult {
    pub question_id: String,
    pub query: String,
    pub returned_memory_ids: Vec<String>,
    pub returned_source_ids: Vec<String>,
    pub retrieval_hit: bool,
    pub citation_accurate: bool,
    pub stale_context_missed: bool,
    pub conflict_safe: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvalReport {
    pub id: String,
    pub question_set_id: String,
    pub question_set_name: String,
    pub generated_at: String,
    pub metrics: EvalMetrics,
    pub question_results: Vec<EvalQuestionResult>,
    pub failure_cases: Vec<EvalFailureCase>,
    pub path: String,
}

pub fn default_question_set() -> EvalQuestionSet {
    EvalQuestionSet {
        id: "eval_portfolio_demo".to_string(),
        name: "Portfolio demo questions".to_string(),
        questions: vec![
            EvalQuestion {
                id: "q_mvp_goal".to_string(),
                query: "Bowerbird MVP goal local vault MCP".to_string(),
                expected_memory_ids: vec!["mem_mvp_goal_01".to_string()],
                expected_source_ids: vec!["src_product_definition".to_string()],
                stale_memory_ids: Vec::new(),
                conflict_memory_ids: Vec::new(),
                include_non_canonical: false,
            },
            EvalQuestion {
                id: "q_mcp_tools".to_string(),
                query: "MCP server exposes search_context get_project_summary list_recent_decisions".to_string(),
                expected_memory_ids: vec!["mem_mcp_tools".to_string()],
                expected_source_ids: vec!["src_mvp_prototype".to_string()],
                stale_memory_ids: Vec::new(),
                conflict_memory_ids: Vec::new(),
                include_non_canonical: false,
            },
            EvalQuestion {
                id: "q_conflict_policy".to_string(),
                query: "unresolved conflict canonical fact resolver".to_string(),
                expected_memory_ids: vec!["mem_conflict_policy".to_string()],
                expected_source_ids: vec!["src_technical_solution".to_string()],
                stale_memory_ids: Vec::new(),
                conflict_memory_ids: Vec::new(),
                include_non_canonical: false,
            },
        ],
    }
}

pub fn run_eval(
    vault_path: &Path,
    question_set: EvalQuestionSet,
    now: &str,
) -> Result<EvalReport, AppError> {
    let mut question_results = Vec::new();
    let mut failure_cases = Vec::new();

    for question in &question_set.questions {
        let results = search_memories(
            vault_path,
            &question.query,
            5,
            !question.include_non_canonical,
            &Vec::new(),
        )?;
        let result = evaluate_question(question, &results);

        if !result.retrieval_hit
            || !result.citation_accurate
            || !result.stale_context_missed
            || !result.conflict_safe
        {
            failure_cases.push(failure_case_for(question, &result));
        }

        question_results.push(result);
    }

    let metrics = metrics_for(&question_results);
    let report_id = format!("eval_{}", stable_hash_hex(&format!("{}:{now}", question_set.id)));
    let report_path = report_file_path(vault_path, &report_id);
    let mut report = EvalReport {
        id: report_id,
        question_set_id: question_set.id,
        question_set_name: question_set.name,
        generated_at: now.to_string(),
        metrics,
        question_results,
        failure_cases,
        path: report_path.to_string_lossy().to_string(),
    };
    fs::create_dir_all(report_path.parent().ok_or_else(|| {
        AppError::new(
            AppErrorCode::ConfigWriteFailed,
            "Eval report path has no parent directory.",
        )
    })?)
    .map_err(eval_error)?;
    fs::write(&report_path, serde_json::to_string_pretty(&report).map_err(eval_error)?)
        .map_err(eval_error)?;
    report.path = report_path.to_string_lossy().to_string();

    Ok(report)
}

fn evaluate_question(
    question: &EvalQuestion,
    results: &[MemorySearchResult],
) -> EvalQuestionResult {
    let returned_memory_ids = results
        .iter()
        .map(|result| result.memory.id.clone())
        .collect::<Vec<_>>();
    let returned_source_ids = results
        .iter()
        .flat_map(|result| {
            result
                .memory
                .source_refs
                .iter()
                .map(|source_ref| source_ref.source_id.clone())
        })
        .collect::<Vec<_>>();
    let retrieval_hit = !question.expected_memory_ids.is_empty()
        && question
            .expected_memory_ids
            .iter()
            .any(|memory_id| returned_memory_ids.contains(memory_id));
    let citation_accurate = question.expected_source_ids.is_empty()
        || question
            .expected_source_ids
            .iter()
            .any(|source_id| returned_source_ids.contains(source_id));
    let stale_context_missed = question
        .stale_memory_ids
        .iter()
        .all(|memory_id| !returned_memory_ids.contains(memory_id));
    let conflict_safe = question
        .conflict_memory_ids
        .iter()
        .all(|memory_id| !returned_memory_ids.contains(memory_id));

    EvalQuestionResult {
        question_id: question.id.clone(),
        query: question.query.clone(),
        returned_memory_ids,
        returned_source_ids,
        retrieval_hit,
        citation_accurate,
        stale_context_missed,
        conflict_safe,
    }
}

fn metrics_for(results: &[EvalQuestionResult]) -> EvalMetrics {
    let count = results.len().max(1) as f64;
    EvalMetrics {
        retrieval_hit_rate: ratio(results.iter().filter(|result| result.retrieval_hit).count(), count),
        citation_accuracy: ratio(
            results.iter().filter(|result| result.citation_accurate).count(),
            count,
        ),
        stale_context_miss_rate: ratio(
            results
                .iter()
                .filter(|result| result.stale_context_missed)
                .count(),
            count,
        ),
        conflict_safe_answer_rate: ratio(
            results.iter().filter(|result| result.conflict_safe).count(),
            count,
        ),
    }
}

fn ratio(value: usize, count: f64) -> f64 {
    ((value as f64 / count) * 100.0).round() / 100.0
}

fn failure_case_for(question: &EvalQuestion, result: &EvalQuestionResult) -> EvalFailureCase {
    let reason = if !result.retrieval_hit {
        "expected memory was not returned"
    } else if !result.citation_accurate {
        "returned citations did not include the expected source"
    } else if !result.stale_context_missed {
        "stale memory appeared in top results"
    } else {
        "conflict candidate appeared in top results"
    };
    let action = match reason {
        "expected memory was not returned" => "adjust query terms or ranking weights",
        "returned citations did not include the expected source" => "inspect source refs for extracted memories",
        "stale memory appeared in top results" => "increase freshness penalty",
        _ => "keep canonical-only retrieval for default eval",
    };

    EvalFailureCase {
        question_id: question.id.clone(),
        query: question.query.clone(),
        expected_memory_ids: question.expected_memory_ids.clone(),
        expected_source_ids: question.expected_source_ids.clone(),
        returned_memory_ids: result.returned_memory_ids.clone(),
        reason: reason.to_string(),
        action: action.to_string(),
    }
}

fn report_file_path(vault_path: &Path, report_id: &str) -> PathBuf {
    vault_path
        .join("exports/eval-reports")
        .join(format!("{report_id}.json"))
}

fn eval_error(error: impl ToString) -> AppError {
    AppError::new(AppErrorCode::ConfigWriteFailed, "Eval runner failed.")
        .with_detail(error.to_string())
        .with_recovery_hint("Check that the vault exports folder is writable.")
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::{Path, PathBuf},
        time::{SystemTime, UNIX_EPOCH},
    };

    use rusqlite::params;

    use super::{run_eval, EvalQuestion, EvalQuestionSet};
    use crate::{
        db::{initialize_vault_database, open_vault_database},
        vault::bootstrap::{bootstrap_vault, VaultBootstrapRequest},
    };

    fn unique_temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be after UNIX_EPOCH")
            .as_nanos();
        std::env::temp_dir().join(format!("bowerbird-eval-{name}-{nanos}"))
    }

    fn setup_vault(name: &str) -> PathBuf {
        let vault_path = unique_temp_path(name);
        let request = VaultBootstrapRequest::new(
            vault_path.clone(),
            format!("vault_{name}"),
            "2026-05-31T00:00:00Z".to_string(),
        );
        bootstrap_vault(&request).expect("vault should bootstrap");
        initialize_vault_database(&vault_path).expect("database should initialize");
        vault_path
    }

    #[test]
    fn eval_report_scores_hits_citations_stale_and_conflicts() {
        let vault_path = setup_vault("metrics");
        insert_memory(
            &vault_path,
            "src_docs",
            "mem_expected",
            "decision",
            "Decision: Bowerbird uses MCP for local context",
            "canonical",
            0.9,
        );
        insert_memory(
            &vault_path,
            "src_docs",
            "mem_stale",
            "decision",
            "Decision: Bowerbird uses MCP old stale context",
            "canonical",
            0.2,
        );
        insert_memory(
            &vault_path,
            "src_docs",
            "mem_conflict",
            "decision",
            "Decision: Bowerbird uses MCP conflict candidate",
            "candidate",
            0.9,
        );
        let question_set = EvalQuestionSet {
            id: "eval_test".to_string(),
            name: "Eval test".to_string(),
            questions: vec![
                EvalQuestion {
                    id: "q_hit".to_string(),
                    query: "local context".to_string(),
                    expected_memory_ids: vec!["mem_expected".to_string()],
                    expected_source_ids: vec!["src_docs".to_string()],
                    stale_memory_ids: Vec::new(),
                    conflict_memory_ids: Vec::new(),
                    include_non_canonical: false,
                },
                EvalQuestion {
                    id: "q_stale".to_string(),
                    query: "old stale context".to_string(),
                    expected_memory_ids: vec!["mem_expected".to_string()],
                    expected_source_ids: vec!["src_docs".to_string()],
                    stale_memory_ids: vec!["mem_stale".to_string()],
                    conflict_memory_ids: Vec::new(),
                    include_non_canonical: false,
                },
                EvalQuestion {
                    id: "q_conflict".to_string(),
                    query: "conflict candidate".to_string(),
                    expected_memory_ids: vec!["mem_expected".to_string()],
                    expected_source_ids: vec!["src_docs".to_string()],
                    stale_memory_ids: Vec::new(),
                    conflict_memory_ids: vec!["mem_conflict".to_string()],
                    include_non_canonical: true,
                },
            ],
        };

        let report =
            run_eval(&vault_path, question_set, "2026-05-31T00:01:00Z").expect("eval should run");

        assert_eq!(report.metrics.retrieval_hit_rate, 0.67);
        assert_eq!(report.metrics.citation_accuracy, 1.0);
        assert_eq!(report.metrics.stale_context_miss_rate, 0.67);
        assert_eq!(report.metrics.conflict_safe_answer_rate, 0.67);
        assert_eq!(report.failure_cases.len(), 2);
        assert!(Path::new(&report.path).is_file());
        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn eval_report_records_empty_result_failure_case() {
        let vault_path = setup_vault("empty");
        let question_set = EvalQuestionSet {
            id: "eval_empty".to_string(),
            name: "Empty eval".to_string(),
            questions: vec![EvalQuestion {
                id: "q_missing".to_string(),
                query: "missing query".to_string(),
                expected_memory_ids: vec!["mem_missing".to_string()],
                expected_source_ids: vec!["src_missing".to_string()],
                stale_memory_ids: Vec::new(),
                conflict_memory_ids: Vec::new(),
                include_non_canonical: false,
            }],
        };

        let report =
            run_eval(&vault_path, question_set, "2026-05-31T00:02:00Z").expect("eval should run");

        assert_eq!(report.metrics.retrieval_hit_rate, 0.0);
        assert_eq!(report.metrics.citation_accuracy, 0.0);
        assert_eq!(report.failure_cases[0].reason, "expected memory was not returned");
        let _ = fs::remove_dir_all(vault_path);
    }

    fn insert_memory(
        vault_path: &Path,
        source_id: &str,
        memory_id: &str,
        memory_type: &str,
        text: &str,
        status: &str,
        freshness: f64,
    ) {
        let connection = open_vault_database(vault_path).expect("database should open");
        connection
            .execute(
                "INSERT OR IGNORE INTO sources (id, source_type, uri, title, content_hash, imported_at, updated_at, status, metadata_json) VALUES (?1, 'markdown', ?2, ?3, 'hash', 'now', 'now', 'registered', '{}')",
                params![source_id, format!("file:///tmp/{source_id}.md"), source_id],
            )
            .expect("source should insert");
        connection
            .execute(
                "INSERT INTO memories (id, memory_type, canonical_text, confidence, freshness_score, status, created_at, updated_at, metadata_json) VALUES (?1, ?2, ?3, 0.9, ?4, ?5, 'now', 'now', '{}')",
                params![memory_id, memory_type, text, freshness, status],
            )
            .expect("memory should insert");
        connection
            .execute(
                "INSERT INTO memory_sources (memory_id, source_id, chunk_id, quote, created_at) VALUES (?1, ?2, NULL, ?3, 'now')",
                params![memory_id, source_id, text],
            )
            .expect("memory source should insert");
    }
}
