import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { DatabaseSync } from "node:sqlite";
import { test } from "node:test";
import { onRequestPost } from "../functions/api/beta-waitlist-admin.js";

const token = "x".repeat(48);
const landing = "https://feedback.profiletailors.com";
const address = "candidate@example.test";
const other = "second@example.test";

async function setup(t) {
  const db = new DatabaseSync(":memory:");
  t.after(() => db.close());
  db.exec(await readFile(new URL("./schema.sql", import.meta.url), "utf8"));
  const insert = db.prepare("INSERT INTO beta_waitlist VALUES (?, ?)");
  const now = Math.floor(Date.now() / 1000);
  insert.run(address, now - 60);
  insert.run(other, now - 10);
  insert.run("old@example.test", now - 91 * 86400);
  const binding = {
    prepare(sql) {
      const statement = db.prepare(sql);
      return {
        bind(...args) {
          return {
            async first() {
              return statement.get(...args) ?? null;
            },
            async all() {
              return { results: statement.all(...args) };
            },
          };
        },
      };
    },
  };
  return async (payload, bearer = token, origin = landing) =>
    onRequestPost({
      env: { BETA_WAITLIST: binding, BETA_WAITLIST_ADMIN_TOKEN: token },
      request: new Request(`${origin}/api/beta-waitlist-admin`, {
        method: "POST",
        headers: {
          Authorization: `Bearer ${bearer}`,
          "Content-Type": "application/json",
        },
        body: JSON.stringify(payload),
      }),
    });
}

test("only the production server capability may read the inbox, with no caching", async (t) => {
  const call = await setup(t);
  for (const response of [
    await call({ action: "list" }, "wrong"),
    await call({ action: "list" }, token, "https://preview.example.test"),
  ]) {
    assert.equal(response.status, 404);
    assert.equal(await response.text(), "");
  }
  const response = await call({ action: "list" });
  assert.equal(response.headers.get("Cache-Control"), "no-store");
  assert.deepEqual(
    (await response.json()).rows.map((row) => row.email),
    [address, other],
  );
});

test("invitations must be reserved for exactly one workspace before being marked queued", async (t) => {
  const call = await setup(t);
  const listed = await (await call({ action: "list" })).json();
  const { requestedAt } = listed.rows.find((row) => row.email === address);
  const action = (action, workspace = "7", timestamp = requestedAt) =>
    call({ action, email: address, workspace, requestedAt: timestamp });
  assert.equal((await action("claim", "7", requestedAt + 1)).status, 409);
  assert.equal((await action("complete")).status, 409);
  assert.equal((await action("claim")).status, 204);
  assert.equal((await action("claim")).status, 204);
  assert.equal((await action("claim", "8")).status, 409);
  assert.equal((await action("discard")).status, 409);
  assert.equal((await action("complete", "8")).status, 409);
  assert.equal((await action("complete", "7", requestedAt + 1)).status, 409);
  assert.equal((await action("complete")).status, 204);
  assert.equal((await action("complete")).status, 204);
  assert.equal((await action("claim")).status, 409);
  const result = await (await call({ action: "list" })).json();
  assert.equal(result.counts.queued, 1);
  assert.equal(result.counts.pending, 1);
});

test("discard does not send an invitation and cannot target an unknown request", async (t) => {
  const call = await setup(t);
  assert.equal(
    (await call({ action: "discard", email: "unknown@example.test" })).status,
    409,
  );
  const listed = await (await call({ action: "list", query: "second" })).json();
  const { requestedAt } = listed.rows[0];
  assert.equal((await call({ action: "discard", email: other })).status, 204);
  assert.equal(
    (await call({ action: "claim", email: other, workspace: "7", requestedAt }))
      .status,
    409,
  );
  const found = await (await call({ action: "list", query: "second" })).json();
  assert.deepEqual(
    found.rows.map((row) => row.state),
    ["discarded"],
  );
  assert.equal(found.counts.discarded, 1);
  assert.equal(found.counts.pending, 1);
});
