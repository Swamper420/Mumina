import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  drawGameRequest,
  drawGameView,
  getState,
  isTauriRuntime,
  sendChatMessage,
  subscribeDrawGame,
  subscribeDrawGameResync,
  subscribeState,
} from "../ipc";
import { TitleBar } from "../TitleBar";
import { TooltipLayer } from "../TooltipLayer";
import type {
  ClientSnapshot,
  DrawChatEntry,
  DrawGameEnvelope,
  DrawGameEvent,
  DrawGameRequest,
  DrawGameState,
  DrawGameView,
  DrawOp,
} from "../types";
import { DrawingBoard, type ToolState } from "./DrawingBoard";
import { DrawToolbar, PALETTE, TOOL_KEYS } from "./DrawToolbar";
import { inviteMessageBody } from "./invite";
import { OpSender } from "./opSender";
import { GameChat, PlayerList, drawerOf } from "./SidePanels";
import {
  ChoosingOverlay,
  GameOverPanel,
  LobbyPanel,
  NoGamePanel,
  RevealOverlay,
  formatSeconds,
} from "./StagePanels";
import { DrawingSurface, MAX_CANVAS_POINTS, MAX_DIAMETER_PX, sanitizeOp } from "./surface";

const CHAT_LIMIT = 300;

function stripTag<T extends { event: string }>(e: T): Omit<T, "event"> {
  const { event: _event, ...rest } = e;
  return rest;
}

function closeWindow() {
  if (isTauriRuntime()) void getCurrentWindow().close();
  else window.close();
}

/** Word display for the top bar: letters as boxes, spaces as gaps. */
function HintWord({ text }: { text: string }) {
  const words = text.split(" ");
  return (
    <span className="draw-hint" aria-label={text.replace(/_/g, "blank ")}>
      {words.map((w, wi) => (
        <span key={wi} className="draw-hint-word">
          {[...w].map((ch, i) => (
            <span key={i} className={`draw-hint-ch ${ch === "_" ? "is-blank" : ""}`}>
              {ch === "_" ? "" : ch}
            </span>
          ))}
        </span>
      ))}
      <span className="draw-hint-len">
        {words.map((w) => [...w].filter((c) => c !== "-" && c !== "'").length).join(" ")}
      </span>
    </span>
  );
}

/** The Draw & Guess window (`draw.html`). */
export function DrawGameApp() {
  const surface = useMemo(() => new DrawingSurface(), []);
  const [snapshot, setSnapshot] = useState<ClientSnapshot | null>(null);
  const [game, setGame] = useState<DrawGameState | null>(null);
  const [deadline, setDeadline] = useState(0);
  const [now, setNow] = useState(() => performance.now());
  const [chat, setChat] = useState<DrawChatEntry[]>([]);
  // Bumped when the canvas history changes so the toolbar's undo/redo state re-renders.
  const [, setCanvasVersion] = useState(0);
  const [focusToken, setFocusToken] = useState(0);
  const [inviteSentFor, setInviteSentFor] = useState<number | null>(null);
  const [tools, setTools] = useState<ToolState>({
    tool: "brush",
    color: 0x000000,
    size: 6,
    smoothing: 1,
    pressure: true,
  });
  const [windowState, setWindowState] = useState({ maximized: false, focused: true });

  const seqRef = useRef(0);
  const turnRef = useRef(0);
  const gameIdRef = useRef<number | null>(null);
  const loadingRef = useRef(true);
  const bufferRef = useRef<DrawGameEnvelope[]>([]);
  const previousToolRef = useRef<ToolState["tool"]>("brush");

  const pushLocalChat = useCallback((kind: DrawChatEntry["kind"], text: string) => {
    setChat((c) => [...c, { kind, session_id: null, nickname: "", text }].slice(-CHAT_LIMIT));
  }, []);

  const sender = useMemo(() => new OpSender((msg) => pushLocalChat("error", msg)), [pushLocalChat]);

  const request = useCallback(
    (req: DrawGameRequest) => {
      drawGameRequest(req).catch((err: unknown) => pushLocalChat("error", String(err)));
    },
    [pushLocalChat]
  );

  // ---- game event stream --------------------------------------------------------------------

  const applyState = useCallback(
    (s: DrawGameState) => {
      if (s.turn_id !== turnRef.current) {
        sender.discard();
        surface.reset();
        turnRef.current = s.turn_id;
        setCanvasVersion((v) => v + 1);
      }
      const p = s.phase;
      const remaining =
        p.phase === "choosing" || p.phase === "drawing" || p.phase === "reveal"
          ? p.remaining_ms
          : 0;
      setDeadline(performance.now() + remaining);
      gameIdRef.current = s.game_id;
      setGame(s);
    },
    [sender, surface]
  );

  const applyView = useCallback(
    (view: DrawGameView) => {
      surface.load(view.canvas_ops);
      turnRef.current = view.turn_id;
      gameIdRef.current = view.state?.game_id ?? null;
      seqRef.current = view.seq;
      setChat(view.chat.slice(-CHAT_LIMIT));
      setCanvasVersion((v) => v + 1);
      if (view.state) applyState(view.state);
      else setGame(null);
    },
    [applyState, surface]
  );

  const applyEvent = useCallback(
    (e: DrawGameEvent) => {
      switch (e.event) {
        case "state": {
          const s = stripTag(e);
          if (gameIdRef.current !== s.game_id) setChat([]);
          applyState(s);
          break;
        }
        case "draw":
          if (e.turn_id === turnRef.current) {
            for (const op of e.ops) surface.apply(op);
          }
          break;
        case "canvas":
          surface.load(e.ops);
          turnRef.current = e.turn_id;
          setCanvasVersion((v) => v + 1);
          break;
        case "chat":
          setChat((c) => [...c, stripTag(e)].slice(-CHAT_LIMIT));
          break;
        case "closed":
          if (e.game_id === gameIdRef.current) {
            gameIdRef.current = null;
            setGame(null);
          }
          break;
        case "listed":
          break;
      }
    },
    [applyState, surface]
  );

  const resync = useCallback(async () => {
    loadingRef.current = true;
    bufferRef.current = [];
    await sender.drain();
    try {
      applyView(await drawGameView());
    } finally {
      loadingRef.current = false;
      const buffered = bufferRef.current;
      bufferRef.current = [];
      for (const env of buffered) handleEnvelopeRef.current(env);
    }
  }, [applyView, sender]);

  const handleEnvelope = useCallback(
    (env: DrawGameEnvelope) => {
      if (loadingRef.current) {
        bufferRef.current.push(env);
        return;
      }
      if (env.seq <= seqRef.current) return; // already part of the loaded view
      if (env.seq !== seqRef.current + 1) {
        void resync(); // missed something: reload everything
        return;
      }
      seqRef.current = env.seq;
      applyEvent(env.event);
    },
    [applyEvent, resync]
  );
  const handleEnvelopeRef = useRef(handleEnvelope);
  handleEnvelopeRef.current = handleEnvelope;

  useEffect(() => {
    let disposed = false;
    const unlisten: (() => void)[] = [];
    void (async () => {
      const subs = await Promise.all([
        subscribeDrawGame((env) => handleEnvelopeRef.current(env)),
        subscribeDrawGameResync(() => void resync()),
        subscribeState((s) => setSnapshot(s)),
      ]);
      if (disposed) {
        subs.forEach((u) => u());
        return;
      }
      unlisten.push(...subs);
      setSnapshot(await getState());
      await resync();
    })();
    return () => {
      disposed = true;
      unlisten.forEach((u) => u());
    };
  }, [resync]);

  // Leaving (or losing the connection) is only visible in the roster snapshot.
  const inGame = snapshot?.draw_game_channel_id != null;
  useEffect(() => {
    if (snapshot && !inGame && gameIdRef.current !== null) {
      gameIdRef.current = null;
      setGame(null);
      surface.reset();
    }
  }, [snapshot, inGame, surface]);

  // ---- derived ------------------------------------------------------------------------------

  const me = snapshot?.session_id ?? null;
  const phase = game?.phase.phase ?? null;
  const drawer = game ? drawerOf(game) : null;
  const canDraw = phase === "drawing" && drawer === me && me !== null;
  const isHost = game !== null && game.host_session_id === me;
  const timed = phase === "choosing" || phase === "drawing" || phase === "reveal";
  const remainingMs = timed ? Math.max(0, deadline - now) : 0;
  const myPlayer = game?.players.find((p) => p.session_id === me);
  const channelName = useCallback(
    (id: number) => snapshot?.channels.find((c) => c.id === id)?.name ?? `channel ${id}`,
    [snapshot]
  );

  useEffect(() => {
    if (!timed) return;
    const id = window.setInterval(() => setNow(performance.now()), 200);
    return () => window.clearInterval(id);
  }, [timed]);

  // Guessers get the keyboard as soon as a drawing starts.
  useEffect(() => {
    if (phase === "drawing" && !canDraw) setFocusToken((t) => t + 1);
  }, [phase, canDraw, game?.turn_id]);

  // ---- drawing ------------------------------------------------------------------------------

  const emit = useCallback(
    (op: DrawOp): boolean => {
      const clean = sanitizeOp(op);
      if (!clean || !surface.apply(clean)) {
        if (op.op === "stroke" && surface.pointCount >= MAX_CANVAS_POINTS * 0.98) {
          pushLocalChat("error", "The canvas is full: undo or clear to keep drawing.");
        }
        return false;
      }
      sender.push(clean);
      if (clean.op !== "extend") setCanvasVersion((v) => v + 1);
      return true;
    },
    [pushLocalChat, sender, surface]
  );

  const changeTools = useCallback((patch: Partial<ToolState>) => {
    setTools((t) => {
      if (patch.tool && patch.tool !== t.tool && t.tool !== "picker") {
        previousToolRef.current = t.tool;
      }
      const next = { ...t, ...patch };
      next.size = Math.min(MAX_DIAMETER_PX, Math.max(1, Math.round(next.size)));
      return next;
    });
  }, []);

  // Choosing a colour leaves the eraser/eyedropper (decided on the latest state, never props).
  const paletteColor = useCallback((color: number) => {
    setTools((t) => ({
      ...t,
      color,
      tool: t.tool === "eraser" || t.tool === "picker" ? "brush" : t.tool,
    }));
  }, []);

  const pickColor = useCallback(
    (color: number) => {
      setTools((t) => ({
        ...t,
        color,
        tool: t.tool === "picker" ? previousToolRef.current : t.tool,
      }));
    },
    []
  );

  // Keyboard: tools, sizes, colours, undo/redo, word choice.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName)) return;
      const key = e.key.toLowerCase();
      if (game?.phase.phase === "choosing" && game.phase.drawer === me && /^[1-5]$/.test(key)) {
        const index = Number(key) - 1;
        if (index < game.phase.choices.length) request({ kind: "choose_word", index });
        return;
      }
      if (!canDraw) return;
      if ((e.ctrlKey || e.metaKey) && key === "z") {
        e.preventDefault();
        emit({ op: e.shiftKey ? "redo" : "undo" });
      } else if ((e.ctrlKey || e.metaKey) && key === "y") {
        e.preventDefault();
        emit({ op: "redo" });
      } else if (e.ctrlKey || e.metaKey || e.altKey) {
        return;
      } else if (TOOL_KEYS[key]) {
        changeTools({ tool: TOOL_KEYS[key] });
      } else if (key === "[" || key === "]") {
        const step = Math.max(1, Math.round(tools.size * 0.15));
        changeTools({ size: tools.size + (key === "]" ? step : -step) });
      } else if (/^[1-9]$/.test(key)) {
        paletteColor(PALETTE[Number(key) - 1]);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [canDraw, changeTools, emit, game, me, paletteColor, request, tools.size]);

  // Ctrl+wheel over the canvas resizes the brush (and must not zoom the page).
  const stageRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = stageRef.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      if (!e.ctrlKey) return;
      e.preventDefault();
      if (!canDraw) return;
      setTools((t) => {
        const step = Math.max(1, Math.round(t.size * 0.12));
        const size = Math.min(MAX_DIAMETER_PX, Math.max(1, t.size + (e.deltaY < 0 ? step : -step)));
        return { ...t, size };
      });
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [canDraw]);

  // ---- render -------------------------------------------------------------------------------

  const subtitle = game ? `Draw & Guess · #${channelName(game.channel_id)}` : "Draw & Guess";
  let chatPlaceholder = "Chat with the other players…";
  if (phase === "drawing") {
    chatPlaceholder =
      canDraw || myPlayer?.guessed
        ? "Chat with players who already guessed…"
        : "Type your guess here and press Enter…";
  }

  let wordBar: React.ReactNode = null;
  if (game) {
    const p = game.phase;
    if (p.phase === "drawing") {
      wordBar = p.word ? (
        <span className="draw-word-known">
          <span className="draw-muted">{canDraw ? "Draw this:" : "You guessed:"}</span>
          <HintWord text={p.word} />
        </span>
      ) : (
        <HintWord text={p.hint} />
      );
    } else if (p.phase === "choosing") {
      wordBar = <span className="draw-muted">Picking a word…</span>;
    } else if (p.phase === "reveal") {
      wordBar = <HintWord text={p.word} />;
    } else if (p.phase === "lobby") {
      wordBar = <span className="draw-muted">Lobby: add words and wait for the host to start</span>;
    } else {
      wordBar = <span className="draw-muted">Game over</span>;
    }
  }

  const showBoard = game !== null && phase !== "lobby";

  return (
    <div
      className={`aero-shell draw-shell ${windowState.maximized ? "is-maximized" : ""} ${
        windowState.focused ? "" : "is-unfocused"
      }`}
    >
      <TitleBar subtitle={subtitle} windowTitle={`${subtitle} — Mumina`} onWindowStateChange={setWindowState} />

      <div className="draw-topbar">
        <div className="draw-topbar-left">
          {game && (phase === "choosing" || phase === "drawing" || phase === "reveal") && (
            <span className="draw-round">
              Round {game.round}/{game.settings.rounds}
            </span>
          )}
          {timed && (
            <span
              className={`draw-timer mono ${phase === "drawing" && remainingMs < 10_000 ? "is-low" : ""}`}
              data-tooltip="Time left"
            >
              {formatSeconds(remainingMs)}
            </span>
          )}
        </div>
        <div className="draw-topbar-word">{wordBar}</div>
        <div className="draw-topbar-right">
          {game && (phase === "choosing" || phase === "drawing") && (drawer === me || isHost) && (
            <button
              type="button"
              className="aero-btn aero-btn-xs"
              data-tooltip={drawer === me ? "Give up this turn" : "Skip this player's turn (host)"}
              onClick={() => request({ kind: "skip_turn" })}
            >
              {drawer === me ? "Give up" : "Skip turn"}
            </button>
          )}
          <button
            type="button"
            className="aero-btn aero-btn-xs aero-btn-danger"
            data-tooltip="Leave the game and close this window"
            onClick={closeWindow}
          >
            Leave
          </button>
        </div>
      </div>

      <div className="draw-main">
        {game && <PlayerList state={game} mySessionId={me} />}

        <section className="draw-stage" ref={stageRef}>
          <div className="draw-canvas-area">
            {showBoard && (
              <DrawingBoard
                surface={surface}
                canDraw={canDraw}
                tools={tools}
                onPickColor={pickColor}
                emit={emit}
              />
            )}
            {game && phase === "lobby" && (
              <LobbyPanel
                state={game}
                isHost={isHost}
                onConfigure={(settings) => request({ kind: "configure", settings })}
                onStart={() => request({ kind: "start" })}
                inviteSent={inviteSentFor === game.game_id}
                onInvite={() => {
                  sendChatMessage(game.channel_id, inviteMessageBody(game.game_id), null)
                    .then(() => setInviteSentFor(game.game_id))
                    .catch((err: unknown) => pushLocalChat("error", String(err)));
                }}
                onSubmitWords={(words) => request({ kind: "submit_words", words })}
                onRemoveWord={(word) => request({ kind: "remove_word", word })}
              />
            )}
            {game && (
              <ChoosingOverlay
                state={game}
                mySessionId={me}
                remainingMs={remainingMs}
                onChoose={(index) => request({ kind: "choose_word", index })}
              />
            )}
            {game && <RevealOverlay state={game} />}
            {game && phase === "game_over" && (
              <GameOverPanel
                state={game}
                isHost={isHost}
                onPlayAgain={() => request({ kind: "start" })}
                onLobby={() => request({ kind: "return_to_lobby" })}
              />
            )}
            {!game && (
              <NoGamePanel
                connected={snapshot?.connection.status === "connected"}
                games={snapshot?.draw_games ?? []}
                channelName={channelName}
                onJoin={(channel_id) => request({ kind: "join", channel_id })}
                onClose={closeWindow}
              />
            )}
          </div>
          {canDraw && (
            <DrawToolbar
              tools={tools}
              onChange={changeTools}
              onPaletteColor={paletteColor}
              canUndo={surface.canUndo}
              canRedo={surface.canRedo}
              canClear={!surface.isBlank}
              onUndo={() => emit({ op: "undo" })}
              onRedo={() => emit({ op: "redo" })}
              onClear={() => emit({ op: "clear" })}
              fullness={surface.pointCount / MAX_CANVAS_POINTS}
            />
          )}
        </section>

        {game && (
          <GameChat
            entries={chat}
            placeholder={chatPlaceholder}
            disabled={!inGame}
            focusToken={focusToken}
            onSend={(text) => request({ kind: "guess", text })}
          />
        )}
      </div>
      <TooltipLayer />
    </div>
  );
}
