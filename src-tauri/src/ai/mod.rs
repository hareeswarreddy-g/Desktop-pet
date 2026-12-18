pub mod actions;
pub mod calculator;
pub mod llm;
pub mod ml_engine;
pub mod whatsapp;

use crate::ai::actions::{
    compose_offline_notepad_text, detect_requested_browser, extract_notepad_write_topic,
    launch_known_app, offline_qa_lookup, open_web_search, play_spotify_request,
    play_youtube_request, system_status_reply, write_and_open_in_notepad,
};
use crate::ai::calculator::evaluate_math_or_unit;
use crate::ai::llm::{call_external_llm, LlmProviderConfig};
use crate::ai::ml_engine::{
    now_epoch, HabitRecord, LearnedFact, MlBrain, MlBrainSummaryDto, ReminderItemDto,
    TaughtMacro, TodoItemDto,
};
use crate::win32::awareness::read_desktop_context;
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize)]
pub struct AssistantResponseDto {
    pub reply: String,
    pub predicted_intent: String,
    pub confidence: f64,
    pub executed_action: Option<String>,
    pub trigger_anim: Option<String>,
    pub set_mood: Option<String>,
    pub set_prop: Option<String>,
    pub start_pomodoro_mins: Option<u32>,
    pub stop_pomodoro: bool,
    pub provider_used: String,
    pub brain_summary: MlBrainSummaryDto,
}

pub fn extract_minutes(s: &str, default_mins: u32) -> u32 {
    let lower = s.to_ascii_lowercase();
    for tok in lower.split_whitespace() {
        let digits: String = tok.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            if let Ok(v) = digits.parse::<u32>() {
                if (1..=240).contains(&v) {
                    return v;
                }
            }
        }
    }
    default_mins
}

fn parse_teach_macro(raw: &str) -> Option<(String, String)> {
    let lower = raw.to_ascii_lowercase();
    let idx = lower.find("when i say ")?;
    let rest = &raw[idx + 11..];
    // Split at comma or " then " or " -> " or " do "
    for sep in [",", " then ", " -> ", " do "] {
        if let Some(pos) = rest.to_ascii_lowercase().find(sep) {
            let trigger = rest[..pos].trim().trim_matches(&['"', '\''][..]).to_string();
            let action = rest[pos + sep.len()..]
                .trim()
                .trim_matches(&['"', '\''][..])
                .to_string();
            if !trigger.is_empty()
                && !action.is_empty()
                && !action.to_ascii_lowercase().contains("remember that")
            {
                return Some((trigger, action));
            }
        }
    }
    None
}

fn parse_remember_fact(raw: &str) -> Option<String> {
    let lower = raw.trim().to_ascii_lowercase();
    for prefix in ["remember that ", "remember ", "save note ", "note that "] {
        if let Some(pos) = lower.strip_prefix(prefix) {
            let start = raw.len() - pos.len();
            let clean = raw[start..].trim().to_string();
            if !clean.is_empty() {
                return Some(clean);
            }
        }
    }
    None
}

pub fn process_assistant_prompt(
    brain_mutex: &Mutex<MlBrain>,
    config_dir: &Path,
    llm_cfg: &LlmProviderConfig,
    companion_name: &str,
    prompt: &str,
) -> AssistantResponseDto {
    let trimmed = prompt.trim();
    let ctx = read_desktop_context(llm_cfg.awareness_enabled);

    // Quick guard for teachable multi-step macro FIRST
    if let Some((trigger, action)) = parse_teach_macro(trimmed) {
        let mut brain = brain_mutex.lock().unwrap();
        let id = format!("macro-{}", now_epoch());
        brain.taught_macros.retain(|m| m.trigger_phrase.to_ascii_lowercase() != trigger.to_ascii_lowercase());
        brain.taught_macros.push(TaughtMacro {
            id,
            trigger_phrase: trigger.clone(),
            action_command: action.clone(),
            uses: 0,
        });
        brain.train_sample(&trigger, "teach_macro", 3);
        let _ = brain.save(config_dir);
        let summary = brain.summary();
        return AssistantResponseDto {
            reply: format!(
                "Got it! I learned a new shortcut in my local ML brain: whenever you say \"{trigger}\", I will run \"{action}\"."
            ),
            predicted_intent: "teach_macro".to_string(),
            confidence: 0.99,
            executed_action: Some(format!("Taught macro: {trigger}")),
            trigger_anim: Some("happy".to_string()),
            set_mood: Some("excited".to_string()),
            set_prop: None,
            start_pomodoro_mins: None,
            stop_pomodoro: false,
            provider_used: "offline-ml".to_string(),
            brain_summary: summary,
        };
    }

    // Check if user taught a personal fact
    if let Some(fact) = parse_remember_fact(trimmed) {
        let mut brain = brain_mutex.lock().unwrap();
        brain.learned_facts.push(LearnedFact {
            id: format!("fact-{}", now_epoch()),
            statement: fact.clone(),
            created_epoch: now_epoch(),
        });
        brain.train_sample(trimmed, "remember_fact", 2);
        let _ = brain.save(config_dir);
        let summary = brain.summary();
        return AssistantResponseDto {
            reply: format!("Saved to my local memory: \"{fact}\". You can ask me about it anytime!"),
            predicted_intent: "remember_fact".to_string(),
            confidence: 0.98,
            executed_action: Some("Saved personal note".to_string()),
            trigger_anim: Some("interact".to_string()),
            set_mood: Some("happy".to_string()),
            set_prop: None,
            start_pomodoro_mins: None,
            stop_pomodoro: false,
            provider_used: "offline-ml".to_string(),
            brain_summary: summary,
        };
    }

    // Check if input triggers an existing user-taught ML macro
    let matched_macro = {
        let brain = brain_mutex.lock().unwrap();
        brain.match_taught_macro(trimmed)
    };
    if let Some(m) = matched_macro {
        {
            let mut brain = brain_mutex.lock().unwrap();
            if let Some(found) = brain.taught_macros.iter_mut().find(|x| x.id == m.id) {
                found.uses = found.uses.saturating_add(1);
            }
            brain.record_context_action(
                &ctx.time_label,
                &ctx.app_category,
                &format!("macro:{}", m.id),
                &format!("Run \"{}\"", m.trigger_phrase),
                &m.action_command,
            );
            let _ = brain.save(config_dir);
        }
        // Execute sub-commands separated by " and " / ";"
        let sub_cmds: Vec<String> = m
            .action_command
            .split(" and ")
            .flat_map(|s| s.split(';'))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if !sub_cmds.is_empty() {
            let mut last_resp: Option<AssistantResponseDto> = None;
            let mut logs = Vec::new();
            for sc in sub_cmds {
                let r = execute_single_command(brain_mutex, config_dir, llm_cfg, companion_name, &sc);
                logs.push(r.reply.clone());
                last_resp = Some(r);
            }
            if let Some(mut combined) = last_resp {
                combined.reply = format!("Executed taught routine \"{}\":\n• {}", m.trigger_phrase, logs.join("\n• "));
                return combined;
            }
        }
    }

    execute_single_command(brain_mutex, config_dir, llm_cfg, companion_name, trimmed)
}

fn execute_single_command(
    brain_mutex: &Mutex<MlBrain>,
    config_dir: &Path,
    llm_cfg: &LlmProviderConfig,
    companion_name: &str,
    trimmed: &str,
) -> AssistantResponseDto {
    let lower = trimmed.to_ascii_lowercase();
    let ctx = read_desktop_context(llm_cfg.awareness_enabled);

    let ml_pred = {
        let brain = brain_mutex.lock().unwrap();
        brain.classify_intent(trimmed)
    };

    // 1. Direct deterministic calculation / conversion
    if let Some(calc_result) = evaluate_math_or_unit(trimmed) {
        let mut brain = brain_mutex.lock().unwrap();
        brain.train_sample(trimmed, "calculate", 1);
        let _ = brain.save(config_dir);
        let summary = brain.summary();
        return AssistantResponseDto {
            reply: calc_result,
            predicted_intent: "calculate".to_string(),
            confidence: 0.99,
            executed_action: Some("Calculated expression".to_string()),
            trigger_anim: Some("interact".to_string()),
            set_mood: Some("focused".to_string()),
            set_prop: None,
            start_pomodoro_mins: None,
            stop_pomodoro: false,
            provider_used: "offline-ml".to_string(),
            brain_summary: summary,
        };
    }

    // 1.4 Notepad Write Intent ("open notepad and write a paragraph about ...", "write ... in notepad")
    let is_notepad_write = (lower.contains("notepad")
        && (lower.contains("write ")
            || lower.contains("type ")
            || lower.contains("draft ")
            || lower.contains("compose ")))
        || lower.starts_with("write a paragraph ")
        || lower.starts_with("write an essay ");

    if is_notepad_write {
        if let Some(topic) = extract_notepad_write_topic(trimmed) {
            let content = if llm_cfg.mode == "ollama" || llm_cfg.mode == "openai" {
                let sys = format!(
                    "You are {companion_name}, a smart Windows 11 desktop companion who can launch apps, calculate math/units, play YouTube in Chrome, manage timers/tasks/reminders, draft text into Notepad, and learn habits locally via ML. Write ONLY the exact text requested for Notepad, cleanly formatted with no extra commentary."
                );
                match call_external_llm(llm_cfg, &sys, &format!("Write: {topic}")) {
                    Ok((txt, _)) => txt,
                    Err(_) => compose_offline_notepad_text(&topic, companion_name),
                }
            } else {
                compose_offline_notepad_text(&topic, companion_name)
            };

            let mut brain = brain_mutex.lock().unwrap();
            brain.train_sample(trimmed, "open_app", 1);
            match write_and_open_in_notepad(&topic, &content) {
                Ok(saved_path) => {
                    brain.record_context_action(
                        &ctx.time_label,
                        &ctx.app_category,
                        "write:notepad",
                        "Write draft in Notepad",
                        trimmed,
                    );
                    let _ = brain.save(config_dir);
                    let summary = brain.summary();
                    let preview: String = content.chars().take(120).collect();
                    return AssistantResponseDto {
                        reply: format!(
                            "Opened Notepad with your written paragraph (saved at {saved_path}):\n\n\"{preview}...\""
                        ),
                        predicted_intent: "open_app".to_string(),
                        confidence: 0.98,
                        executed_action: Some(format!("Wrote to Notepad ({saved_path})")),
                        trigger_anim: Some("happy".to_string()),
                        set_mood: Some("excited".to_string()),
                        set_prop: Some("laptop".to_string()),
                        start_pomodoro_mins: None,
                        stop_pomodoro: false,
                        provider_used: if llm_cfg.mode == "offline" {
                            "offline-ml".to_string()
                        } else {
                            llm_cfg.mode.clone()
                        },
                        brain_summary: summary,
                    };
                }
                Err(err_msg) => {
                    let _ = brain.save(config_dir);
                    let summary = brain.summary();
                    return AssistantResponseDto {
                        reply: err_msg,
                        predicted_intent: "open_app".to_string(),
                        confidence: 0.9,
                        executed_action: None,
                        trigger_anim: Some("surprised".to_string()),
                        set_mood: Some("confused".to_string()),
                        set_prop: None,
                        start_pomodoro_mins: None,
                        stop_pomodoro: false,
                        provider_used: "offline-ml".to_string(),
                        brain_summary: summary,
                    };
                }
            }
        }
    }

    // 1.45 Spotify Play Intent (MUST run BEFORE YouTube fallback so Spotify songs never open YouTube!)
    let is_spotify_play = lower.contains("spotify")
        && (lower.contains("play ") || lower.contains("search ") || lower.contains("song ") || lower.contains("track "));

    if is_spotify_play {
        let mut brain = brain_mutex.lock().unwrap();
        brain.train_sample(trimmed, "play_media", 1);
        match play_spotify_request(trimmed) {
            Ok((action_id, msg)) => {
                brain.record_context_action(&ctx.time_label, &ctx.app_category, action_id, &msg, trimmed);
                let _ = brain.save(config_dir);
                let summary = brain.summary();
                return AssistantResponseDto {
                    reply: msg.clone(),
                    predicted_intent: "play_media".to_string(),
                    confidence: 0.98,
                    executed_action: Some(msg),
                    trigger_anim: Some("dance".to_string()),
                    set_mood: Some("excited".to_string()),
                    set_prop: None,
                    start_pomodoro_mins: None,
                    stop_pomodoro: false,
                    provider_used: "offline-ml".to_string(),
                    brain_summary: summary,
                };
            }
            Err(err_msg) => {
                let _ = brain.save(config_dir);
                let summary = brain.summary();
                return AssistantResponseDto {
                    reply: err_msg,
                    predicted_intent: "play_media".to_string(),
                    confidence: 0.85,
                    executed_action: None,
                    trigger_anim: Some("surprised".to_string()),
                    set_mood: Some("confused".to_string()),
                    set_prop: None,
                    start_pomodoro_mins: None,
                    stop_pomodoro: false,
                    provider_used: "offline-ml".to_string(),
                    brain_summary: summary,
                };
            }
        }
    }

    // 1.5 YouTube / Video Play Intent (runs BEFORE generic "open ...", excluding Spotify)
    let is_youtube_play = (lower.contains("youtube")
        && (lower.contains("play ") || lower.contains("watch ") || lower.contains("video")))
        || lower.starts_with("play a video")
        || lower.starts_with("play video")
        || (lower.starts_with("play ") && !lower.contains("spotify") && !lower.contains("dance"));

    if is_youtube_play {
        let mut brain = brain_mutex.lock().unwrap();
        brain.train_sample(trimmed, "play_media", 1);
        match play_youtube_request(trimmed) {
            Ok((action_id, msg)) => {
                brain.record_context_action(&ctx.time_label, &ctx.app_category, action_id, &msg, trimmed);
                let _ = brain.save(config_dir);
                let summary = brain.summary();
                return AssistantResponseDto {
                    reply: msg.clone(),
                    predicted_intent: "play_media".to_string(),
                    confidence: 0.97,
                    executed_action: Some(msg),
                    trigger_anim: Some("happy".to_string()),
                    set_mood: Some("excited".to_string()),
                    set_prop: None,
                    start_pomodoro_mins: None,
                    stop_pomodoro: false,
                    provider_used: "offline-ml".to_string(),
                    brain_summary: summary,
                };
            }
            Err(err_msg) => {
                let _ = brain.save(config_dir);
                let summary = brain.summary();
                return AssistantResponseDto {
                    reply: err_msg,
                    predicted_intent: "play_media".to_string(),
                    confidence: 0.85,
                    executed_action: None,
                    trigger_anim: Some("surprised".to_string()),
                    set_mood: Some("confused".to_string()),
                    set_prop: None,
                    start_pomodoro_mins: None,
                    stop_pomodoro: false,
                    provider_used: "offline-ml".to_string(),
                    brain_summary: summary,
                };
            }
        }
    }

    // 2. Open App / Website / Folder / URL
    if lower.starts_with("open ") || lower.starts_with("launch ") || lower.starts_with("start app ") || lower.starts_with("go to ") {
        let target = lower
            .trim_start_matches("open ")
            .trim_start_matches("launch ")
            .trim_start_matches("start app ")
            .trim_start_matches("go to ")
            .trim();
        let mut brain = brain_mutex.lock().unwrap();
        brain.train_sample(trimmed, "open_app", 1);
        match launch_known_app(target) {
            Ok((action_id, msg)) => {
                brain.record_context_action(&ctx.time_label, &ctx.app_category, action_id, &msg, trimmed);
                let _ = brain.save(config_dir);
                let summary = brain.summary();
                return AssistantResponseDto {
                    reply: msg.clone(),
                    predicted_intent: "open_app".to_string(),
                    confidence: 0.96,
                    executed_action: Some(msg),
                    trigger_anim: Some("happy".to_string()),
                    set_mood: Some("happy".to_string()),
                    set_prop: None,
                    start_pomodoro_mins: None,
                    stop_pomodoro: false,
                    provider_used: "offline-ml".to_string(),
                    brain_summary: summary,
                };
            }
            Err(err_msg) => {
                let _ = brain.save(config_dir);
                let summary = brain.summary();
                return AssistantResponseDto {
                    reply: err_msg,
                    predicted_intent: "open_app".to_string(),
                    confidence: ml_pred.confidence,
                    executed_action: None,
                    trigger_anim: Some("surprised".to_string()),
                    set_mood: Some("confused".to_string()),
                    set_prop: None,
                    start_pomodoro_mins: None,
                    stop_pomodoro: false,
                    provider_used: "offline-ml".to_string(),
                    brain_summary: summary,
                };
            }
        }
    }

    // 3. Web search (respecting requested browser such as "in google chrome")
    if lower.starts_with("search ") || lower.starts_with("google ") || lower.starts_with("look up ") {
        let browser = detect_requested_browser(&lower);
        let q = lower
            .replace("in google chrome", "")
            .replace("in chrome", "")
            .replace("in edge", "")
            .trim_start_matches("search web for ")
            .trim_start_matches("search google for ")
            .trim_start_matches("search for ")
            .trim_start_matches("search ")
            .trim_start_matches("google ")
            .trim_start_matches("look up ")
            .trim()
            .to_string();
        let mut brain = brain_mutex.lock().unwrap();
        brain.train_sample(trimmed, "web_search", 1);
        match open_web_search(&q, browser) {
            Ok(msg) => {
                brain.record_context_action(&ctx.time_label, &ctx.app_category, "action:web_search", &msg, trimmed);
                let _ = brain.save(config_dir);
                let summary = brain.summary();
                return AssistantResponseDto {
                    reply: msg.clone(),
                    predicted_intent: "web_search".to_string(),
                    confidence: 0.95,
                    executed_action: Some(msg),
                    trigger_anim: Some("interact".to_string()),
                    set_mood: Some("curious".to_string()),
                    set_prop: None,
                    start_pomodoro_mins: None,
                    stop_pomodoro: false,
                    provider_used: "offline-ml".to_string(),
                    brain_summary: summary,
                };
            }
            Err(e) => {
                let summary = brain.summary();
                return AssistantResponseDto {
                    reply: e,
                    predicted_intent: "web_search".to_string(),
                    confidence: 0.7,
                    executed_action: None,
                    trigger_anim: None,
                    set_mood: None,
                    set_prop: None,
                    start_pomodoro_mins: None,
                    stop_pomodoro: false,
                    provider_used: "offline-ml".to_string(),
                    brain_summary: summary,
                };
            }
        }
    }

    // 4. Pomodoro / Timer
    if lower.contains("pomodoro") || lower.contains("timer") || lower.contains("focus session") {
        let mut brain = brain_mutex.lock().unwrap();
        brain.train_sample(trimmed, "pomodoro", 1);
        if lower.contains("stop") || lower.contains("cancel") || lower.contains("pause") {
            let _ = brain.save(config_dir);
            let summary = brain.summary();
            return AssistantResponseDto {
                reply: "Stopped the active Pomodoro timer.".to_string(),
                predicted_intent: "pomodoro".to_string(),
                confidence: 0.95,
                executed_action: Some("Stopped timer".to_string()),
                trigger_anim: Some("sit".to_string()),
                set_mood: Some("happy".to_string()),
                set_prop: None,
                start_pomodoro_mins: None,
                stop_pomodoro: true,
                provider_used: "offline-ml".to_string(),
                brain_summary: summary,
            };
        }
        let mins = extract_minutes(&lower, 25);
        brain.record_context_action(
            &ctx.time_label,
            &ctx.app_category,
            &format!("pomodoro:{mins}"),
            &format!("Start {mins}m Focus Timer"),
            &format!("start {mins} minute pomodoro timer"),
        );
        let _ = brain.save(config_dir);
        let summary = brain.summary();
        return AssistantResponseDto {
            reply: format!("Started a {mins}-minute focus Pomodoro! I'll cheer when the timer completes."),
            predicted_intent: "pomodoro".to_string(),
            confidence: 0.97,
            executed_action: Some(format!("Started {mins}m Pomodoro")),
            trigger_anim: Some("happy".to_string()),
            set_mood: Some("focused".to_string()),
            set_prop: Some("laptop".to_string()),
            start_pomodoro_mins: Some(mins),
            stop_pomodoro: false,
            provider_used: "offline-ml".to_string(),
            brain_summary: summary,
        };
    }

    // 5. Reminders
    if lower.starts_with("remind me") || lower.starts_with("set a reminder") || lower.starts_with("set reminder") {
        let mins = extract_minutes(&lower, 10);
        let text = trimmed
            .split(" to ")
            .nth(1)
            .unwrap_or(trimmed)
            .trim()
            .to_string();
        let mut brain = brain_mutex.lock().unwrap();
        brain.reminders.push(ReminderItemDto {
            id: format!("rem-{}", now_epoch()),
            text: text.clone(),
            due_epoch: now_epoch() + (mins as u64) * 60,
            fired: false,
        });
        brain.train_sample(trimmed, "reminder", 1);
        brain.record_context_action(
            &ctx.time_label,
            &ctx.app_category,
            &format!("reminder:{mins}"),
            &format!("Remind in {mins}m"),
            trimmed,
        );
        let _ = brain.save(config_dir);
        let summary = brain.summary();
        return AssistantResponseDto {
            reply: format!("Reminder set for {mins} minute(s) from now: \"{text}\"."),
            predicted_intent: "reminder".to_string(),
            confidence: 0.95,
            executed_action: Some(format!("Set {mins}m reminder")),
            trigger_anim: Some("interact".to_string()),
            set_mood: Some("happy".to_string()),
            set_prop: None,
            start_pomodoro_mins: None,
            stop_pomodoro: false,
            provider_used: "offline-ml".to_string(),
            brain_summary: summary,
        };
    }

    // 6. Todo / Tasks
    if lower.starts_with("add task ")
        || lower.starts_with("add todo ")
        || lower.starts_with("new task ")
        || lower == "show tasks"
        || lower == "list tasks"
        || lower.starts_with("complete task")
    {
        let mut brain = brain_mutex.lock().unwrap();
        brain.train_sample(trimmed, "todo", 1);
        if lower == "show tasks" || lower == "list tasks" {
            let open_cnt = brain.todos.iter().filter(|t| !t.done).count();
            let lines: Vec<String> = brain
                .todos
                .iter()
                .map(|t| format!("{} {}", if t.done { "[x]" } else { "[ ]" }, t.text))
                .collect();
            let summary = brain.summary();
            let reply = if lines.is_empty() {
                "Your task list is empty! Say `add task finish slides` to add one.".to_string()
            } else {
                format!("Tasks ({open_cnt} remaining):\n{}", lines.join("\n"))
            };
            return AssistantResponseDto {
                reply,
                predicted_intent: "todo".to_string(),
                confidence: 0.94,
                executed_action: None,
                trigger_anim: None,
                set_mood: None,
                set_prop: Some("book".to_string()),
                start_pomodoro_mins: None,
                stop_pomodoro: false,
                provider_used: "offline-ml".to_string(),
                brain_summary: summary,
            };
        }
        let task_text = trimmed
            .splitn(3, ' ')
            .nth(2)
            .unwrap_or("New task")
            .trim()
            .to_string();
        brain.todos.push(TodoItemDto {
            id: format!("todo-{}", now_epoch()),
            text: task_text.clone(),
            done: false,
            created_epoch: now_epoch(),
        });
        let _ = brain.save(config_dir);
        let summary = brain.summary();
        return AssistantResponseDto {
            reply: format!("Added task: \"{task_text}\"!"),
            predicted_intent: "todo".to_string(),
            confidence: 0.95,
            executed_action: Some(format!("Added task: {task_text}")),
            trigger_anim: Some("happy".to_string()),
            set_mood: Some("excited".to_string()),
            set_prop: None,
            start_pomodoro_mins: None,
            stop_pomodoro: false,
            provider_used: "offline-ml".to_string(),
            brain_summary: summary,
        };
    }

    // 7. Companion self-control
    if lower.contains("dance") || lower.contains("wave") || lower.contains("coffee") || lower.contains("sleep") || lower.contains("nap") || lower.contains("sit") {
        let mut set_mood = None;
        let mut set_prop = None;
        let (trigger_anim, msg) = if lower.contains("dance") {
            set_mood = Some("excited".to_string());
            (Some("dance".to_string()), "Turning up the groove!")
        } else if lower.contains("wave") {
            set_mood = Some("happy".to_string());
            (Some("interact".to_string()), "Hiii! Waving right at you!")
        } else if lower.contains("coffee") {
            set_prop = Some("coffee".to_string());
            (Some("idle".to_string()), "Warm mug in hand — cozy coffee mode!")
        } else if lower.contains("sleep") || lower.contains("nap") {
            set_mood = Some("sleepy".to_string());
            (Some("sleep".to_string()), "Curled up for a quick catnap... zzz")
        } else {
            (Some("sit".to_string()), "Sitting comfortably!")
        };
        let mut brain = brain_mutex.lock().unwrap();
        brain.train_sample(trimmed, "companion_action", 1);
        brain.update_mood_reward(&ctx.app_category, msg, 0.8);
        let _ = brain.save(config_dir);
        let summary = brain.summary();
        return AssistantResponseDto {
            reply: msg.to_string(),
            predicted_intent: "companion_action".to_string(),
            confidence: 0.94,
            executed_action: Some(msg.to_string()),
            trigger_anim,
            set_mood,
            set_prop,
            start_pomodoro_mins: None,
            stop_pomodoro: false,
            provider_used: "offline-ml".to_string(),
            brain_summary: summary,
        };
    }

    // 8. System Diagnostics
    if ml_pred.intent == "system_info" && ml_pred.confidence >= 0.42
        || lower.contains("ram usage")
        || lower.contains("system status")
        || lower.contains("battery")
    {
        let mut brain = brain_mutex.lock().unwrap();
        brain.train_sample(trimmed, "system_info", 1);
        let _ = brain.save(config_dir);
        let summary = brain.summary();
        return AssistantResponseDto {
            reply: system_status_reply(llm_cfg.awareness_enabled),
            predicted_intent: "system_info".to_string(),
            confidence: ml_pred.confidence.max(0.82),
            executed_action: Some("Inspected desktop & system telemetry".to_string()),
            trigger_anim: Some("interact".to_string()),
            set_mood: Some("focused".to_string()),
            set_prop: None,
            start_pomodoro_mins: None,
            stop_pomodoro: false,
            provider_used: "offline-ml".to_string(),
            brain_summary: summary,
        };
    }

    // 9. Hybrid Q&A: External LLM if configured & reachable, otherwise rich offline brain!
    let learned_fact = {
        let brain = brain_mutex.lock().unwrap();
        brain.find_relevant_fact(trimmed)
    };

    if llm_cfg.mode == "ollama" || llm_cfg.mode == "openai" {
        let fact_ctx = learned_fact
            .as_deref()
            .map(|f| format!(" User taught note: {f}."))
            .unwrap_or_default();
        let sys_prompt = format!(
            "You are {companion_name}, a warm, concise, helpful AI desktop companion living on Windows 11. \
            Current time of day: {}, current active app category: {} ({}), system RAM: {}% used.{fact_ctx} \
            Reply in 1-4 concise sentences unless asked for a code explanation.",
            ctx.time_label, ctx.app_category, ctx.app_process, ctx.system_ram_used_pct
        );

        match call_external_llm(llm_cfg, &sys_prompt, trimmed) {
            Ok((text, prov)) => {
                let brain = brain_mutex.lock().unwrap();
                let _ = brain.save(config_dir);
                let summary = brain.summary();
                return AssistantResponseDto {
                    reply: text,
                    predicted_intent: ml_pred.intent,
                    confidence: ml_pred.confidence,
                    executed_action: None,
                    trigger_anim: Some("interact".to_string()),
                    set_mood: Some("happy".to_string()),
                    set_prop: None,
                    start_pomodoro_mins: None,
                    stop_pomodoro: false,
                    provider_used: prov.to_string(),
                    brain_summary: summary,
                };
            }
            Err(llm_err) => {
                let fallback = offline_qa_lookup(trimmed, learned_fact, llm_cfg.awareness_enabled);
                let summary = brain_mutex.lock().unwrap().summary();
                return AssistantResponseDto {
                    reply: format!("{fallback}\n\n[LLM fallback notice: {llm_err}]"),
                    predicted_intent: ml_pred.intent,
                    confidence: ml_pred.confidence,
                    executed_action: None,
                    trigger_anim: None,
                    set_mood: Some("confused".to_string()),
                    set_prop: None,
                    start_pomodoro_mins: None,
                    stop_pomodoro: false,
                    provider_used: "offline-ml".to_string(),
                    brain_summary: summary,
                };
            }
        }
    }

    let reply = offline_qa_lookup(trimmed, learned_fact, llm_cfg.awareness_enabled);
    let summary = brain_mutex.lock().unwrap().summary();
    AssistantResponseDto {
        reply,
        predicted_intent: ml_pred.intent,
        confidence: ml_pred.confidence,
        executed_action: None,
        trigger_anim: Some("interact".to_string()),
        set_mood: Some("happy".to_string()),
        set_prop: None,
        start_pomodoro_mins: None,
        stop_pomodoro: false,
        provider_used: "offline-ml".to_string(),
        brain_summary: summary,
    }
}

pub fn check_proactive_habit(
    brain_mutex: &Mutex<MlBrain>,
    awareness_enabled: bool,
) -> Option<HabitRecord> {
    if !awareness_enabled {
        return None;
    }
    let ctx = read_desktop_context(true);
    let brain = brain_mutex.lock().unwrap();
    brain.best_habit_for_context(&ctx.time_label, &ctx.app_category)
}
