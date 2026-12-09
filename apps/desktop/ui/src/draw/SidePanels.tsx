import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { DrawChatEntry, DrawGameState } from "../types";
import { BrushIcon } from "./toolIcons";

export function drawerOf(state: DrawGameState): number | null {
  const p = state.phase;
  return p.phase === "choosing" || p.phase === "drawing" || p.phase === "reveal" ? p.drawer : null;
}

interface PlayerListProps {
  state: DrawGameState;
  mySessionId: number | null;
}

/** Players ranked by score, with drawer, guessed and host markers. */
export function PlayerList({ state, mySessionId }: PlayerListProps) {
  const drawer = drawerOf(state);
  const turnPoints = new Map<number, number>();
  if (state.phase.phase === "reveal") {
    for (const s of state.phase.scores) turnPoints.set(s.session_id, s.points);
  }
  const ranked = [...state.players].sort((a, b) => b.score - a.score);
  let rank = 0;
  let prevScore = -1;
  return (
    <aside className="draw-players">
      <div className="aero-section-header">
        <span className="aero-section-header-title">Players ({state.players.length})</span>
      </div>
      <ul className="draw-player-list">
        {ranked.map((p, i) => {
          if (p.score !== prevScore) {
            rank = i + 1;
            prevScore = p.score;
          }
          const gained = turnPoints.get(p.session_id);
          const isDrawer = p.session_id === drawer;
          return (
            <li
              key={p.session_id}
              className={[
                "draw-player",
                p.guessed ? "is-guessed" : "",
                isDrawer ? "is-drawer" : "",
                p.session_id === mySessionId ? "is-me" : "",
              ].join(" ")}
            >
              <span className="draw-player-rank">#{rank}</span>
              <span className="draw-player-main">
                <span className="draw-player-name">
                  {p.nickname}
                  {p.session_id === mySessionId && <span className="draw-tag">you</span>}
                  {p.session_id === state.host_session_id && (
                    <span className="draw-tag draw-tag-host">host</span>
                  )}
                </span>
                <span className="draw-player-score">
                  {p.score} pts
                  {gained !== undefined && gained > 0 && (
                    <span className="draw-player-gain"> +{gained}</span>
                  )}
                </span>
              </span>
              {isDrawer && (
                <span className="draw-player-icon" data-tooltip="Drawing">
                  <BrushIcon size={14} />
                </span>
              )}
              {p.guessed && !isDrawer && (
                <span className="draw-player-check" data-tooltip="Guessed the word">
                  ✔
                </span>
              )}
            </li>
          );
        })}
      </ul>
    </aside>
  );
}

interface GameChatProps {
  entries: DrawChatEntry[];
  placeholder: string;
  disabled: boolean;
  /** Bump to move keyboard focus into the guess box. */
  focusToken: number;
  onSend: (text: string) => void;
}

const KIND_LABEL: Partial<Record<DrawChatEntry["kind"], string>> = {
  insider: "(only players who guessed see this)",
};

/** Guesses and game chat. Correct guesses never show the word. */
export function GameChat({ entries, placeholder, disabled, focusToken, onSend }: GameChatProps) {
  const [text, setText] = useState("");
  const listRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const stick = useRef(true);

  useLayoutEffect(() => {
    const el = listRef.current;
    if (el && stick.current) el.scrollTop = el.scrollHeight;
  }, [entries]);

  useEffect(() => {
    if (focusToken > 0 && !disabled) inputRef.current?.focus();
  }, [focusToken, disabled]);

  const submit = () => {
    const t = text.trim();
    if (!t) return;
    onSend(t);
    setText("");
  };

  return (
    <aside className="draw-chat">
      <div className="aero-section-header">
        <span className="aero-section-header-title">Guesses &amp; chat</span>
      </div>
      <div
        ref={listRef}
        className="draw-chat-list"
        onScroll={(e) => {
          const el = e.currentTarget;
          stick.current = el.scrollHeight - el.scrollTop - el.clientHeight < 24;
        }}
      >
        {entries.map((e, i) => (
          <div key={i} className={`draw-chat-line is-${e.kind}`}>
            {e.nickname && e.kind !== "correct" && (
              <span className="draw-chat-author">{e.nickname}: </span>
            )}
            <span className="draw-chat-text">{e.text}</span>
            {KIND_LABEL[e.kind] && <span className="draw-chat-note"> {KIND_LABEL[e.kind]}</span>}
          </div>
        ))}
      </div>
      <form
        className="draw-chat-form"
        onSubmit={(e) => {
          e.preventDefault();
          submit();
        }}
      >
        <input
          ref={inputRef}
          className="aero-input draw-chat-input"
          value={text}
          maxLength={120}
          disabled={disabled}
          placeholder={placeholder}
          onChange={(e) => setText(e.target.value)}
        />
      </form>
    </aside>
  );
}
