// A shared message board: one list for everyone, no per-user tenant.
//
// All scene files share one namespace (they are concatenated, no modules), so every file-level
// name here starts with `messages`/`MESSAGES_`.
//
// `access: "user"` lets through any guest JWT from auth.config.json and the project-wide `vtk_` key.
// The key has no identity (`getUserIdentity()` is null), so the handlers do not require one.
// Laravel posts with the key; browsers only subscribe, with a guest JWT.

// Every row lives in the same fixed tenant: the board is a single shared list.
const MESSAGES_TENANT = "board";
const MESSAGES_LIMIT = 50;
const MESSAGES_MAX_LENGTH = 500;

defineTable("messages", { text: v.string(), at: v.number() });
index("messages", "by_at", ["at"]);

// The latest 50 messages, oldest first (newest last), like a chat transcript.
query("listMessages", {
  args: {},
  access: "user",
  handler: async (ctx) => {
    const newestFirst = await ctx.db
      .query("messages")
      .withIndex("by_at")
      .order("desc")
      .take(MESSAGES_LIMIT)
      .list();
    return newestFirst.reverse().map((m) => ({ id: m.id, text: m.text, at: m.at }));
  },
});

mutation("postMessage", {
  args: { text: v.string() },
  access: "user",
  handler: async (ctx, args) => {
    const text = args.text.trim();
    // Count code points, like Laravel's max_length, not UTF-16 units.
    const length = [...text].length;
    if (length < 1 || length > MESSAGES_MAX_LENGTH) {
      throw new Error(`text must be 1 to ${MESSAGES_MAX_LENGTH} characters`);
    }
    const id = ctx.newId();
    await ctx.db.insert("messages", { id, tenantId: MESSAGES_TENANT, text, at: ctx.now() });
    return { id };
  },
});
