const argv = typeof Bun !== "undefined" ? Bun.argv : process.argv;
const a1 = argv[2] || "";
const a2 = parseInt(argv[3] || "0", 10) || 0;
const v = a2 + a1.length + (argv.length - 1);
console.log(`BENCH sum=${v}`);
