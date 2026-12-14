import assert from "node:assert/strict";
import { test } from "node:test";
import { onRequestGet, onRequestPost } from "../functions/api/beta-waitlist.js";

const origin = "https://feedback.profiletailors.com";
function post(email, from = origin) {
  return new Request(`${origin}/api/beta-waitlist`, {
    method: "POST",
    headers: {
      origin: from,
      "Content-Type": "application/x-www-form-urlencoded",
      "CF-Connecting-IP": "192.0.2.1",
    },
    body: new URLSearchParams({ email }),
  });
}
function fixture() {
  const values = new Set();
  return {
    values,
    env: {
      BETA_WAITLIST_KEY: "synthetic-only-key",
      BETA_WAITLIST: {
        prepare(sql) {
          return {
            bind(...args) {
              return {
                first: async () => ({ attempts: 1 }),
                run: async () => {
                  if (sql.includes("INSERT INTO beta_waitlist"))
                    values.add(args[0]);
                },
              };
            },
          };
        },
      },
    },
  };
}
test("defaults off without configuration", async () => {
  assert.equal(
    (await onRequestGet({ env: {}, request: new Request(origin) })).status,
    200,
  );
  assert.equal(
    (
      await onRequestGet({
        env: {},
        request: new Request("https://preview.example"),
      })
    ).status,
    404,
  );
  assert.equal(
    (await onRequestPost({ env: {}, request: post("tester@example.test") }))
      .status,
    503,
  );
});
test("rejects foreign origins and invalid addresses", async () => {
  const { env, values } = fixture();
  assert.equal(
    (
      await onRequestPost({
        env,
        request: post("tester@example.test", "https://other.example"),
      })
    ).status,
    403,
  );
  assert.equal(
    (await onRequestPost({ env, request: post("not-an-address") })).status,
    400,
  );
  assert.equal(values.size, 0);
});
test("normalizes addresses and gives duplicate requests the same response", async () => {
  const { env, values } = fixture();
  assert.equal(
    (await onRequestPost({ env, request: post(" Tester@example.test ") }))
      .status,
    204,
  );
  assert.equal(
    (await onRequestPost({ env, request: post("tester@example.test") })).status,
    204,
  );
  assert.deepEqual([...values], ["tester@example.test"]);
});

test("uses the supplied schema and blocks a sixth submission from the same IP", async () => {
  const { DatabaseSync } = await import("node:sqlite");
  const { readFileSync } = await import("node:fs");
  const db = new DatabaseSync(":memory:");
  try {
    db.exec(readFileSync(new URL("./schema.sql", import.meta.url), "utf8"));
    const env = {
      BETA_WAITLIST_KEY: "synthetic-only-key",
      BETA_WAITLIST: {
        prepare(sql) {
          const stmt = db.prepare(sql);
          return {
            first: async () => stmt.get(),
            bind(...args) {
              return {
                first: async () => stmt.get(...args),
                run: async () => stmt.run(...args),
              };
            },
          };
        },
      },
    };
    assert.equal(
      (await onRequestGet({ env, request: new Request(origin) })).status,
      204,
    );
    for (let i = 0; i < 5; i++) {
      assert.equal(
        (await onRequestPost({ env, request: post(`tester${i}@example.test`) }))
          .status,
        204,
      );
    }
    const limited = await onRequestPost({
      env,
      request: post("extra@example.test"),
    });
    assert.equal(limited.status, 429);
    assert.ok(limited.headers.has("Retry-After"));
    assert.equal(
      db.prepare("SELECT count(*) AS total FROM beta_waitlist").get().total,
      5,
    );
  } finally {
    db.close();
  }
});
