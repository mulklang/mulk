const http = require("node:http");
const port = Number(process.env.PORT || 8080);
const payload = '{"message":"Hello, World!"}';

const srv = http.createServer((req, res) => {
  if (req.url === "/json") {
    res.writeHead(200, {
      "Content-Type": "application/json",
      "Content-Length": Buffer.byteLength(payload),
    });
    res.end(payload);
    return;
  }
  res.writeHead(404);
  res.end();
});
srv.keepAliveTimeout = 60000;
srv.listen(port, "127.0.0.1");
