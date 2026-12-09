import { useState } from "react";
import type { DrawGameSettings, DrawGameState, DrawGameSummary } from "../types";

const REASON_TEXT = {
  all_guessed: "Everyone guessed it!",
  time_up: "Time's up!",
  drawer_left: "The drawer left.",
  skipped: "The turn was skipped.",
} as const;

function nickname(state: DrawGameState, id: number): string {
  return state.players.find((p) => p.session_id === id)?.nickname ?? "Someone";
}

export function formatSeconds(ms: number): string {
  const s = Math.max(0, Math.ceil(ms / 1000));
  return s >= 60 ? `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}` : String(s);
}

// ---- lobby ------------------------------------------------------------------------------------

interface SettingsFormProps {
  settings: DrawGameSettings;
  editable: boolean;
  onChange: (settings: DrawGameSettings) => void;
}

function NumberSelect({
  label,
  value,
  options,
  suffix,
  disabled,
  tip,
  onChange,
}: {
  label: string;
  value: number;
  options: number[];
  suffix?: string;
  disabled: boolean;
  tip: string;
  onChange: (v: number) => void;
}) {
  return (
    <label className="draw-setting" data-tooltip={tip}>
      <span className="draw-setting-label">{label}</span>
      <select
        className="aero-select"
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(Number(e.target.value))}
      >
        {options.map((o) => (
          <option key={o} value={o}>
            {o}
            {suffix ?? ""}
          </option>
        ))}
      </select>
    </label>
  );
}

function SettingsForm({ settings, editable, onChange }: SettingsFormProps) {
  const set = (patch: Partial<DrawGameSettings>) => onChange({ ...settings, ...patch });
  return (
    <div className="draw-settings">
      <NumberSelect
        label="Rounds"
        value={settings.rounds}
        options={[1, 2, 3, 4, 5, 6, 8, 10]}
        disabled={!editable}
        tip="Every player draws once per round."
        onChange={(rounds) => set({ rounds })}
      />
      <NumberSelect
        label="Draw time"
        value={settings.draw_time_secs}
        options={[30, 45, 60, 80, 100, 120, 150, 180, 240, 300]}
        suffix=" s"
        disabled={!editable}
        tip="Seconds the drawer has per turn."
        onChange={(draw_time_secs) => set({ draw_time_secs })}
      />
      <NumberSelect
        label="Word choices"
        value={settings.word_choices}
        options={[1, 2, 3, 4, 5]}
        disabled={!editable}
        tip="How many words the drawer picks from."
        onChange={(word_choices) => set({ word_choices })}
      />
      <NumberSelect
        label="Hints"
        value={settings.max_hints}
        options={[0, 1, 2, 3, 4, 5, 6]}
        disabled={!editable}
        tip="Letters revealed over time (never more than half the word)."
        onChange={(max_hints) => set({ max_hints })}
      />
      <label
        className="draw-setting draw-setting-check"
        data-tooltip="Only offer words players submitted. Falls back to built-in words when none are left."
      >
        <input
          type="checkbox"
          checked={settings.custom_words_only}
          disabled={!editable}
          onChange={(e) => set({ custom_words_only: e.target.checked })}
        />
        <span>Custom words only</span>
      </label>
    </div>
  );
}

/** Split pasted/typed text into words: commas, semicolons and new lines separate. */
function splitWords(text: string): string[] {
  return text
    .split(/[,;\n]/)
    .map((w) => w.trim())
    .filter((w) => w.length > 0);
}

interface CustomWordsProps {
  state: DrawGameState;
  onSubmit: (words: string[]) => void;
  onRemove: (word: string) => void;
}

function CustomWords({ state, onSubmit, onRemove }: CustomWordsProps) {
  const [text, setText] = useState("");
  const words = splitWords(text);
  const add = () => {
    if (words.length === 0) return;
    onSubmit(words);
    setText("");
  };
  const othersWords = state.custom_words_left - state.my_words.filter((w) => !w.used).length;
  return (
    <div className="draw-words">
      <div className="draw-panel-title">Your secret words</div>
      <p className="draw-words-hint">
        Words you add are given to the <b>other</b> players to draw — never to you. Nobody else
        sees your list. Separate words with commas or new lines.
      </p>
      <div className="draw-words-entry">
        <textarea
          className="aero-input draw-words-input"
          rows={2}
          value={text}
          placeholder="e.g. rubber duck, lava lamp, moon boot"
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              add();
            }
          }}
        />
        <button
          type="button"
          className="aero-btn aero-btn-primary"
          disabled={words.length === 0}
          onClick={add}
        >
          Add{words.length > 1 ? ` ${words.length}` : ""}
        </button>
      </div>
      {state.my_words.length > 0 ? (
        <ul className="draw-word-chips">
          {state.my_words.map((w) => (
            <li
              key={w.text}
              className={`draw-word-chip ${w.used ? "is-used" : ""}`}
              data-tooltip={w.used ? "Already drawn" : undefined}
            >
              <span>{w.text}</span>
              {!w.used && (
                <button
                  type="button"
                  className="draw-word-remove"
                  aria-label={`Remove ${w.text}`}
                  data-tooltip="Remove this word"
                  onClick={() => onRemove(w.text)}
                >
                  ×
                </button>
              )}
            </li>
          ))}
        </ul>
      ) : (
        <div className="draw-words-empty">You have not added any words yet.</div>
      )}
      <div className="draw-words-pool">
        {othersWords > 0
          ? `${othersWords} word${othersWords === 1 ? "" : "s"} from other players waiting for you.`
          : "No words from other players yet."}
      </div>
    </div>
  );
}

interface LobbyPanelProps {
  state: DrawGameState;
  isHost: boolean;
  onConfigure: (settings: DrawGameSettings) => void;
  onStart: () => void;
  onInvite: () => void;
  inviteSent: boolean;
  onSubmitWords: (words: string[]) => void;
  onRemoveWord: (word: string) => void;
}

export function LobbyPanel({
  state,
  isHost,
  onConfigure,
  onStart,
  onInvite,
  inviteSent,
  onSubmitWords,
  onRemoveWord,
}: LobbyPanelProps) {
  const host = nickname(state, state.host_session_id);
  const enough = state.players.length >= 2;
  return (
    <div className="draw-panel-scroll">
      <div className="draw-lobby">
        <div className="draw-lobby-head">
          <div>
            <div className="draw-lobby-title">Draw &amp; Guess</div>
            <div className="draw-lobby-sub">
              One player draws, everyone else races to guess the word in chat. Faster guesses
              score more; the drawer scores when people guess.
            </div>
          </div>
          <button
            type="button"
            className="aero-btn"
            data-tooltip="Post a Join card in this channel's chat"
            onClick={onInvite}
          >
            {inviteSent ? "Invite posted ✔" : "Invite to chat"}
          </button>
        </div>

        <div className="draw-lobby-grid">
          <div className="draw-lobby-card">
            <div className="draw-panel-title">
              Game settings {!isHost && <span className="draw-muted">(set by {host})</span>}
            </div>
            <SettingsForm settings={state.settings} editable={isHost} onChange={onConfigure} />
            <div className="draw-lobby-start">
              {isHost ? (
                <button
                  type="button"
                  className="aero-btn aero-btn-primary draw-start-btn"
                  disabled={!enough}
                  data-tooltip={enough ? "Start the game for everyone" : "Waiting for a second player"}
                  onClick={onStart}
                >
                  Start game
                </button>
              ) : (
                <span className="draw-muted">Waiting for {host} to start the game…</span>
              )}
              {!enough && <span className="draw-muted">At least two players are needed.</span>}
            </div>
          </div>
          <div className="draw-lobby-card">
            <CustomWords state={state} onSubmit={onSubmitWords} onRemove={onRemoveWord} />
          </div>
        </div>
      </div>
    </div>
  );
}

// ---- overlays ---------------------------------------------------------------------------------

interface ChoosingProps {
  state: DrawGameState;
  mySessionId: number | null;
  remainingMs: number;
  onChoose: (index: number) => void;
}

export function ChoosingOverlay({ state, mySessionId, remainingMs, onChoose }: ChoosingProps) {
  if (state.phase.phase !== "choosing") return null;
  const mine = state.phase.drawer === mySessionId;
  return (
    <div className="draw-overlay">
      <div className="draw-overlay-card">
        {mine ? (
          <>
            <div className="draw-overlay-title">Choose a word to draw</div>
            <div className="draw-choices">
              {state.phase.choices.map((w, i) => (
                <button
                  key={w}
                  type="button"
                  className="aero-btn aero-btn-primary draw-choice-btn"
                  data-tooltip={`Press ${i + 1} to pick`}
                  onClick={() => onChoose(i)}
                >
                  {w}
                </button>
              ))}
            </div>
          </>
        ) : (
          <div className="draw-overlay-title">
            {nickname(state, state.phase.drawer)} is choosing a word…
          </div>
        )}
        <div className="draw-overlay-sub">
          Round {state.round} of {state.settings.rounds} · {formatSeconds(remainingMs)} s
          {mine ? " until one is picked for you" : ""}
        </div>
      </div>
    </div>
  );
}

export function RevealOverlay({ state }: { state: DrawGameState }) {
  if (state.phase.phase !== "reveal") return null;
  const { word, reason, scores, drawer } = state.phase;
  return (
    <div className="draw-overlay is-transparent">
      <div className="draw-overlay-card">
        <div className="draw-overlay-sub">{REASON_TEXT[reason]}</div>
        <div className="draw-overlay-title">
          The word was <span className="draw-reveal-word">{word}</span>
        </div>
        <ul className="draw-turn-scores">
          {scores.map((s) => (
            <li key={s.session_id} className={s.points > 0 ? "is-plus" : ""}>
              <span>
                {nickname(state, s.session_id)}
                {s.session_id === drawer ? " (drew)" : ""}
              </span>
              <span className="mono">+{s.points}</span>
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}

interface GameOverProps {
  state: DrawGameState;
  isHost: boolean;
  onPlayAgain: () => void;
  onLobby: () => void;
}

const MEDALS = ["🥇", "🥈", "🥉"];

export function GameOverPanel({ state, isHost, onPlayAgain, onLobby }: GameOverProps) {
  const ranked = [...state.players].sort((a, b) => b.score - a.score);
  return (
    <div className="draw-overlay">
      <div className="draw-overlay-card draw-gameover">
        <div className="draw-overlay-title">Game over!</div>
        <ol className="draw-podium">
          {ranked.map((p, i) => (
            <li key={p.session_id} className={i === 0 ? "is-winner" : ""}>
              <span className="draw-podium-place">{MEDALS[i] ?? `#${i + 1}`}</span>
              <span className="draw-podium-name">{p.nickname}</span>
              <span className="mono">{p.score} pts</span>
            </li>
          ))}
        </ol>
        {isHost ? (
          <div className="draw-overlay-actions">
            <button type="button" className="aero-btn aero-btn-primary" onClick={onPlayAgain}>
              Play again
            </button>
            <button
              type="button"
              className="aero-btn"
              data-tooltip="Change settings and words before the next game"
              onClick={onLobby}
            >
              Back to lobby
            </button>
          </div>
        ) : (
          <div className="draw-overlay-sub">
            Waiting for {nickname(state, state.host_session_id)} to start a new game…
          </div>
        )}
      </div>
    </div>
  );
}

interface NoGameProps {
  connected: boolean;
  games: DrawGameSummary[];
  channelName: (id: number) => string;
  onJoin: (channelId: number) => void;
  onClose: () => void;
}

export function NoGamePanel({ connected, games, channelName, onJoin, onClose }: NoGameProps) {
  return (
    <div className="draw-overlay">
      <div className="draw-overlay-card">
        <div className="draw-overlay-title">
          {connected ? "You are not in a game" : "Not connected to a server"}
        </div>
        {connected && games.length > 0 && (
          <ul className="draw-open-games">
            {games.map((g) => (
              <li key={g.game_id}>
                <span>
                  <b>#{channelName(g.channel_id)}</b> · hosted by {g.host_nickname} ·{" "}
                  {g.player_count} player{g.player_count === 1 ? "" : "s"}
                  {g.in_progress ? ` · round ${g.round}/${g.rounds}` : " · in the lobby"}
                </span>
                <button
                  type="button"
                  className="aero-btn aero-btn-primary aero-btn-xs"
                  onClick={() => onJoin(g.channel_id)}
                >
                  Join
                </button>
              </li>
            ))}
          </ul>
        )}
        {connected && games.length === 0 && (
          <div className="draw-overlay-sub">
            Start a game with the Draw &amp; Guess button in a channel&apos;s chat.
          </div>
        )}
        <div className="draw-overlay-actions">
          <button type="button" className="aero-btn" onClick={onClose}>
            Close window
          </button>
        </div>
      </div>
    </div>
  );
}
