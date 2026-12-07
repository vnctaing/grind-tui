#!/usr/bin/env python3
"""Generate data/index.json, every LeetCode problem by number, embedded in the grind binary.

Run by hand with `python3 -I scripts/gen_index.py`. Needs network access to leetcode.com.
"""

import json
import os
import sys
import time
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
OUT_PATH = os.path.join(HERE, "..", "data", "index.json")
GRAPHQL_URL = "https://leetcode.com/graphql"
PAGE = 100
QUERY = (
    "query q($skip:Int,$limit:Int){problemsetQuestionList:questionList(categorySlug:\"\","
    "limit:$limit,skip:$skip,filters:{}){total:totalNum questions:data{"
    "frontendQuestionId:questionFrontendId title titleSlug difficulty paidOnly:isPaidOnly}}}"
)
DIFFICULTY = {"Easy": "E", "Medium": "M", "Hard": "H"}


def fetch_page(skip):
    body = json.dumps({"query": QUERY, "variables": {"skip": skip, "limit": PAGE}}).encode()
    request = urllib.request.Request(
        GRAPHQL_URL,
        data=body,
        headers={
            "Content-Type": "application/json",
            "Referer": "https://leetcode.com/problemset/",
            "User-Agent": "Mozilla/5.0",
        },
    )
    with urllib.request.urlopen(request, timeout=30) as response:
        return json.load(response)["data"]["problemsetQuestionList"]


def main():
    questions = []
    total = None
    skip = 0
    while total is None or skip < total:
        page = fetch_page(skip)
        total = page["total"]
        questions.extend(page["questions"])
        skip += PAGE
        print(f"fetched {len(questions)}/{total}", file=sys.stderr)
        time.sleep(0.5)

    rows = {}
    skipped = []
    for q in questions:
        number = q["frontendQuestionId"]
        if not number.isdigit():
            skipped.append(number)
            continue
        rows[int(number)] = [int(number), q["titleSlug"], q["title"], DIFFICULTY[q["difficulty"]], int(q["paidOnly"])]

    ordered = [rows[n] for n in sorted(rows)]
    with open(OUT_PATH, "w") as out:
        out.write("[\n")
        out.write(",\n".join(json.dumps(row, ensure_ascii=False, separators=(",", ":")) for row in ordered))
        out.write("\n]\n")
    print(f"total {total}, kept {len(ordered)}, skipped {len(skipped)} non-numeric: {' '.join(skipped)}")
    print(f"wrote {os.path.normpath(OUT_PATH)} ({os.path.getsize(OUT_PATH)} bytes)")


if __name__ == "__main__":
    main()
