const SITE = "https://feedback.profiletailors.com";
const MAX_AGE = 90 * 86400;
const encoder = new TextEncoder();
const decoder = new TextDecoder();

function response(status, data = undefined) {
  return new Response(data === undefined ? null : JSON.stringify(data), {
    status,
    headers: {
      "Cache-Control": "no-store",
      "Content-Type": "application/json",
      "X-Content-Type-Options": "nosniff",
    },
  });
}

async function authorized(request, secret) {
  const match = /^Bearer ([!-~]{32,128})$/.exec(
    request.headers.get("Authorization") ?? "",
  );
  if (!match || !secret || !/^[!-~]{32,128}$/.test(secret)) return false;
  const [presented, expected] = await Promise.all(
    [match[1], secret].map(
      async (value) =>
        new Uint8Array(
          await crypto.subtle.digest("SHA-256", encoder.encode(value)),
        ),
    ),
  );
  // Compare fixed-length digests without exiting on a matching prefix.
  let mismatch = 0;
  for (let i = 0; i < expected.length; i++)
    mismatch |= presented[i] ^ expected[i];
  return mismatch === 0;
}

async function readInput(request) {
  if (
    request.headers.get("Content-Type")?.split(";")[0] !== "application/json" ||
    !request.body
  )
    return null;
  const reader = request.body.getReader();
  const buffer = new Uint8Array(1024);
  let length = 0;
  try {
    while (true) {
      const { done, value } = await reader.read();
      if (done) return JSON.parse(decoder.decode(buffer.subarray(0, length)));
      if (length + value.length > buffer.length) {
        await reader.cancel();
        return null;
      }
      buffer.set(value, length);
      length += value.length;
    }
  } catch {
    return null;
  } finally {
    reader.releaseLock();
  }
}

async function list(db, threshold, query, state) {
  const counts = await db
    .prepare(`
    SELECT
      COUNT(CASE WHEN decision.state IS NULL THEN 1 END) AS pending,
      COUNT(CASE WHEN decision.state = 'inviting' THEN 1 END) AS inviting,
      COUNT(CASE WHEN decision.state = 'queued' THEN 1 END) AS queued,
      COUNT(CASE WHEN decision.state = 'discarded' THEN 1 END) AS discarded
    FROM beta_waitlist entry
    LEFT JOIN beta_waitlist_decisions decision USING (email)
    WHERE entry.requested_at >= ?
  `)
    .bind(threshold)
    .first();
  const { results: rows } = await db
    .prepare(`
    SELECT entry.email, entry.requested_at AS requestedAt,
      COALESCE(decision.state, 'pending') AS state, decision.workspace AS workspace
    FROM beta_waitlist entry
    LEFT JOIN beta_waitlist_decisions decision USING (email)
    WHERE entry.requested_at >= ? AND instr(entry.email, ?) > 0
      AND (? IS NULL OR COALESCE(decision.state, 'pending') = ?)
    ORDER BY CASE COALESCE(decision.state, 'pending')
      WHEN 'inviting' THEN 0 WHEN 'pending' THEN 1 ELSE 2 END,
      entry.requested_at, entry.email
    LIMIT 101
  `)
    .bind(threshold, query, state, state)
    .all();
  return response(200, {
    counts,
    rows: rows.slice(0, 100),
    truncated: rows.length > 100,
  });
}

async function decide(
  db,
  threshold,
  { action, email, workspace, requestedAt },
) {
  if (typeof email !== "string" || !email || email.length > 254)
    return response(400);
  if (
    action !== "discard" &&
    (typeof workspace !== "string" ||
      !/^[1-9]\d{0,19}$/.test(workspace) ||
      !Number.isSafeInteger(requestedAt))
  )
    return response(400);

  // The predicate and mutation are one SQLite operation; repeated claims only
  // recover an unfinished request for the original destination.
  let row;
  if (action === "claim" || action === "discard") {
    const state = action === "claim" ? "inviting" : "discarded";
    row = await db
      .prepare(`
      INSERT INTO beta_waitlist_decisions (email, state, workspace)
      SELECT email, ?, ? FROM beta_waitlist
      WHERE email = ? AND requested_at >= ? AND (? IS NULL OR requested_at = ?)
      ON CONFLICT (email) DO UPDATE SET state = excluded.state
      WHERE beta_waitlist_decisions.state = excluded.state
        AND beta_waitlist_decisions.workspace IS excluded.workspace
      RETURNING state
    `)
      .bind(
        state,
        action === "claim" ? workspace : null,
        email,
        threshold,
        action === "claim" ? requestedAt : null,
        action === "claim" ? requestedAt : null,
      )
      .first();
  } else {
    row = await db
      .prepare(`
      UPDATE beta_waitlist_decisions SET state = 'queued'
      WHERE email = ? AND workspace = ? AND state IN ('inviting', 'queued')
        AND EXISTS (SELECT 1 FROM beta_waitlist WHERE email = ? AND requested_at >= ? AND requested_at = ?)
      RETURNING state
    `)
      .bind(email, workspace, email, threshold, requestedAt)
      .first();
  }
  return response(row ? 204 : 409);
}

export async function onRequestPost({ env, request }) {
  if (
    new URL(request.url).origin !== SITE ||
    !(await authorized(request, env.BETA_WAITLIST_ADMIN_TOKEN))
  )
    return response(404);
  if (!env.BETA_WAITLIST) return response(503);
  const input = await readInput(request);
  if (!input || typeof input !== "object") return response(400);
  const threshold = Math.floor(Date.now() / 1000) - MAX_AGE;
  try {
    switch (input.action) {
      case "list": {
        const query = input.query ?? "";
        const state = input.state ?? null;
        if (
          state !== null &&
          !["pending", "inviting", "queued", "discarded"].includes(state)
        )
          return response(400);
        if (typeof query !== "string" || query.length > 254)
          return response(400);
        return await list(
          env.BETA_WAITLIST,
          threshold,
          query.trim().toLowerCase(),
          state,
        );
      }
      case "claim":
      case "complete":
      case "discard":
        return await decide(env.BETA_WAITLIST, threshold, input);
      default:
        return response(400);
    }
  } catch {
    return response(503);
  }
}
