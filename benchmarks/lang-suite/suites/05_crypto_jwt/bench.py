import base64
import hashlib
import hmac
import time

hdr = b'{"alg":"HS256","typ":"JWT"}'
pay = b'{"sub":"u1","role":"admin","exp":4102444800}'
key = b"bench-hmac-secret-key-2026"
iters = 400000
t0 = time.perf_counter_ns()
acc = 0

for _ in range(iters):
    signing = base64.urlsafe_b64encode(hdr).rstrip(b"=") + b"." + base64.urlsafe_b64encode(pay).rstrip(b"=")
    mac = hmac.new(key, signing, hashlib.sha256).digest()
    tok = signing + b"." + base64.urlsafe_b64encode(mac).rstrip(b"=")
    idx = tok.rfind(b".")
    exp = hmac.new(key, tok[:idx], hashlib.sha256).digest()
    sig_b = tok[idx + 1:] + b"=" * ((4 - len(tok[idx + 1:]) % 4) % 4)
    got = base64.urlsafe_b64decode(sig_b)
    dig = hashlib.sha256(tok).digest()
    if hmac.compare_digest(exp, got) and len(dig) == 32:
        acc += 1

dt = time.perf_counter_ns() - t0
ops = (iters * 1e9) / max(dt, 1)
print(f"BENCH ns={dt} val={ops:.1f} unit=ops/s sum={acc}")
