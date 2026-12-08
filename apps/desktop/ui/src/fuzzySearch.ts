import type { ChatMessageView } from "./types";

export interface TextRange {
  start: number;
  end: number;
}

export interface FuzzyMessageMatch {
  messageId: number;
  score: number;
  bodyRanges: TextRange[];
  authorRanges: TextRange[];
  attachmentRanges: TextRange[];
}

export interface HighlightSegment {
  text: string;
  hit: boolean;
}

function isWordBoundary(text: string, index: number): boolean {
  if (index <= 0) return true;
  const prev = text.charCodeAt(index - 1);
  // Non-alphanumeric separator (space, punctuation, slash, underscore, etc.)
  const isAlnum =
    (prev >= 48 && prev <= 57) ||
    (prev >= 65 && prev <= 90) ||
    (prev >= 97 && prev <= 122);
  return !isAlnum;
}

/** Damerau-Levenshtein distance bounded to <= 1 edit (fast early exit). */
function withinOneEdit(a: string, b: string): boolean {
  const la = a.length;
  const lb = b.length;
  if (Math.abs(la - lb) > 1) return false;
  if (a === b) return true;

  let i = 0;
  let j = 0;
  let edits = 0;
  while (i < la && j < lb) {
    if (a[i] === b[j]) {
      i += 1;
      j += 1;
      continue;
    }
    if (edits > 0) return false;
    edits += 1;
    // Adjacent transposition (e.g. "vedio" <-> "video")
    if (i + 1 < la && j + 1 < lb && a[i] === b[j + 1] && a[i + 1] === b[j]) {
      i += 2;
      j += 2;
    } else if (la > lb) {
      i += 1;
    } else if (lb > la) {
      j += 1;
    } else {
      i += 1;
      j += 1;
    }
  }
  if (i < la || j < lb) {
    edits += 1;
  }
  return edits <= 1;
}

interface TokenMatch {
  score: number;
  ranges: TextRange[];
}

/** Fuzzy-match a single lowercased token against `text`. */
function matchToken(text: string, tokenLower: string): TokenMatch | null {
  if (!text || !tokenLower) return null;
  const lower = text.toLowerCase();

  // Tier 1: Exact substring match (best score, bonus at word boundary).
  const exactIdx = lower.indexOf(tokenLower);
  if (exactIdx !== -1) {
    const boundaryBonus = isWordBoundary(text, exactIdx) ? 25 : 0;
    return {
      score: 120 + boundaryBonus + Math.min(tokenLower.length * 4, 40),
      ranges: [{ start: exactIdx, end: exactIdx + tokenLower.length }],
    };
  }

  // Tier 2: Compact fuzzy subsequence match (prefer consecutive runs and word starts).
  if (tokenLower.length >= 2) {
    let bestScore = -1;
    let bestIndices: number[] | null = null;
    const maxSpan = Math.max(tokenLower.length * 3, tokenLower.length + 10);

    for (let start = 0; start < lower.length; start += 1) {
      if (lower[start] !== tokenLower[0]) continue;
      const indices: number[] = [start];
      let ti = 1;
      let cursor = start + 1;
      while (ti < tokenLower.length && cursor < lower.length) {
        if (cursor - start > maxSpan) break;
        if (lower[cursor] === tokenLower[ti]) {
          indices.push(cursor);
          ti += 1;
        }
        cursor += 1;
      }
      if (ti === tokenLower.length) {
        const span = indices[indices.length - 1] - start + 1;
        let consecutive = 0;
        let boundaries = isWordBoundary(text, start) ? 1 : 0;
        for (let k = 1; k < indices.length; k += 1) {
          if (indices[k] === indices[k - 1] + 1) consecutive += 1;
          else if (isWordBoundary(text, indices[k])) boundaries += 1;
        }
        const score = 55 + consecutive * 10 + boundaries * 8 - (span - tokenLower.length) * 2;
        if (score > bestScore) {
          bestScore = score;
          bestIndices = indices;
        }
      }
    }

    if (bestIndices && bestScore > 20) {
      const ranges: TextRange[] = [];
      for (const idx of bestIndices) {
        const last = ranges[ranges.length - 1];
        if (last && last.end === idx) {
          last.end = idx + 1;
        } else {
          ranges.push({ start: idx, end: idx + 1 });
        }
      }
      return { score: bestScore, ranges };
    }
  }

  // Tier 3: Typo-tolerant 1-edit match on words (or prefixes) for tokens >= 4 chars.
  if (tokenLower.length >= 4) {
    const wordRegex = /[a-z0-9]+/gi;
    let bestWord: TokenMatch | null = null;
    let m: RegExpExecArray | null;
    while ((m = wordRegex.exec(lower)) !== null) {
      const word = m[0];
      const start = m.index;
      if (Math.abs(word.length - tokenLower.length) <= 1 && withinOneEdit(word, tokenLower)) {
        const candidate: TokenMatch = {
          score: 48,
          ranges: [{ start, end: start + word.length }],
        };
        if (!bestWord || candidate.score > bestWord.score) {
          bestWord = candidate;
        }
      } else if (word.length > tokenLower.length) {
        const prefix = word.slice(0, tokenLower.length);
        if (withinOneEdit(prefix, tokenLower)) {
          const candidate: TokenMatch = {
            score: 38,
            ranges: [{ start, end: start + prefix.length }],
          };
          if (!bestWord || candidate.score > bestWord.score) {
            bestWord = candidate;
          }
        }
      }
    }
    if (bestWord) return bestWord;
  }

  return null;
}

export function mergeRanges(ranges: TextRange[]): TextRange[] {
  if (ranges.length <= 1) return ranges;
  const sorted = [...ranges].sort((a, b) => a.start - b.start || a.end - b.end);
  const merged: TextRange[] = [{ ...sorted[0] }];
  for (let i = 1; i < sorted.length; i += 1) {
    const cur = sorted[i];
    const last = merged[merged.length - 1];
    if (cur.start <= last.end) {
      if (cur.end > last.end) last.end = cur.end;
    } else {
      merged.push({ ...cur });
    }
  }
  return merged;
}

export function splitHighlightSegments(
  text: string,
  ranges: TextRange[] | undefined
): HighlightSegment[] {
  if (!ranges || ranges.length === 0) {
    return [{ text, hit: false }];
  }
  const merged = mergeRanges(ranges);
  const segments: HighlightSegment[] = [];
  let cursor = 0;
  for (const r of merged) {
    const start = Math.max(0, Math.min(text.length, r.start));
    const end = Math.max(start, Math.min(text.length, r.end));
    if (start > cursor) {
      segments.push({ text: text.slice(cursor, start), hit: false });
    }
    if (end > start) {
      segments.push({ text: text.slice(start, end), hit: true });
    }
    cursor = end;
  }
  if (cursor < text.length) {
    segments.push({ text: text.slice(cursor), hit: false });
  }
  return segments;
}

/**
 * Fuzzy-search chat messages across body, author nickname, and attachment filename.
 * Every whitespace-separated token in `query` must match at least one field.
 */
export function fuzzySearchMessages(
  messages: ChatMessageView[],
  query: string
): FuzzyMessageMatch[] {
  const tokens = query
    .trim()
    .toLowerCase()
    .split(/\s+/)
    .filter((t) => t.length > 0);
  if (tokens.length === 0) return [];

  const results: FuzzyMessageMatch[] = [];
  for (const msg of messages) {
    if (msg.deleted_at_unix_ms !== null) continue;
    let totalScore = 0;
    const bodyRanges: TextRange[] = [];
    const authorRanges: TextRange[] = [];
    const attachmentRanges: TextRange[] = [];
    let matchedAll = true;

    for (const token of tokens) {
      const bodyHit = matchToken(msg.body, token);
      const authorHit = matchToken(msg.sender_nickname, token);
      const attHit = msg.attachment ? matchToken(msg.attachment.filename, token) : null;

      let bestTokenScore = -1;
      if (bodyHit) {
        bestTokenScore = Math.max(bestTokenScore, bodyHit.score + 10);
        bodyRanges.push(...bodyHit.ranges);
      }
      if (authorHit) {
        bestTokenScore = Math.max(bestTokenScore, authorHit.score);
        authorRanges.push(...authorHit.ranges);
      }
      if (attHit) {
        bestTokenScore = Math.max(bestTokenScore, attHit.score + 5);
        attachmentRanges.push(...attHit.ranges);
      }

      if (bestTokenScore < 0) {
        matchedAll = false;
        break;
      }
      totalScore += bestTokenScore;
    }

    if (matchedAll) {
      results.push({
        messageId: msg.id,
        score: totalScore,
        bodyRanges: mergeRanges(bodyRanges),
        authorRanges: mergeRanges(authorRanges),
        attachmentRanges: mergeRanges(attachmentRanges),
      });
    }
  }
  return results;
}
