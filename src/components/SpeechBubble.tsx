import React, { useEffect, useRef } from "react";
import { ALL_MOODS } from "../engine/personality";

interface SpeechBubbleProps {
  text: string | null;
  mood: string;
  offsetX: number;
  onDismiss: () => void;
  onBoundsChange: (rect: DOMRect | null) => void;
}

export const SpeechBubble: React.FC<SpeechBubbleProps> = ({
  text,
  mood,
  offsetX,
  onDismiss,
  onBoundsChange,
}) => {
  const bubbleRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!text || !bubbleRef.current) {
      onBoundsChange(null);
      return;
    }
    const update = () => {
      if (bubbleRef.current) {
        onBoundsChange(bubbleRef.current.getBoundingClientRect());
      }
    };
    update();
    const ro = new ResizeObserver(update);
    ro.observe(bubbleRef.current);
    return () => {
      ro.disconnect();
      onBoundsChange(null);
    };
  }, [text, offsetX, onBoundsChange]);

  if (!text) return null;

  const moodMeta = ALL_MOODS.find((m) => m.id === mood) ?? ALL_MOODS[0];

  return (
    <div
      ref={bubbleRef}
      className="speech-bubble"
      style={{ left: `calc(50% + ${Math.round(offsetX)}px)` }}
      onClick={(e) => {
        e.stopPropagation();
        onDismiss();
      }}
      onPointerDown={(e) => e.stopPropagation()}
      title="Click to dismiss"
    >
      <div className="speech-bubble__mood">
        <span
          className="speech-bubble__dot"
          style={{ background: moodMeta.color }}
        />
        <span>{moodMeta.label}</span>
      </div>
      <div className="speech-bubble__text">{text}</div>
    </div>
  );
};
