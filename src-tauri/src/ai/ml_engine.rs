use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HabitRecord {
    pub id: String,
    pub context_key: String, // e.g. "Afternoon|coding"
    pub context_label: String,
    pub action_id: String,   // e.g. "pomodoro:25", "open:vscode", "prop:coffee"
    pub label: String,
    pub command_text: String,
    pub hits: u32,
    pub accepts: u32,
    pub dismissals: u32,
    pub confidence: f64,
    pub auto_run: bool,
    pub last_triggered_epoch: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaughtMacro {
    pub id: String,
    pub trigger_phrase: String,
    pub action_command: String,
    pub uses: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearnedFact {
    pub id: String,
    pub statement: String,
    pub created_epoch: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodoItemDto {
    pub id: String,
    pub text: String,
    pub done: bool,
    pub created_epoch: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReminderItemDto {
    pub id: String,
    pub text: String,
    pub due_epoch: u64,
    pub fired: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IntentClassStats {
    pub doc_count: u32,
    pub total_tokens: u32,
    pub token_counts: HashMap<String, u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MlBrain {
    pub schema_version: u32,
    pub training_updates: u32,
    pub classes: HashMap<String, IntentClassStats>,
    pub vocab: HashSet<String>,
    pub habits: Vec<HabitRecord>,
    pub markov_transitions: HashMap<String, HashMap<String, u32>>,
    pub last_action_id: Option<String>,
    pub last_action_epoch: u64,
    pub taught_macros: Vec<TaughtMacro>,
    pub learned_facts: Vec<LearnedFact>,
    pub todos: Vec<TodoItemDto>,
    pub reminders: Vec<ReminderItemDto>,
    /// Context -> Preferred mood/prop reinforcement rewards
    pub mood_q_values: HashMap<String, HashMap<String, f64>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MlBrainSummaryDto {
    pub training_updates: u32,
    pub vocab_size: usize,
    pub intent_count: usize,
    pub habits: Vec<HabitRecord>,
    pub taught_macros: Vec<TaughtMacro>,
    pub learned_facts: Vec<LearnedFact>,
    pub todos: Vec<TodoItemDto>,
    pub reminders: Vec<ReminderItemDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IntentPredictionDto {
    pub intent: String,
    pub confidence: f64,
}

pub fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Tokenizes input into unigrams and word bigrams for Multinomial Naive Bayes classification.
pub fn tokenize_features(text: &str) -> Vec<String> {
    let clean: String = text
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '*' || c == '/' || c == '%' {
                c
            } else {
                ' '
            }
        })
        .collect();

    let words: Vec<String> = clean
        .split_whitespace()
        .filter(|w| !w.is_empty())
        .map(|w| w.to_string())
        .collect();

    let mut feats = words.clone();
    for pair in words.windows(2) {
        feats.push(format!("{}_{}", pair[0], pair[1]));
    }
    if text.chars().any(|c| c.is_ascii_digit()) {
        feats.push("__has_digit__".to_string());
    }
    if text.contains('+') || text.contains('*') || text.contains('/') || text.contains('%') {
        feats.push("__has_math_op__".to_string());
    }
    feats
}

impl Default for MlBrain {
    fn default() -> Self {
        let mut brain = Self {
            schema_version: 1,
            training_updates: 0,
            classes: HashMap::new(),
            vocab: HashSet::new(),
            habits: Vec::new(),
            markov_transitions: HashMap::new(),
            last_action_id: None,
            last_action_epoch: 0,
            taught_macros: Vec::new(),
            learned_facts: Vec::new(),
            todos: Vec::new(),
            reminders: Vec::new(),
            mood_q_values: HashMap::new(),
        };
        brain.seed_initial_training();
        brain
    }
}

impl MlBrain {
    pub fn load_or_init(config_dir: &Path) -> Self {
        let path = Self::file_path(config_dir);
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut parsed) = serde_json::from_str::<MlBrain>(&raw) {
                if parsed.classes.is_empty() {
                    parsed.seed_initial_training();
                }
                // Drop corrupted macros/habits from earlier syntax collisions
                parsed.taught_macros.retain(|m| {
                    let ac = m.action_command.to_ascii_lowercase();
                    !ac.contains("remember that") && !ac.contains("type youtube.com in search bar")
                });
                parsed.habits.retain(|h| !h.action_id.starts_with("macro:macro-1797501999"));
                return parsed;
            }
        }
        let fresh = Self::default();
        let _ = fresh.save(config_dir);
        fresh
    }

    pub fn file_path(config_dir: &Path) -> PathBuf {
        config_dir.join("ml_brain.json")
    }

    pub fn save(&self, config_dir: &Path) -> Result<(), String> {
        fs::create_dir_all(config_dir).map_err(|e| e.to_string())?;
        let target = Self::file_path(config_dir);
        let tmp = config_dir.join("ml_brain.json.tmp");
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        if target.exists() {
            let _ = fs::remove_file(&target);
        }
        fs::rename(&tmp, &target).map_err(|e| e.to_string())
    }

    pub fn seed_initial_training(&mut self) {
        let seeds: &[(&str, &str)] = &[
            // open_app
            ("open calculator", "open_app"),
            ("launch notepad", "open_app"),
            ("start vs code", "open_app"),
            ("open browser", "open_app"),
            ("open terminal powershell", "open_app"),
            ("open files explorer d drive", "open_app"),
            ("open downloads folder", "open_app"),
            ("launch spotify music", "open_app"),
            ("open settings", "open_app"),
            ("open paint", "open_app"),
            ("open whatsapp", "open_app"),
            ("open vlc media player", "open_app"),
            ("open notepad and write a paragraph about you", "open_app"),
            ("open youtube in google chrome", "open_app"),
            ("open gmail in chrome", "open_app"),
            // play_media
            ("open youtube in google chrome and play animator vs animation", "play_media"),
            ("play a video of lofi beats on youtube", "play_media"),
            ("watch cute cats video on youtube in chrome", "play_media"),
            ("open spotify and play veezha veera", "play_media"),
            ("play song on spotify", "play_media"),
            ("play music video on youtube", "play_media"),
            // calculate
            ("calculate 15% of 2400", "calculate"),
            ("what is 45 * 18", "calculate"),
            ("solve 128 + 256 / 4", "calculate"),
            ("sqrt(144) + 10", "calculate"),
            ("convert 10 km to miles", "calculate"),
            ("convert 72 f to c", "calculate"),
            ("compute 2500 - 18%", "calculate"),
            ("calc 99 * 99", "calculate"),
            // pomodoro
            ("start pomodoro focus timer", "pomodoro"),
            ("set a 25 minute work timer", "pomodoro"),
            ("start timer for 15 minutes", "pomodoro"),
            ("focus mode break timer", "pomodoro"),
            ("stop focus timer", "pomodoro"),
            // todo
            ("add task finish report", "todo"),
            ("new todo buy groceries", "todo"),
            ("remind my tasks list", "todo"),
            ("complete task finish report", "todo"),
            ("mark task done", "todo"),
            ("show my todo list", "todo"),
            // reminder
            ("remind me in 10 minutes to drink water", "reminder"),
            ("set a reminder for 15m stretch", "reminder"),
            ("alert me after 30 mins check oven", "reminder"),
            ("schedule reminder call mom", "reminder"),
            // system_info
            ("how much ram is being used", "system_info"),
            ("check battery percentage", "system_info"),
            ("what time is it right now", "system_info"),
            ("system status cpu memory desktop", "system_info"),
            ("what app am i using right now", "system_info"),
            // web_search
            ("search google for rust tauri docs", "web_search"),
            ("look up python machine learning tutorial", "web_search"),
            ("search web weather today", "web_search"),
            ("google latest ai news", "web_search"),
            // companion_action
            ("dance for me mika", "companion_action"),
            ("wave hello jump around", "companion_action"),
            ("sit on window edge take a nap", "companion_action"),
            ("drink coffee laptop book camera", "companion_action"),
            ("change mood happy excited sleepy", "companion_action"),
            // remember_fact
            ("remember my dev server port is 5173", "remember_fact"),
            ("save note my github username is", "remember_fact"),
            ("remember that coffee is my favorite", "remember_fact"),
            ("when i say work mode open vscode", "teach_macro"),
            ("teach shortcut when i say chill launch browser", "teach_macro"),
            // general_qa
            ("explain how binary search works", "general_qa"),
            ("what is an async function in rust", "general_qa"),
            ("give me productivity tips", "general_qa"),
            ("hello mika how are you", "general_qa"),
            ("tell me a joke", "general_qa"),
        ];

        for &(phrase, intent) in seeds {
            self.train_sample_internal(phrase, intent, 1, false);
        }
    }

    pub fn train_sample(&mut self, text: &str, intent: &str, weight: u32) {
        self.train_sample_internal(text, intent, weight.max(1), true);
    }

    fn train_sample_internal(&mut self, text: &str, intent: &str, weight: u32, count_as_user: bool) {
        let feats = tokenize_features(text);
        if feats.is_empty() {
            return;
        }
        let entry = self.classes.entry(intent.to_string()).or_default();
        entry.doc_count = entry.doc_count.saturating_add(weight);
        for tok in feats {
            entry.total_tokens = entry.total_tokens.saturating_add(weight);
            let cnt = entry.token_counts.entry(tok.clone()).or_insert(0);
            *cnt = cnt.saturating_add(weight);
            self.vocab.insert(tok);
        }
        if count_as_user {
            self.training_updates = self.training_updates.saturating_add(1);
        }
    }

    /// Classifies user utterance into ranked intent + posterior softmax confidence using Laplace-smoothed MNB.
    pub fn classify_intent(&self, text: &str) -> IntentPredictionDto {
        let feats = tokenize_features(text);
        let total_docs: f64 = self
            .classes
            .values()
            .map(|c| c.doc_count as f64)
            .sum::<f64>()
            .max(1.0);
        let vocab_n = (self.vocab.len() as f64).max(1.0);

        let mut scores: Vec<(String, f64)> = Vec::new();
        for (intent, st) in &self.classes {
            let log_prior = ((st.doc_count as f64) / total_docs).max(1e-6).ln();
            let denom = st.total_tokens as f64 + vocab_n;
            let mut log_lik = log_prior;
            for tok in &feats {
                let c = *st.token_counts.get(tok).unwrap_or(&0) as f64;
                log_lik += ((c + 1.0) / denom).ln();
            }
            scores.push((intent.clone(), log_lik));
        }

        if scores.is_empty() {
            return IntentPredictionDto {
                intent: "general_qa".to_string(),
                confidence: 0.5,
            };
        }

        let max_log = scores
            .iter()
            .map(|(_, s)| *s)
            .fold(f64::NEG_INFINITY, f64::max);
        let mut sum_exp = 0.0;
        let exps: Vec<(String, f64)> = scores
            .into_iter()
            .map(|(k, v)| {
                let e = (v - max_log).exp();
                sum_exp += e;
                (k, e)
            })
            .collect();

        let mut best_intent = "general_qa".to_string();
        let mut best_prob = 0.0;
        for (k, e) in exps {
            let p = if sum_exp > 0.0 { e / sum_exp } else { 0.0 };
            if p > best_prob {
                best_prob = p;
                best_intent = k;
            }
        }

        IntentPredictionDto {
            intent: best_intent,
            confidence: (best_prob * 100.0).round() / 100.0,
        }
    }

    /// Online contextual habit learning + 1-step Markov action transition recording.
    pub fn record_context_action(
        &mut self,
        time_label: &str,
        app_category: &str,
        action_id: &str,
        label: &str,
        command_text: &str,
    ) {
        let now = now_epoch();
        let ctx_key = format!("{time_label}|{app_category}");
        let ctx_label = format!("{time_label} • {app_category}");
        let hid = format!("{ctx_key}::{action_id}");

        if let Some(prev) = &self.last_action_id {
            if now.saturating_sub(self.last_action_epoch) < 1200 && prev != action_id {
                let next_map = self.markov_transitions.entry(prev.clone()).or_default();
                let c = next_map.entry(action_id.to_string()).or_insert(0);
                *c = c.saturating_add(1);
            }
        }
        self.last_action_id = Some(action_id.to_string());
        self.last_action_epoch = now;

        if let Some(existing) = self.habits.iter_mut().find(|h| h.id == hid) {
            existing.hits = existing.hits.saturating_add(1);
            existing.accepts = existing.accepts.saturating_add(1);
            existing.last_triggered_epoch = now;
            existing.confidence = Self::recompute_confidence(existing.hits, existing.accepts, existing.dismissals);
        } else {
            let conf = Self::recompute_confidence(1, 1, 0);
            self.habits.push(HabitRecord {
                id: hid,
                context_key: ctx_key,
                context_label: ctx_label,
                action_id: action_id.to_string(),
                label: label.to_string(),
                command_text: command_text.to_string(),
                hits: 1,
                accepts: 1,
                dismissals: 0,
                confidence: conf,
                auto_run: false,
                last_triggered_epoch: now,
            });
        }
        self.training_updates = self.training_updates.saturating_add(1);
    }

    fn recompute_confidence(hits: u32, accepts: u32, dismissals: u32) -> f64 {
        // Beta-Bernoulli posterior mean smoothed with prior alpha=2, beta=2.5 * exposure
        let pos = accepts as f64 + 0.35 * hits as f64;
        let neg = dismissals as f64 * 1.4 + 2.4;
        let raw = pos / (pos + neg);
        ((raw * 100.0).round() / 100.0).clamp(0.05, 0.99)
    }

    pub fn record_habit_feedback(&mut self, habit_id: &str, accepted: bool) {
        if let Some(h) = self.habits.iter_mut().find(|x| x.id == habit_id) {
            if accepted {
                h.accepts = h.accepts.saturating_add(1);
                h.hits = h.hits.saturating_add(1);
            } else {
                h.dismissals = h.dismissals.saturating_add(1);
            }
            h.last_triggered_epoch = now_epoch();
            h.confidence = Self::recompute_confidence(h.hits, h.accepts, h.dismissals);
            self.training_updates = self.training_updates.saturating_add(1);
        }
    }

    /// Predicts best contextually-learned habit (from contextual frequency or Markov transition)
    /// when confidence exceeds threshold and it wasn't just triggered recently.
    pub fn best_habit_for_context(&self, time_label: &str, app_category: &str) -> Option<HabitRecord> {
        let now = now_epoch();
        let ctx_key = format!("{time_label}|{app_category}");

        let mut candidates: Vec<&HabitRecord> = self
            .habits
            .iter()
            .filter(|h| {
                h.context_key == ctx_key
                    && h.confidence >= 0.48
                    && h.hits >= 2
                    && now.saturating_sub(h.last_triggered_epoch) >= 180
            })
            .collect();

        // Fallback to category-wide or Markov transition if exact context hasn't converged yet
        if candidates.is_empty() {
            candidates = self
                .habits
                .iter()
                .filter(|h| {
                    h.context_key.ends_with(&format!("|{app_category}"))
                        && h.confidence >= 0.52
                        && h.hits >= 2
                        && now.saturating_sub(h.last_triggered_epoch) >= 240
                })
                .collect();
        }

        candidates.sort_by(|a, b| {
            b.confidence
                .partial_cmp(&a.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        candidates.first().cloned().cloned()
    }

    pub fn update_mood_reward(&mut self, app_category: &str, action_or_mood: &str, delta: f64) {
        let m = self.mood_q_values.entry(app_category.to_string()).or_default();
        let q = m.entry(action_or_mood.to_string()).or_insert(0.0);
        // Incremental Q-update: Q <- Q + alpha * (r - Q)
        *q = (*q + 0.25 * (delta - *q)).clamp(-1.0, 1.0);
        self.training_updates = self.training_updates.saturating_add(1);
    }

    pub fn match_taught_macro(&self, input: &str) -> Option<TaughtMacro> {
        let in_tokens: HashSet<String> = tokenize_features(input).into_iter().collect();
        let mut best: Option<(f64, &TaughtMacro)> = None;
        let norm_input = input.trim().to_ascii_lowercase();

        for m in &self.taught_macros {
            let trig = m.trigger_phrase.trim().to_ascii_lowercase();
            if trig.is_empty() {
                continue;
            }
            if norm_input == trig {
                return Some(m.clone());
            }
            let trig_tokens: HashSet<String> = tokenize_features(&trig).into_iter().collect();
            if trig_tokens.is_empty() {
                continue;
            }
            let inter = in_tokens.intersection(&trig_tokens).count() as f64;
            let union = in_tokens.union(&trig_tokens).count() as f64;
            let jaccard = if union > 0.0 { inter / union } else { 0.0 };
            if jaccard >= 0.80 {
                if best.map(|(s, _)| jaccard > s).unwrap_or(true) {
                    best = Some((jaccard, m));
                }
            }
        }
        best.map(|(_, m)| m.clone())
    }

    pub fn find_relevant_fact(&self, query: &str) -> Option<String> {
        let q_tokens: HashSet<String> = query
            .to_ascii_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| w.len() >= 3)
            .map(|w| w.to_string())
            .collect();
        if q_tokens.is_empty() {
            return None;
        }
        let mut best_score = 0.0f64;
        let mut best_fact: Option<&str> = None;
        for f in &self.learned_facts {
            let f_tokens: HashSet<String> = f
                .statement
                .to_ascii_lowercase()
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|w| w.len() >= 3)
                .map(|w| w.to_string())
                .collect();
            let overlap = q_tokens.intersection(&f_tokens).count() as f64;
            let denom = (q_tokens.len().min(f_tokens.len()) as f64).max(1.0);
            let score = overlap / denom;
            if score >= 0.34 && score > best_score {
                best_score = score;
                best_fact = Some(&f.statement);
            }
        }
        best_fact.map(|s| s.to_string())
    }

    pub fn summary(&self) -> MlBrainSummaryDto {
        MlBrainSummaryDto {
            training_updates: self.training_updates,
            vocab_size: self.vocab.len(),
            intent_count: self.classes.len(),
            habits: self.habits.clone(),
            taught_macros: self.taught_macros.clone(),
            learned_facts: self.learned_facts.clone(),
            todos: self.todos.clone(),
            reminders: self.reminders.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_intents_and_learns_online() {
        let mut brain = MlBrain::default();
        assert_eq!(brain.classify_intent("open calculator").intent, "open_app");
        assert_eq!(brain.classify_intent("calculate 15% of 2400").intent, "calculate");
        assert_eq!(brain.classify_intent("start pomodoro timer 25m").intent, "pomodoro");

        // Teach brand new phrasing online
        for _ in 0..4 {
            brain.train_sample("spin up dev workbench", "open_app", 2);
        }
        assert_eq!(brain.classify_intent("spin up dev workbench").intent, "open_app");
    }

    #[test]
    fn learns_and_predicts_contextual_habits() {
        let mut brain = MlBrain::default();
        for _ in 0..3 {
            brain.record_context_action(
                "Afternoon",
                "coding",
                "pomodoro:25",
                "Start 25m Focus Timer",
                "start 25 minute pomodoro timer",
            );
        }
        // Reset last_triggered_epoch to simulate cooldown elapsed
        brain.habits[0].last_triggered_epoch = 0;
        let pred = brain.best_habit_for_context("Afternoon", "coding").unwrap();
        assert_eq!(pred.action_id, "pomodoro:25");
        assert!(pred.confidence >= 0.48);
    }

    #[test]
    fn taught_macro_does_not_hijack_longer_youtube_command() {
        let mut brain = MlBrain::default();
        brain.taught_macros.push(TaughtMacro {
            id: "m1".to_string(),
            trigger_phrase: "open youtube".to_string(),
            action_command: "open notepad".to_string(),
            uses: 0,
        });
        assert!(brain.match_taught_macro("open youtube").is_some());
        assert!(brain
            .match_taught_macro("open youtube in google chrome and play a video of animator vs animations video")
            .is_none());
    }
}
