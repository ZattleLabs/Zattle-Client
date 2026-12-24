#!/usr/bin/env python3
"""Writes cases for the heartbeat rules and the answers they should get.

The answers are worked out here, with Python's whole numbers of any size. No code is shared with
heartbeat/src/rule.rt. The seed is fixed, so that every run writes the same two files.
"""
import random
from pathlib import Path

R = random.Random(20261225)
TOP = 2**64 - 1
MOST = TOP // 3
cases, answers = [], []


def any64():
    return R.getrandbits(64) >> R.randrange(64)


def beat(before, left, burned, height, last):
    cases.append(f"beat,{before},{left},{burned},{height},{last}")
    if height <= before:
        answers.append("repeated")
    elif height > before + 1:
        answers.append("skipped")
    else:
        amount = left * (last + 1) // 1_000_000
        answers.append(f"burned {height} {left - amount} {burned + amount}")
        return left - amount, burned + amount


def split(fees):
    cases.append(f"split,{fees}")
    answers.append(f"split {fees // 2} {fees - fees // 2}")


def share(pot, held, total):
    cases.append(f"share,{pot},{held},{total}")
    right = 0 < total <= MOST and held <= total
    answers.append(f"share {pot * held // total}" if right else "refused")


# Every last byte, with vaults at the limits.
for last in range(256):
    for left in (0, 1, 999_999, 1_000_000, TOP):
        beat(100, left, 0, 101, last)
# One vault over 1,000 blocks in a row.
left, burned = 10**15, 0
for height in range(3_712_001, 3_713_001):
    left, burned = beat(height - 1, left, burned, height, R.randrange(256))
# Blocks that come again, are missing or lie at the end of 32 bits.
for before, height in ((100, 100), (100, 0), (100, 102), (0, 2**32 - 1), (2**32 - 1, 2**32 - 1), (2**32 - 2, 2**32 - 1)):
    beat(before, 5_000_000, 7, height, 9)
for _ in range(1000):
    left = any64()
    before = R.randrange(2**32 - 4)
    beat(before, left, R.randrange(TOP - left + 1), max(0, before + R.choice((-1, 0, 1, 1, 1, 2, 3))), R.randrange(256))
for fees in (0, 1, 2, 3, TOP):
    split(fees)
for _ in range(500):
    split(any64())
for case in ((TOP, MOST, MOST), (TOP, 1, MOST), (5, 0, 0), (5, 2, 1), (5, 1, MOST + 1), (0, 1, 1)):
    share(*case)
for _ in range(2000):
    total = any64() % MOST + 1
    share(any64(), any64() % (total + 1), total)

here = Path(__file__).resolve().parent.parent / "fixtures"
(here / "heartbeat.csv").write_text("\n".join(cases) + "\n")
(here / "heartbeat.expected").write_text("\n".join(answers) + "\n")
print(len(cases), "cases")
