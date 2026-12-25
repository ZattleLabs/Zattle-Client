#!/usr/bin/env python3
"""Writes cases for the rules in gates/ and the answers they should get.

The answers are worked out here, with Python's whole numbers of any size and its own SHA-256. No
code is shared with gates/src. 200 cases are recorded mainnet blocks. All addresses are made from
random bytes and belong to nobody. The seed is fixed, so that every run writes the same two files.
"""
import hashlib
import random
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent / "fixtures"
R = random.Random(20261226)
TOP = 2**64 - 1
cases, answers = [], []


def add(case, answer):
    cases.append(case)
    answers.append(answer)


def any64():
    return R.getrandbits(64) >> R.randrange(64)


# Blocks
def meets(number, bits):
    size, mantissa = bits >> 24, bits & 0x7FFFFF
    right = not bits & 0x800000 and 3 <= size <= 32 and number <= mantissa * 256 ** (size - 3)
    add(f"meets,{number:064x},{bits:08x}", "enough" if right else "too little")


def reward(height, fees, recorded=None):
    subsidy = 52_083_333
    right = 3_685_000 <= height < 6_132_390 and fees <= 21_000_000 * 10**8
    burned = fees * 6 // 10
    miner = subsidy - subsidy * 8 // 100 - subsidy * 12 // 100 + fees - burned
    # For a recorded block the chain itself has the answer.
    assert recorded in (None, miner)
    add(f"reward,{height},{fees}", f"reward {miner} {burned}" if right else "refused")


for line in (HERE / "rewards.csv").read_text().split()[1:]:
    height, digest, bits, fees, taken = line.split(",")
    meets(int(digest, 16), int(bits, 16))
    reward(int(height), int(fees), int(taken))
for _ in range(1000):
    bits = R.randrange(36) << 24 | R.getrandbits(24) & R.choice((0x7FFFFF, 0x7FFFFF, 0xFFFFFF))
    target = (bits & 0x7FFFFF) * 256 ** max(0, (bits >> 24) - 3)
    for number in (target - 1, target, target + 1, R.getrandbits(256)):
        meets(min(max(number, 0), 2**256 - 1), bits)
for height in (0, 3_684_999, 3_685_000, 6_132_389, 6_132_390, 2**32 - 1):
    for fees in (0, 1, 9, 10, 21 * 10**14, 21 * 10**14 + 1, TOP):
        reward(height, fees)
for _ in range(500):
    reward(R.randrange(3_685_000, 6_132_390), any64())

# Addresses
B58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
B32 = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"


def to58(data):
    number, text = int.from_bytes(data, "big"), ""
    while number:
        number, digit = divmod(number, 58)
        text = B58[digit] + text
    return "1" * (len(data) - len(data.lstrip(b"\0"))) + text


def from58(text):
    if any(c not in B58 for c in text):
        return None
    number = 0
    for c in text:
        number = number * 58 + B58.index(c)
    data = bytes(len(text) - len(text.lstrip("1"))) + number.to_bytes((number.bit_length() + 7) // 8, "big")
    return data if len(data) <= 40 else None


def times(a, b):
    """Multiplies two numbers below 32 in the field that BIP 173 uses."""
    out = 0
    for bit in range(5):
        if b >> bit & 1:
            out ^= a << bit
    for bit in range(9, 4, -1):
        if out >> bit & 1:
            out ^= 0b101001 << bit - 5
    return out


def remainder(values):
    """The remainder of the code of BIP 173, whose generator is x^6 + 29x^5 + 22x^4 + 20x^3 + 21x^2 + 29x + 18."""
    rest = [0, 0, 0, 0, 0, 1]
    for value in values:
        top, rest = rest[0], rest[1:] + [value]
        rest = [r ^ times(top, g) for r, g in zip(rest, (29, 22, 20, 21, 29, 18))]
    number = 0
    for r in rest:
        number = number << 5 | r
    return number


def spread(name):
    return [ord(c) >> 5 for c in name] + [0] + [ord(c) & 31 for c in name]


def to32(name, values, constant):
    check = remainder(spread(name) + values + [0] * 6) ^ constant
    return name + "1" + "".join(B32[v] for v in values + [check >> 5 * (5 - i) & 31 for i in range(6)])


def holds(name, text, constant):
    data = text[len(name) + 1:]
    return all(c in B32 for c in data) and remainder(spread(name) + [B32.index(c) for c in data]) == constant


PLAIN, M = 1, 0x2BC830A3


def expected(text, checksum):
    size = len(text)
    if text.startswith("zs1"):
        return "sapling" if size == 78 and holds("zs", text, PLAIN) else "unknown"
    if text.startswith("tex1"):
        return "exchange" if size == 42 and holds("tex", text, M) else "unknown"
    if text.startswith("u1") and size > 50:
        return "unified" if size >= 85 and holds("u", text, M) else "unknown"
    if text.startswith("bc1q"):
        return "bitcoin" if size in (42, 62) and holds("bc", text, PLAIN) else "unknown"
    if text.startswith("bc1p"):
        return "bitcoin" if size == 62 and holds("bc", text, M) else "unknown"
    if text.startswith("0x"):
        digits = text[2:]
        right = len(digits) == 40 and all(c in "0123456789abcdefABCDEF" for c in digits) and int(digits, 16)
        return "ethereum" if right else "unknown"
    data = from58(text)
    if data and len(data) == 32:
        return "solana" if any(data[:4]) else "unknown"
    if data and len(data) == 26 and data[:2] in (b"\x1c\xb8", b"\x1c\xbd") and data[-4:] == checksum:
        return "transparent"
    if data and len(data) == 25 and data[0] in (0, 5) and data[-4:] == checksum:
        return "bitcoin"
    return "unknown"


def kind(text):
    data = from58(text)
    checksum = hashlib.sha256(hashlib.sha256(data[:-4]).digest()).digest()[:4] if data else bytes(4)
    add(f"kind,{text},{checksum.hex()}", expected(text, checksum))
    return answers[-1]


def base58(text):
    data = from58(text)
    if data is None:
        return add(f"base58,{text}", "refused")
    total = 0
    for byte in data + bytes(40 - len(data)):
        total = (total * 257 + byte) % 1_000_000_007
    add(f"base58,{text}", f"base58 {len(data)} {total}")


def checked(data):
    return to58(data + hashlib.sha256(hashlib.sha256(data).digest()).digest()[:4])


def fives(count):
    return [R.randrange(32) for _ in range(count)]


# Two addresses that everyone knows: the first Bitcoin block and the example of BIP 173.
assert kind("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa") == "bitcoin"
assert kind("bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq") == "bitcoin"
MAKE = {
    "transparent": lambda: checked(R.choice((b"\x1c\xb8", b"\x1c\xbd")) + R.randbytes(20)),
    "exchange": lambda: to32("tex", fives(32), M),
    "sapling": lambda: to32("zs", fives(69), PLAIN),
    "unified": lambda: to32("u", fives(R.randrange(77, 300)), M),
    "solana": lambda: to58(R.randbytes(32)),
    "bitcoin": lambda: R.choice((
        lambda: checked(R.choice((b"\x00", b"\x05")) + R.randbytes(20)),
        lambda: to32("bc", [0] + fives(R.choice((32, 52))), PLAIN),
        lambda: to32("bc", [1] + fives(52), M)))(),
    "ethereum": lambda: "0x" + "".join(R.choice("0123456789abcdefABCDEF") for _ in range(40)),
}
LETTERS = B58 + "0lIO"
for name, make in MAKE.items():
    for _ in range(150):
        text = make()
        if name != "solana":
            assert kind(text) == name, (name, text)
        else:
            kind(text)
        at = R.randrange(len(text))
        kind(text[:at] + R.choice(LETTERS.replace(text[at], "")) + text[at + 1:])
        kind(text[:at] + text[at + 1:])
for text in ("", "u1", "0x", "1" * 32, "1" * 40, "1" * 41, "z" * 54, "z" * 55, "0x" + "0" * 40, "zs1", "tex1", "bc1q", "bc1p"):
    kind(text)
    base58(text)
for _ in range(1000):
    base58(to58(bytes(R.choice((0, 0, 1, 3))) + R.randbytes(R.randrange(42))))
    base58("".join(R.choice(LETTERS) for _ in range(R.randrange(60))))


# Offers
def deal(asked, amount, out, least, paid, got):
    if asked == 0 or amount != asked or out == 0:
        answer = "amount"
    elif least > out or out - least > out // 100 + 1:
        answer = "least"
    elif paid == 0 or paid - got > paid * 3 // 100:
        answer = "cost"
    else:
        answer = "fair"
    add(f"deal,{asked},{amount},{out},{least},{paid},{got}", answer)


for _ in range(1500):
    asked, out, paid = any64(), any64(), any64()
    least = out - out // 100 + R.randrange(-3, 3)
    got = paid - paid * 3 // 100 + R.randrange(-2, 3)
    deal(asked, asked + R.choice((0,) * 9 + (1,)) if asked < TOP else asked, out,
         min(max(least, 0), TOP), paid, min(max(got, 0), TOP))
    deal(asked, asked, out, any64(), paid, any64())


# Launch terms
def launch(fees, burn, reserve, maker, lock):
    if burn + reserve + maker != 10_000:
        answer = "sum"
    elif burn < 2000:
        answer = "burn"
    elif maker > 2000:
        answer = "maker"
    elif lock < 103_680:
        answer = "lock"
    else:
        r, m = fees * reserve // 10_000, fees * maker // 10_000
        answer = f"accepted {fees - r - m} {r} {m}"
    add(f"launch,{fees},{burn},{reserve},{maker},{lock}", answer)


for _ in range(2000):
    maker = R.choice((R.randrange(2003), R.randrange(1990, 2010)))
    burn = R.choice((R.randrange(1998, 7990), R.randrange(1990, 2010)))
    launch(any64(), burn, 10_000 - burn - maker + R.choice((0,) * 9 + (1,)), maker, 103_680 + R.choice((-1, 0, 0, 0, 1, 10**6)))
for terms in ((TOP, TOP, 2, 0), (0, 10_000, 0, 0), (TOP, 10_000, 0, 0), (TOP, 2000, 6000, 2000), (5, 10_001, 0, 0), (5, 0, TOP, TOP)):
    launch(*terms, 103_680)
for _ in range(500):
    since, lock = R.getrandbits(32) >> R.randrange(32), R.getrandbits(32) >> R.randrange(32)
    now = min(max(since + R.choice((lock, 0)) + R.randrange(-2, 3), 0), 2**32 - 1)
    add(f"locked,{since},{now},{lock}", "locked" if now < since + lock or now < since else "free")

(HERE / "gates.csv").write_text("\n".join(cases) + "\n")
(HERE / "gates.expected").write_text("\n".join(answers) + "\n")
print(len(cases), "cases")
