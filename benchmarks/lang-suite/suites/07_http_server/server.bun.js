const port = Number(process.env.PORT || 8080);
const payload = JSON.stringify({ message: "Hello, World!" });

Bun.serve({
  hostname: "127.0.0.1",
  port,
  fetch(req) {
    const url = new URL(req.url);
    if (url.pathname === "/json") {
      return new Response(payload, {
        headers: { "Content-Type": "application/json" },
      });
    }
    return new Response("Not Found", { status: 404 });
  },
});
