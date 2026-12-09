import type { DrawGameSummary } from "../types";
import { SketchIcon } from "./toolIcons";

interface DrawInviteCardProps {
  gameId: number;
  author: string;
  /** The channel's open game, if any. */
  game: DrawGameSummary | null;
  /** We already play in this game. */
  joined: boolean;
  onJoin?: () => void;
}

/** Chat card for a `[draw-game:…]` invite message. */
export function DrawInviteCard({ gameId, author, game, joined, onJoin }: DrawInviteCardProps) {
  const live = game !== null && game.game_id === gameId;
  let status: string;
  if (!live) {
    status = "This game has ended.";
  } else {
    const players = `${game.player_count} player${game.player_count === 1 ? "" : "s"}`;
    status = game.in_progress
      ? `${players} · round ${game.round} of ${game.rounds}`
      : `${players} · waiting in the lobby`;
  }
  return (
    <div className={`chat-draw-invite ${live ? "" : "is-ended"}`}>
      <span className="chat-draw-invite-icon">
        <SketchIcon size={26} />
      </span>
      <span className="chat-draw-invite-main">
        <span className="chat-draw-invite-title">Draw &amp; Guess · {author}&apos;s game</span>
        <span className="chat-draw-invite-sub">{status}</span>
      </span>
      {live && onJoin && (
        <button
          type="button"
          className="aero-btn aero-btn-primary"
          data-tooltip={joined ? "Bring the game window to the front" : "Join and open the game window"}
          onClick={onJoin}
        >
          {joined ? "Open game" : "Join game"}
        </button>
      )}
    </div>
  );
}
