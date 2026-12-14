const SITE = "https://feedback.profiletailors.com";
const MAX_BODY = 1024;
const emailPattern = /^[^\s@<>]+@[^\s@<>.]+(?:\.[^\s@<>.]+)+$/u;

function response(status, extra = {}) {
  return new Response(null, {
    status,
    headers: { "Cache-Control": "no-store", ...extra },
  });
}

async function body(request) {
  const reader = request.body?.getReader();
  if (!reader) return null;
  try {
    let count = 0;
    const decoder = new TextDecoder();
    let result = "";
    while (true) {
      const { done, value } = await reader.read();
      if (done) return result + decoder.decode();
      count += value.byteLength;
      if (count > MAX_BODY) {
        await reader.cancel();
        return null;
      }
      result += decoder.decode(value, { stream: true });
    }
  } finally {
    reader.releaseLock();
  }
}

async function clientKey(secret, bucket, ip) {
  const encoder = new TextEncoder();
  const key = await crypto.subtle.importKey(
    "raw",
    encoder.encode(secret),
    { name: "HMAC", hash: "SHA-256" },
    false,
    ["sign"],
  );
  const digest = await crypto.subtle.sign(
    "HMAC",
    key,
    encoder.encode(`${bucket}:${ip}`),
  );
  return Array.from(new Uint8Array(digest), (byte) =>
    byte.toString(16).padStart(2, "0"),
  ).join("");
}

export async function onRequestGet({ env, request }) {
  if (new URL(request.url).origin !== SITE) return response(404);
  // A deliberately disabled form is not a failed browser request.
  if (!env.BETA_WAITLIST || !env.BETA_WAITLIST_KEY) return response(200);
  try {
    await env.BETA_WAITLIST.prepare(
      "SELECT email FROM beta_waitlist WHERE 1 = 0",
    ).first();
    await env.BETA_WAITLIST.prepare(
      "SELECT bucket FROM beta_waitlist_rate WHERE 1 = 0",
    ).first();
    return response(204);
  } catch {
    return response(503);
  }
}

export async function onRequestPost({ env, request }) {
  if (!env.BETA_WAITLIST || !env.BETA_WAITLIST_KEY) return response(503);
  if (
    new URL(request.url).origin !== SITE ||
    request.headers.get("Origin") !== SITE
  )
    return response(403);
  const ip = request.headers.get("CF-Connecting-IP");
  if (!ip) return response(403);
  if (
    request.headers.get("Content-Type")?.split(";")[0] !==
    "application/x-www-form-urlencoded"
  )
    return response(415);

  try {
    const raw = await body(request);
    if (raw === null) return response(413);
    const email = new URLSearchParams(raw).get("email")?.trim().toLowerCase();
    if (!email || email.length > 254 || !emailPattern.test(email))
      return response(400);
    const now = Math.floor(Date.now() / 1000);
    const bucket = Math.floor(now / 900);
    const key = await clientKey(env.BETA_WAITLIST_KEY, bucket, ip);
    await env.BETA_WAITLIST.prepare(
      "DELETE FROM beta_waitlist_rate WHERE bucket < ?",
    )
      .bind(bucket)
      .run();
    const rate = await env.BETA_WAITLIST.prepare(
      "INSERT INTO beta_waitlist_rate (bucket, client_key, attempts) VALUES (?, ?, 1) ON CONFLICT (bucket, client_key) DO UPDATE SET attempts = attempts + 1 RETURNING attempts",
    )
      .bind(bucket, key)
      .first();
    if (!rate || rate.attempts > 5)
      return response(429, { "Retry-After": String(900 - (now % 900)) });
    await env.BETA_WAITLIST.prepare(
      "INSERT INTO beta_waitlist (email, requested_at) VALUES (?, ?) ON CONFLICT (email) DO NOTHING",
    )
      .bind(email, now)
      .run();
    return response(204);
  } catch {
    return response(503);
  }
}
