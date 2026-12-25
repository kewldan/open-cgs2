import { describe, expect, it } from "bun:test";

import { normalise } from "@/lib/docs";
import { redact, repoint, type Secret, secretPaths, secretState } from "@/lib/secrets";
import * as sync from "@/lib/sync";

const req = (headers: Record<string, Secret>) => ({ url: "https://example.com", headers, every: 60 });

describe("secrets", () => {
  it("knows its three states", () => {
    expect([secretState(""), secretState({ $secret: "/token" }), secretState("x")]).toEqual([
      "unset",
      "stored",
      "typed",
    ]);
  });

  it("finds them in every document", () => {
    expect(secretPaths("fetch", { a: req({ Authorization: "" }) })).toEqual([["a", "headers", "Authorization"]]);
    expect(secretPaths("config", { mqtt: null })).toEqual([]);
    expect(secretPaths("sound", {})).toEqual([]);
  });

  it("never keeps a sent secret in the clear", () => {
    expect(redact("fetch", { a: req({ "X/Y": "s3cret", Z: "" }) })).toEqual({
      a: req({ "X/Y": { $secret: "/a/headers/X~1Y" }, Z: "" }),
    });
    const start = sync.receive("github", { doc: null, draft: null }, { rev: 1, synced: true, error: null, value: {} });
    let s = sync.edit("github", start, { ...start.doc!.value, token: "ghp_x" });
    s = sync.stored("github", sync.sending(s), s.draft!.value, 2);
    expect(JSON.stringify(s)).not.toContain("ghp_x");
    expect(s.doc?.value.token).toEqual({ $secret: "/token" });
  });

  it("follows a secret to its new name", () => {
    const sent = { b: req({ H: { $secret: "/a/headers/H" } }) };
    expect(repoint("fetch", sent, sent)).toEqual({ b: req({ H: { $secret: "/b/headers/H" } }) });
  });

  it("renames, saves and goes on editing without losing the secret", () => {
    const start = sync.receive(
      "fetch",
      { doc: null, draft: null },
      { rev: 1, synced: true, error: null, value: { a: req({ H: { $secret: "/a/headers/H" } }) } },
    );
    let s = sync.edit("fetch", start, normalise("fetch", { b: start.doc!.value.a }));
    const sent = s.draft!.value;
    s = sync.sending(s);
    s = sync.edit("fetch", s, { b: { ...sent.b!, every: 90 } });
    s = sync.stored("fetch", s, sent, 2);
    expect(s.draft?.value).toEqual({ b: { ...req({ H: { $secret: "/b/headers/H" } }), every: 90 } });
  });
});
