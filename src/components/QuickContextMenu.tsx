import React, { useEffect, useRef, useState } from "react";
import { WhatsAppIcon } from "../dashboard/Icons";
import type {
  AnimationState,
  AppStateConfig,
  CompanionInstanceConfig,
  GlobalSettingsPatch,
  HabitRecord,
  InstanceConfigPatch,
} from "../types/companion";

interface QuickContextMenuProps {
  open: boolean;
  appState: AppStateConfig;
  instance: CompanionInstanceConfig;
  currentAnim: AnimationState;
  offsetX: number;
  suggestedHabit: HabitRecord | null;
  onClose: () => void;
  onTriggerAnim: (anim: AnimationState) => void;
  onAskQuickPrompt: (prompt: string) => Promise<void>;
  onRespondHabit: (habitId: string, accept: boolean) => Promise<void>;
  onUpdateInstance: (patch: InstanceConfigPatch) => void;
  onUpdateGlobal: (patch: GlobalSettingsPatch) => void;
  onOpenStudio: () => void;
  onPrepareWhatsapp: (contactName: string, message: string) => Promise<void>;
  onResetPosition: () => void;
  onHideToTray: () => void;
  onQuit: () => void;
  onBoundsChange: (rect: DOMRect | null) => void;
}

const SPEED_PRESETS = [
  { label: "Calm", value: 0.65 },
  { label: "Normal", value: 1.0 },
  { label: "Brisk", value: 1.5 },
];

export const QuickContextMenu: React.FC<QuickContextMenuProps> = ({
  open,
  appState,
  instance,
  currentAnim,
  offsetX,
  suggestedHabit,
  onClose,
  onTriggerAnim,
  onAskQuickPrompt,
  onRespondHabit,
  onUpdateInstance,
  onUpdateGlobal,
  onOpenStudio,
  onPrepareWhatsapp,
  onResetPosition,
  onHideToTray,
  onQuit,
  onBoundsChange,
}) => {
  const menuRef = useRef<HTMLDivElement | null>(null);
  const [quickInput, setQuickInput] = useState("");
  const [busy, setBusy] = useState(false);
  const [waStage, setWaStage] = useState<"closed" | "compose" | "confirm">("closed");
  const [waName, setWaName] = useState("");
  const [waMsg, setWaMsg] = useState("");
  const [waBusy, setWaBusy] = useState(false);
  const [waError, setWaError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) {
      setWaStage("closed");
      setWaError(null);
      onBoundsChange(null);
      return;
    }
    if (!menuRef.current) {
      onBoundsChange(null);
      return;
    }
    const update = () => {
      if (menuRef.current) {
        onBoundsChange(menuRef.current.getBoundingClientRect());
      }
    };
    update();
    const ro = new ResizeObserver(update);
    ro.observe(menuRef.current);
    return () => {
      ro.disconnect();
      onBoundsChange(null);
    };
  }, [
    open,
    offsetX,
    instance.custom_name,
    instance.level,
    suggestedHabit,
    waStage,
    waError,
    onBoundsChange,
  ]);

  if (!open) return null;

  const submitQuickAsk = async (e: React.FormEvent) => {
    e.preventDefault();
    const q = quickInput.trim();
    if (!q || busy) return;

    const lower = q.toLowerCase();
    if (
      lower.includes("whatsapp") &&
      (lower.includes("text ") ||
        lower.includes("message ") ||
        lower.includes("send ") ||
        lower.includes("draft "))
    ) {
      const toMatch = q.match(
        /(?:to|for)\s+([a-z0-9 _.-]+?)(?:\s+(?:saying|message|msg|text|that|:)\s+(.+))?$/i
      );
      const parsedName = toMatch?.[1]?.trim() ?? "";
      const parsedMsg = toMatch?.[2]?.trim() ?? "";
      if (parsedName) setWaName(parsedName);
      if (parsedMsg) setWaMsg(parsedMsg);
      setQuickInput("");
      setWaError(null);
      setWaStage(parsedName && parsedMsg ? "confirm" : "compose");
      return;
    }

    setBusy(true);
    setQuickInput("");
    try {
      await onAskQuickPrompt(q);
      onClose();
    } finally {
      setBusy(false);
    }
  };

  const confirmAndTypeWhatsapp = async () => {
    const name = waName.trim();
    const msg = waMsg.trim();
    if (!name || !msg || waBusy) return;
    setWaBusy(true);
    setWaError(null);
    try {
      await onPrepareWhatsapp(name, msg);
      setWaName("");
      setWaMsg("");
      setWaStage("closed");
      onClose();
    } catch (err) {
      setWaError(String(err));
    } finally {
      setWaBusy(false);
    }
  };

  return (
    <div
      ref={menuRef}
      className="quick-menu"
      style={{ left: `calc(50% + ${Math.round(offsetX)}px)` }}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
      }}
      onPointerDown={(e) => e.stopPropagation()}
    >
      <div className="quick-menu__header">
        <div className="quick-menu__title">
          <span
            className="quick-menu__dot"
            style={{ background: "#F5B864", boxShadow: "0 0 8px #F5B864" }}
          />
          <span className="quick-menu__badge">
            {instance.custom_name} • Lv.{instance.level}
          </span>
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
          <button
            className="quick-menu__studio-pill"
            onClick={() => {
              onOpenStudio();
              onClose();
            }}
          >
            Studio
          </button>
          <button className="quick-menu__close" onClick={onClose} title="Close menu">
            ×
          </button>
        </div>
      </div>

      <form className="quick-ask-form" onSubmit={(e) => void submitQuickAsk(e)}>
        <input
          className="quick-ask-input"
          placeholder={busy ? "Thinking..." : "Ask, calc, open app..."}
          value={quickInput}
          onChange={(e) => setQuickInput(e.target.value)}
          disabled={busy}
        />
        <button className="quick-ask-send" type="submit" disabled={busy}>
          Go
        </button>
      </form>

      <button
        type="button"
        className={`quick-wa-tile ${waStage !== "closed" ? "is-active" : ""}`}
        onClick={() => {
          setWaError(null);
          setWaStage((prev) => (prev === "closed" ? "compose" : "closed"));
        }}
      >
        <WhatsAppIcon size={15} />
        <span className="quick-wa-tile__title">WhatsApp Message</span>
        <span className="quick-wa-tile__hint">
          {waStage === "closed" ? "Draft & stop" : "Hide"}
        </span>
      </button>

      {waStage === "compose" && (
        <div className="quick-wa-box">
          <label className="quick-wa-field">
            <span>1. Name</span>
            <input
              className="quick-wa-input"
              placeholder="Contact name in WhatsApp..."
              value={waName}
              onChange={(e) => setWaName(e.target.value)}
              autoFocus
            />
          </label>
          <label className="quick-wa-field">
            <span>2. Message</span>
            <input
              className="quick-wa-input"
              placeholder="Message to type (won't send)..."
              value={waMsg}
              onChange={(e) => setWaMsg(e.target.value)}
            />
          </label>
          <div className="quick-wa-actions">
            <button
              type="button"
              className="quick-wa-btn"
              disabled={!waName.trim() || !waMsg.trim()}
              onClick={() => {
                setWaError(null);
                setWaStage("confirm");
              }}
            >
              Confirm...
            </button>
            <button
              type="button"
              className="quick-wa-btn quick-wa-btn--cancel"
              onClick={() => {
                setWaError(null);
                setWaStage("closed");
              }}
            >
              Cancel
            </button>
          </div>
        </div>
      )}

      {waStage === "confirm" && (
        <div className="quick-wa-box quick-wa-box--confirm">
          <div className="quick-wa-confirm">
            <div>
              <strong>1. Name:</strong> {waName.trim()}
            </div>
            <div>
              <strong>2. Message:</strong> {waMsg.trim()}
            </div>
            <div className="quick-wa-confirm__note">
              Opens WhatsApp, searches name, types message &amp; STOPS before sending.
            </div>
          </div>
          {waError && <div className="quick-wa-err">{waError}</div>}
          <div className="quick-wa-actions">
            <button
              type="button"
              className="quick-wa-btn"
              disabled={waBusy}
              onClick={() => void confirmAndTypeWhatsapp()}
            >
              {waBusy ? "Typing..." : "Yes, Type It"}
            </button>
            <button
              type="button"
              className="quick-wa-btn quick-wa-btn--cancel"
              disabled={waBusy}
              onClick={() => setWaStage("compose")}
            >
              Edit
            </button>
            <button
              type="button"
              className="quick-wa-btn quick-wa-btn--cancel"
              disabled={waBusy}
              onClick={() => {
                setWaError(null);
                setWaStage("closed");
              }}
            >
              Cancel
            </button>
          </div>
        </div>
      )}

      {waStage === "closed" && suggestedHabit && (
        <div className="quick-ml-suggestion">
          <span>
            ML ({Math.round(suggestedHabit.confidence * 100)}%): {suggestedHabit.label}
          </span>
          <div className="quick-ml-suggestion__actions">
            <button
              className="quick-menu__pill is-active"
              type="button"
              onClick={() => {
                void onRespondHabit(suggestedHabit.id, true);
                onClose();
              }}
            >
              Run
            </button>
            <button
              className="quick-menu__pill"
              type="button"
              onClick={() => void onRespondHabit(suggestedHabit.id, false)}
            >
              No
            </button>
          </div>
        </div>
      )}

      {waStage === "closed" && (
        <>
          <div className="quick-menu__actions quick-menu__actions--three">
        <button
          className="quick-menu__btn quick-menu__btn--accent"
          onClick={() => {
            onTriggerAnim("interact");
            onClose();
          }}
        >
          Wave
        </button>
        <button
          className={`quick-menu__btn ${currentAnim === "sit" ? "quick-menu__btn--accent" : ""}`}
          onClick={() => {
            onTriggerAnim(currentAnim === "sit" ? "idle" : "sit");
            onClose();
          }}
        >
          {currentAnim === "sit" ? "Stand" : "Sit"}
        </button>
        <button
          className={`quick-menu__btn ${currentAnim === "dance" ? "quick-menu__btn--accent" : ""}`}
          onClick={() => {
            onTriggerAnim("dance");
            onClose();
          }}
        >
          Dance
        </button>
        <button
          className={`quick-menu__btn ${instance.active_prop === "coffee" ? "quick-menu__btn--accent" : ""}`}
          onClick={() => {
            onUpdateInstance({
              active_prop: instance.active_prop === "coffee" ? "none" : "coffee",
            });
            onClose();
          }}
        >
          {instance.active_prop === "coffee" ? "Drop Mug" : "Coffee"}
        </button>
        <button
          className={`quick-menu__btn ${currentAnim === "sleep" ? "quick-menu__btn--accent" : ""}`}
          onClick={() => {
            onTriggerAnim(currentAnim === "sleep" ? "idle" : "sleep");
            onClose();
          }}
        >
          {currentAnim === "sleep" ? "Wake" : "Sleep"}
        </button>
        <button
          className="quick-menu__btn"
          onClick={() =>
            onUpdateInstance({ wandering_paused: !instance.wandering_paused })
          }
        >
          {instance.wandering_paused ? "Walk" : "Pause"}
        </button>
      </div>

      <div className="quick-menu__compact-rows">
        <div className="quick-menu__compact-col" style={{ width: "100%", justifyContent: "space-between" }}>
          <span className="quick-menu__label">Speed</span>
          <div className="quick-menu__pills">
            {SPEED_PRESETS.map((preset) => {
              const active = Math.abs(instance.speed_scale - preset.value) < 0.12;
              return (
                <button
                  key={preset.label}
                  className={`quick-menu__pill ${active ? "is-active" : ""}`}
                  onClick={() => onUpdateInstance({ speed_scale: preset.value })}
                >
                  {preset.label}
                </button>
              );
            })}
          </div>
        </div>
      </div>

      <div className="quick-menu__toggles">
        <button
          className={`quick-menu__toggle ${appState.window_perching_enabled ? "is-on" : ""}`}
          onClick={() =>
            onUpdateGlobal({ window_perching_enabled: !appState.window_perching_enabled })
          }
        >
          Win Sit: {appState.window_perching_enabled ? "On" : "Off"}
        </button>
        <button
          className={`quick-menu__toggle ${instance.bounce_enabled ? "is-on" : ""}`}
          onClick={() => onUpdateInstance({ bounce_enabled: !instance.bounce_enabled })}
        >
          Bounce: {instance.bounce_enabled ? "On" : "Off"}
        </button>
      </div>

      <div className="quick-menu__footer">
        <button
          className="quick-menu__link"
          onClick={() => {
            onResetPosition();
            onClose();
          }}
        >
          Reset Pos
        </button>
        <button
          className="quick-menu__link"
          onClick={() => {
            onUpdateGlobal({ always_on_top: !appState.always_on_top });
          }}
        >
          Top: {appState.always_on_top ? "On" : "Off"}
        </button>
        <button
          className="quick-menu__link"
          onClick={() => {
            onHideToTray();
            onClose();
          }}
        >
          Hide
        </button>
        <button className="quick-menu__link is-danger" onClick={onQuit}>
          Quit
        </button>
      </div>
        </>
      )}
    </div>
  );
};
