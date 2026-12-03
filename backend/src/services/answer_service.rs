use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use chrono::Utc;
use validator::Validate;

use crate::{
    ai::evaluators::{validate_ai_evaluation, AnswerEvaluator},
    config::Settings,
    errors::{AppError, AppResult},
    models::{AnswerEvaluation, CriterionScores},
    repositories::{AnswerRepository, QuestionRepository},
    schemas::answer::{
        AnswerEvaluationResponse, AnswerHistoryQuery, EvaluateAnswerRequest, FrequencyItem,
        ImprovementResponse, PaginatedAnswerHistoryResponse, ScoreTrendPoint, TopicAverage,
        WeaknessesResponse,
    },
};

const ALLOWED_MODELS: &[&str] = &[
    "gemini-2.0-flash",
    "gemini-2.5-flash",
    "gemini-2.5-pro",
    "gemini-1.5-flash",
    "gemini-1.5-pro",
];

#[derive(Clone)]
pub struct AnswerService {
    answers: Arc<dyn AnswerRepository>,
    questions: Arc<dyn QuestionRepository>,
    evaluator: Arc<dyn AnswerEvaluator>,
    settings: Arc<Settings>,
}

impl AnswerService {
    pub fn new(
        answers: Arc<dyn AnswerRepository>,
        questions: Arc<dyn QuestionRepository>,
        evaluator: Arc<dyn AnswerEvaluator>,
        settings: Arc<Settings>,
    ) -> Self {
        Self {
            answers,
            questions,
            evaluator,
            settings,
        }
    }

    pub async fn evaluate_answer(
        &self,
        user_id: &str,
        req: EvaluateAnswerRequest,
    ) -> AppResult<AnswerEvaluationResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let (topic, question_text, question_id) = if let Some(qid) = &req.question_id {
            let q = self
                .questions
                .find_by_id(qid)
                .await?
                .ok_or_else(|| AppError::NotFound("Question not found".to_string()))?;

            if let Some(owner) = &q.created_by {
                if owner != user_id {
                    return Err(AppError::Forbidden(
                        "You do not have access to this private question".to_string(),
                    ));
                }
            }

            let resolved_qid = q.id_hex().unwrap_or_else(|| qid.clone());
            (
                req.topic.unwrap_or(q.topic),
                req.question_text.unwrap_or(q.question),
                Some(resolved_qid),
            )
        } else {
            let topic = req
                .topic
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .ok_or_else(|| {
                    AppError::Validation(
                        "Either question_id or topic + question_text must be provided".to_string(),
                    )
                })?;
            let q_text = req
                .question_text
                .map(|q| q.trim().to_string())
                .filter(|q| q.len() >= 10)
                .ok_or_else(|| {
                    AppError::Validation(
                        "question_text (min 10 chars) is required when question_id is omitted"
                            .to_string(),
                    )
                })?;
            (topic, q_text, None)
        };

        let model_used = self.resolve_model(req.model.as_deref())?;

        // Pull recent evaluations for personalized weakness context
        let (recent, _) = self.answers.list_by_user(user_id, None, 1, 5).await?;
        let recent_weaknesses: Vec<String> = recent
            .iter()
            .flat_map(|e| e.missing_concepts.iter().chain(e.incorrect_statements.iter()))
            .take(8)
            .cloned()
            .collect();

        let raw_ai = self
            .evaluator
            .evaluate_answer(
                &topic,
                &question_text,
                req.user_answer.trim(),
                &recent_weaknesses,
                Some(&model_used),
            )
            .await?;

        let validated = validate_ai_evaluation(raw_ai)?;

        let evaluation = AnswerEvaluation {
            id: None,
            user_id: user_id.to_string(),
            question_id,
            topic,
            question_text,
            user_answer: req.user_answer.trim().to_string(),
            model_used,
            overall_score: validated.overall_score,
            criterion_scores: validated.criterion_scores,
            correctness_analysis: validated.correctness_analysis,
            missing_concepts: validated.missing_concepts,
            incorrect_statements: validated.incorrect_statements,
            improved_interview_ready_answer: validated.improved_interview_ready_answer,
            simple_explanation: validated.simple_explanation,
            real_world_example: validated.real_world_example,
            code_example: validated.code_example,
            follow_up_questions: validated.follow_up_questions,
            recommended_topics: validated.recommended_topics,
            communication_issues: validated.communication_issues,
            created_at: Utc::now(),
        };

        let saved = self.answers.create(evaluation).await?;
        Ok(AnswerEvaluationResponse::from(saved))
    }

    pub async fn get_history(
        &self,
        user_id: &str,
        query: AnswerHistoryQuery,
    ) -> AppResult<PaginatedAnswerHistoryResponse> {
        let page = query.page.unwrap_or(1).max(1);
        let limit = query.limit.unwrap_or(20).clamp(1, 100);

        let (items, total) = self
            .answers
            .list_by_user(user_id, query.topic.as_deref(), page, limit)
            .await?;

        let total_pages = if total == 0 { 0 } else { total.div_ceil(limit) };

        Ok(PaginatedAnswerHistoryResponse {
            items: items.into_iter().map(AnswerEvaluationResponse::from).collect(),
            total,
            page,
            limit,
            total_pages,
        })
    }

    pub async fn get_by_id(
        &self,
        user_id: &str,
        id: &str,
    ) -> AppResult<AnswerEvaluationResponse> {
        let eval = self
            .answers
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("Evaluation not found".to_string()))?;

        if eval.user_id != user_id {
            return Err(AppError::Forbidden(
                "You do not have access to this evaluation".to_string(),
            ));
        }

        Ok(AnswerEvaluationResponse::from(eval))
    }

    pub async fn get_weaknesses(&self, user_id: &str) -> AppResult<WeaknessesResponse> {
        let evals = self.answers.list_all_by_user(user_id).await?;
        let total_evaluated = evals.len() as u64;

        let mut mistakes_map: HashMap<String, u64> = HashMap::new();
        let mut concepts_map: HashMap<String, u64> = HashMap::new();
        let mut comm_map: HashMap<String, u64> = HashMap::new();
        let mut rec_topics_map: HashMap<String, u64> = HashMap::new();
        let mut topic_scores: BTreeMap<String, (u64, u64)> = BTreeMap::new();

        for e in &evals {
            for m in &e.incorrect_statements {
                *mistakes_map.entry(m.clone()).or_insert(0) += 1;
            }
            for c in &e.missing_concepts {
                *concepts_map.entry(c.clone()).or_insert(0) += 1;
            }
            for comm in &e.communication_issues {
                *comm_map.entry(comm.clone()).or_insert(0) += 1;
            }
            if e.criterion_scores.interview_communication_quality < 65 {
                *comm_map
                    .entry("Low interview communication score (<65)".to_string())
                    .or_insert(0) += 1;
            }
            if e.criterion_scores.explanation_clarity < 65 {
                *comm_map
                    .entry("Low explanation clarity (<65)".to_string())
                    .or_insert(0) += 1;
            }
            for rt in &e.recommended_topics {
                *rec_topics_map.entry(rt.clone()).or_insert(0) += 1;
            }

            let entry = topic_scores.entry(e.topic.clone()).or_insert((0, 0));
            entry.0 += e.overall_score as u64;
            entry.1 += 1;
        }

        let knowledge_gaps = topic_scores
            .into_iter()
            .filter_map(|(topic, (sum, count))| {
                let avg = sum as f64 / count as f64;
                if avg < 70.0 {
                    Some(format!("{topic} (avg {:.1}/100)", avg))
                } else {
                    None
                }
            })
            .collect();

        Ok(WeaknessesResponse {
            total_evaluated,
            repeated_mistakes: sort_frequency(mistakes_map),
            weak_concepts: sort_frequency(concepts_map),
            communication_problems: sort_frequency(comm_map),
            knowledge_gaps,
            recommended_topics: sort_frequency(rec_topics_map),
        })
    }

    pub async fn get_improvement(&self, user_id: &str) -> AppResult<ImprovementResponse> {
        let evals = self.answers.list_all_by_user(user_id).await?;
        let total_evaluated = evals.len() as u64;

        if evals.is_empty() {
            return Ok(ImprovementResponse {
                total_evaluated: 0,
                average_overall_score: 0.0,
                latest_score: None,
                score_delta: None,
                trend_direction: "stable",
                criterion_averages: CriterionScores {
                    technical_accuracy: 0,
                    conceptual_understanding: 0,
                    explanation_clarity: 0,
                    completeness: 0,
                    real_world_relevance: 0,
                    interview_communication_quality: 0,
                },
                recent_scores: vec![],
                by_topic: vec![],
            });
        }

        let sum_overall: u64 = evals.iter().map(|e| e.overall_score as u64).sum();
        let average_overall_score = round1(sum_overall as f64 / total_evaluated as f64);
        let latest_score = evals.last().map(|e| e.overall_score);

        let (score_delta, trend_direction) = if evals.len() >= 2 {
            let mid = evals.len() / 2;
            let first_avg = evals[..mid]
                .iter()
                .map(|e| e.overall_score as f64)
                .sum::<f64>()
                / mid as f64;
            let second_avg = evals[mid..]
                .iter()
                .map(|e| e.overall_score as f64)
                .sum::<f64>()
                / (evals.len() - mid) as f64;
            let delta = round1(second_avg - first_avg);
            let dir = if delta > 2.0 {
                "improving"
            } else if delta < -2.0 {
                "declining"
            } else {
                "stable"
            };
            (Some(delta), dir)
        } else {
            (None, "stable")
        };

        let avg_criterion = |f: fn(&CriterionScores) -> u8| -> u8 {
            let sum: u64 = evals.iter().map(|e| f(&e.criterion_scores) as u64).sum();
            (sum as f64 / total_evaluated as f64).round() as u8
        };

        let criterion_averages = CriterionScores {
            technical_accuracy: avg_criterion(|c| c.technical_accuracy),
            conceptual_understanding: avg_criterion(|c| c.conceptual_understanding),
            explanation_clarity: avg_criterion(|c| c.explanation_clarity),
            completeness: avg_criterion(|c| c.completeness),
            real_world_relevance: avg_criterion(|c| c.real_world_relevance),
            interview_communication_quality: avg_criterion(|c| c.interview_communication_quality),
        };

        let recent_scores: Vec<ScoreTrendPoint> = evals
            .iter()
            .rev()
            .take(20)
            .rev()
            .map(|e| ScoreTrendPoint {
                evaluation_id: e.id_hex().unwrap_or_default(),
                topic: e.topic.clone(),
                overall_score: e.overall_score,
                created_at: e.created_at,
            })
            .collect();

        let mut topic_map: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        for e in &evals {
            let entry = topic_map.entry(e.topic.clone()).or_insert((0, 0));
            entry.0 += e.overall_score as u64;
            entry.1 += 1;
        }
        let by_topic = topic_map
            .into_iter()
            .map(|(topic, (sum, count))| TopicAverage {
                topic,
                attempts: count,
                average_score: round1(sum as f64 / count as f64),
            })
            .collect();

        Ok(ImprovementResponse {
            total_evaluated,
            average_overall_score,
            latest_score,
            score_delta,
            trend_direction,
            criterion_averages,
            recent_scores,
            by_topic,
        })
    }

    fn resolve_model(&self, requested: Option<&str>) -> AppResult<String> {
        let candidate = requested
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .unwrap_or(&self.settings.gemini_model);

        if ALLOWED_MODELS.contains(&candidate) || candidate == self.settings.gemini_model {
            Ok(candidate.to_string())
        } else {
            Err(AppError::BadRequest(format!(
                "Unsupported Gemini model '{candidate}'. Allowed: {}",
                ALLOWED_MODELS.join(", ")
            )))
        }
    }
}

fn sort_frequency(map: HashMap<String, u64>) -> Vec<FrequencyItem> {
    let mut items: Vec<FrequencyItem> = map
        .into_iter()
        .map(|(label, count)| FrequencyItem { label, count })
        .collect();
    items.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.label.cmp(&b.label)));
    items
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}
