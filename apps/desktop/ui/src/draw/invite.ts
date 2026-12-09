/**
 * Draw & Guess chat invites are ordinary chat messages ending in a marker such as
 * `[draw-game:5f3a9c01]` (the game id in hex), so clients without game support still show
 * readable text. The chat pane turns them into Join cards.
 */

const INVITE_RE = /\[draw-game:([0-9a-f]{1,8})\]\s*$/;

export function inviteMessageBody(gameId: number): string {
  return `🎨 Join my Draw & Guess game! [draw-game:${gameId.toString(16)}]`;
}

/** The game id of an invite message, or null. */
export function parseInviteGameId(body: string): number | null {
  const m = INVITE_RE.exec(body);
  return m ? parseInt(m[1], 16) : null;
}

/** The message text without the marker. */
export function inviteDisplayText(body: string): string {
  return body.replace(INVITE_RE, "").trim();
}
