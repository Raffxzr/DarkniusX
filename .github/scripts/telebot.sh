#!/usr/bin/env bash
set -euo pipefail

# Telegram notification helper for DarkniusX CI builds, releases, and announcements.
#
# Required env:
#   BOT_TOKEN   - Telegram bot token from @BotFather
#   CHAT_ID     - Target chat ID or @channelusername
#
# Optional env:
#   NOTIFY_TYPE    - "ci" (default), "release", or "info"
#   RELEASE_STYLE  - "banner" (formatted photo card for @ZrPrjkt) or default
#   RELEASE_DATE   - Optional DD-MM-YYYY date string (defaults to current UTC+7 date)
#   TITLE          - Message header (default: "DarkniusX")
#   VERSION        - Build number / version tag
#   BUILD_VERSION  - Semantic version from `version` file
#   BUILD_TYPE     - Build type from `version_type` file
#   BRANCH_NAME    - Git branch name
#   EVENT_NAME     - GitHub event name (push, workflow_dispatch, etc.)
#   ACTOR          - GitHub actor / author triggering the build
#   BEFORE_SHA     - Push base SHA (github.event.before)
#   AFTER_SHA      - Head commit SHA (github.sha)
#   SHORT_SHA      - Short commit hash
#   COMMIT_MESSAGE - Commit message or release/announcement body
#   COMMIT_URL     - Link to commit
#   COMPARE_URL    - Link to GitHub compare range for multi-commit pushes
#   RUN_URL        - Link to workflow run
#   RELEASE_URL    - Link to GitHub release page
#   DOWNLOAD_URL   - Direct download link for release asset
#   FILE_PATH      - Path to document to upload (or pass as first arg $1)
#   THUMB_PATH     - Path to thumbnail/banner image (default: $GITHUB_WORKSPACE/logo.jpg)
#   MAX_BYTES      - Telegram Bot API upload limit (default: 52428800 = 50 MB)
#   DRY_RUN        - If set to "1", print formatted caption and exit without sending

DRY_RUN="${DRY_RUN:-0}"

if [ "$DRY_RUN" != "1" ] && { [ -z "${BOT_TOKEN:-}" ] || [ -z "${CHAT_ID:-}" ]; }; then
  echo "Telegram secrets (BOT_TOKEN / CHAT_ID) not configured; skipping notification."
  exit 0
fi

FILE="${1:-${FILE_PATH:-}}"
NOTIFY_TYPE="${NOTIFY_TYPE:-ci}"
TITLE="${TITLE:-DarkniusX}"
WORKSPACE="${GITHUB_WORKSPACE:-$(pwd)}"
THUMB="${THUMB_PATH:-$WORKSPACE/logo.jpg}"
MAX_BYTES="${MAX_BYTES:-52428800}"

CI_COMMITS_RAW=""
CI_DIFFSTAT=""
CI_COMMIT_COUNT="0"
CI_RANGE_VALID="0"

# Collect rich commit history and accurate links for CI builds
if [ "$NOTIFY_TYPE" = "ci" ] && git rev-parse --git-dir >/dev/null 2>&1; then
  AFTER_SHA="${AFTER_SHA:-$(git rev-parse HEAD)}"
  if [ -z "${SHORT_SHA:-}" ]; then
    SHORT_SHA="$(git rev-parse --short "$AFTER_SHA")"
  fi
  if [ -z "${VERSION:-}" ]; then
    VERSION="$(git rev-list --count "$AFTER_SHA")"
  fi

  REPO_BASE=""
  if [ -n "${GITHUB_SERVER_URL:-}" ] && [ -n "${GITHUB_REPOSITORY:-}" ]; then
    REPO_BASE="${GITHUB_SERVER_URL}/${GITHUB_REPOSITORY}"
  else
    REMOTE_URL="$(git config --get remote.origin.url 2>/dev/null || true)"
    if [[ "$REMOTE_URL" =~ github\.com[:/]([^/]+/[^/.]+)(\.git)?$ ]]; then
      REPO_BASE="https://github.com/${BASH_REMATCH[1]}"
    fi
  fi

  if [ -n "$REPO_BASE" ]; then
    COMMIT_URL="${REPO_BASE}/commit/${AFTER_SHA}"
  fi
  if [ -z "${RUN_URL:-}" ] && [ -n "$REPO_BASE" ] && [ -n "${GITHUB_RUN_ID:-}" ]; then
    RUN_URL="${REPO_BASE}/actions/runs/${GITHUB_RUN_ID}"
  fi

  ZERO_SHA="0000000000000000000000000000000000000000"
  BEFORE_CANDIDATE="${BEFORE_SHA:-}"
  if [ -n "$BEFORE_CANDIDATE" ] && [ "$BEFORE_CANDIDATE" != "$ZERO_SHA" ] && [ "$BEFORE_CANDIDATE" != "$AFTER_SHA" ] && git cat-file -e "${BEFORE_CANDIDATE}^{commit}" 2>/dev/null; then
    RANGE_SPEC="${BEFORE_CANDIDATE}..${AFTER_SHA}"
    CI_COMMITS_RAW="$(git log --no-merges --pretty=format:'%h%x1f%s' "$RANGE_SPEC" 2>/dev/null || true)"
    if [ -n "$CI_COMMITS_RAW" ]; then
      CI_COMMIT_COUNT="$(printf '%s\n' "$CI_COMMITS_RAW" | wc -l | tr -d ' ')"
      CI_DIFFSTAT="$(git diff --shortstat "$BEFORE_CANDIDATE" "$AFTER_SHA" 2>/dev/null | sed 's/^ *//' || true)"
      CI_RANGE_VALID="1"
      if [ "$CI_COMMIT_COUNT" -gt 1 ] && [ -z "${COMPARE_URL:-}" ] && [ -n "$REPO_BASE" ]; then
        BEFORE_SHORT="$(git rev-parse --short "$BEFORE_CANDIDATE")"
        COMPARE_URL="${REPO_BASE}/compare/${BEFORE_SHORT}...${SHORT_SHA}"
      fi
    fi
  fi

  if [ -z "$CI_COMMITS_RAW" ]; then
    CI_COMMITS_RAW="$(git log -1 --pretty=format:'%h%x1f%s' "$AFTER_SHA" 2>/dev/null || true)"
    CI_COMMIT_COUNT="1"
    CI_DIFFSTAT="$(git show --shortstat --format='' "$AFTER_SHA" 2>/dev/null | sed '/^$/d; s/^ *//' | tail -n 1 || true)"
    COMPARE_URL=""
  fi

  if [ -z "${COMMIT_MESSAGE:-}" ]; then
    COMMIT_MESSAGE="$(git log -1 --pretty=%B "$AFTER_SHA" 2>/dev/null || true)"
  fi
fi

# Build Telegram HTML message safely and enforce caption/text visible length limits.
CAPTION="$(
  NOTIFY_TYPE="$NOTIFY_TYPE" \
  RELEASE_STYLE="${RELEASE_STYLE:-}" \
  RELEASE_DATE="${RELEASE_DATE:-}" \
  TITLE="$TITLE" \
  VERSION="${VERSION:-}" \
  BUILD_VERSION="${BUILD_VERSION:-}" \
  BUILD_TYPE="${BUILD_TYPE:-}" \
  BRANCH_NAME="${BRANCH_NAME:-}" \
  EVENT_NAME="${EVENT_NAME:-}" \
  ACTOR="${ACTOR:-}" \
  SHORT_SHA="${SHORT_SHA:-}" \
  COMMIT_MESSAGE="${COMMIT_MESSAGE:-}" \
  CI_COMMITS_RAW="${CI_COMMITS_RAW:-}" \
  CI_DIFFSTAT="${CI_DIFFSTAT:-}" \
  CI_COMMIT_COUNT="${CI_COMMIT_COUNT:-0}" \
  CI_RANGE_VALID="${CI_RANGE_VALID:-0}" \
  COMMIT_URL="${COMMIT_URL:-}" \
  COMPARE_URL="${COMPARE_URL:-}" \
  RUN_URL="${RUN_URL:-}" \
  RELEASE_URL="${RELEASE_URL:-}" \
  DOWNLOAD_URL="${DOWNLOAD_URL:-}" \
  HAS_FILE="$([ -n "$FILE" ] && [ -f "$FILE" ] && echo "1" || echo "0")" \
  python3 - <<'EOF'
import datetime
import html
import os
import re

def esc(s):
    return html.escape(s or "", quote=True)

def visible_len(markup):
    return len(html.unescape(re.sub(r"<[^>]+>", "", markup)))

def compact_diffstat(raw):
    if not raw:
        return ""
    m_files = re.search(r"(\d+)\s+files?\s+changed", raw)
    m_ins = re.search(r"(\d+)\s+insertions?\(\+\)", raw)
    m_del = re.search(r"(\d+)\s+deletions?\(-\)", raw)
    if not m_files:
        return raw.strip()
    parts = [f"{m_files.group(1)} files"]
    if m_ins:
        parts.append(f"+{m_ins.group(1)}")
    if m_del:
        parts.append(f"-{m_del.group(1)}")
    return " ".join(parts)

notify_type = os.environ.get("NOTIFY_TYPE", "ci").strip().lower()
release_style = os.environ.get("RELEASE_STYLE", "").strip().lower()
release_date = os.environ.get("RELEASE_DATE", "").strip()
title = esc(os.environ.get("TITLE", "DarkniusX"))
version = os.environ.get("VERSION", "").strip()
build_version = os.environ.get("BUILD_VERSION", "").strip()
build_type = os.environ.get("BUILD_TYPE", "").strip()
branch = os.environ.get("BRANCH_NAME", "").strip()
actor = os.environ.get("ACTOR", "").strip()
short_sha = os.environ.get("SHORT_SHA", "").strip()
body = os.environ.get("COMMIT_MESSAGE", "").strip()
commits_raw = os.environ.get("CI_COMMITS_RAW", "").strip()
diffstat = compact_diffstat(os.environ.get("CI_DIFFSTAT", "").strip())
commit_count = int(os.environ.get("CI_COMMIT_COUNT", "0") or "0")
range_valid = os.environ.get("CI_RANGE_VALID", "0") == "1"
commit_url = os.environ.get("COMMIT_URL", "").strip()
compare_url = os.environ.get("COMPARE_URL", "").strip()
run_url = os.environ.get("RUN_URL", "").strip()
release_url = os.environ.get("RELEASE_URL", "").strip()
download_url = os.environ.get("DOWNLOAD_URL", "").strip()
has_file = os.environ.get("HAS_FILE", "0") == "1"

if notify_type == "release" and release_style == "banner":
    if not release_date:
        wib = datetime.timezone(datetime.timedelta(hours=7))
        release_date = datetime.datetime.now(wib).strftime("%d-%m-%Y")
    ver_label = version or (f"v{build_version}" if build_version else "latest")
    banner_title = f"DarkniusX - {esc(build_type)}" if build_type else "DarkniusX"
    dl_link = release_url or download_url or "https://github.com/Raffxzr/DarkniusX/releases/latest"
    lines = [
        f"<b>{banner_title}</b>",
        f"Version : <code>{esc(ver_label)}</code>",
        "Target : Android 10+ (Root)",
        f"Release : {esc(release_date)}",
        'Developer : <a href="https://t.me/Faranzz04">@Faranzz04</a>',
        "",
        f'📦 <a href="{esc(dl_link)}">Download</a>',
        '📝 <a href="https://github.com/Raffxzr/DarkniusX/blob/main/changelog.md">Changelogs</a>',
        '💡 <a href="https://github.com/Raffxzr/DarkniusX#credits--license">Credits</a>',
        '✨ <a href="https://t.me/ZrPrjkt">Channel</a> | <a href="https://t.me/Faranzz04">Support &amp; Report Bug</a>',
        '🌐 <a href="https://github.com/Raffxzr">GitHub</a> | <a href="https://github.com/Raffxzr/DarkniusX">Source Code</a>',
        "",
        '⭐ Support development by giving a <a href="https://github.com/Raffxzr/DarkniusX">Star on GitHub</a>!',
        "",
        "<b>Notes :</b>",
        "• Supports KernelSU Next, KernelSU, Magisk, and APatch",
        "• Disable AZenith before flashing",
        "• DWYOR",
    ]
    print("\n".join(lines))
    raise SystemExit(0)

# Telegram enforces 1024 visible chars for media captions and 4096 for plain text
max_visible = 980 if has_file else 3800

header_lines = [f"<b>{title}</b>"]
meta_parts = []
if notify_type == "ci":
    if version:
        meta_parts.append(f"#ci_{esc(version)}")
    if build_version:
        meta_parts.append(f"<code>v{esc(build_version)}</code>")
    if build_type:
        meta_parts.append(f"<code>{esc(build_type)}</code>")
    if short_sha:
        meta_parts.append(f"<code>{esc(short_sha)}</code>")
elif notify_type == "release":
    meta_parts.append("#release")
    if version:
        meta_parts.append(f"<code>{esc(version)}</code>")
    if build_type:
        meta_parts.append(f"<code>{esc(build_type)}</code>")
else:
    meta_parts.append("#info")

if meta_parts:
    header_lines.append(" | ".join(meta_parts))

if notify_type == "ci":
    sub_meta = []
    if branch:
        sub_meta.append(f"Branch: <code>{esc(branch)}</code>")
    if actor:
        sub_meta.append(f"By: <code>{esc(actor)}</code>")
    if diffstat:
        sub_meta.append(f"Diff: <code>{esc(diffstat)}</code>")
    if sub_meta:
        header_lines.append(" | ".join(sub_meta))

link_parts = []
if notify_type == "ci" and range_valid and commit_count > 1 and compare_url:
    link_parts.append(f'<a href="{esc(compare_url)}">Compare ({commit_count} commits)</a>')
    if commit_url:
        label = f"Head ({short_sha})" if short_sha else "Head Commit"
        link_parts.append(f'<a href="{esc(commit_url)}">{esc(label)}</a>')
elif commit_url:
    label = f"Commit ({short_sha})" if short_sha else "Commit"
    link_parts.append(f'<a href="{esc(commit_url)}">{esc(label)}</a>')

if run_url:
    link_parts.append(f'<a href="{esc(run_url)}">Workflow Run</a>')
if release_url:
    link_parts.append(f'<a href="{esc(release_url)}">Release</a>')
if download_url:
    link_parts.append(f'<a href="{esc(download_url)}">Download</a>')

header = "\n".join(header_lines)
footer = ("\n\n" + " | ".join(link_parts)) if link_parts else ""

if notify_type == "ci" and commits_raw:
    categories = [
        ("Features", ("feat", "ui", "i18n")),
        ("Fixes", ("fix", "perf")),
        ("Refactor & Maintenance", ("refactor", "chore", "ci", "build", "test", "style", "docs")),
        ("Other Changes", ()),
    ]
    grouped = {name: [] for name, _ in categories}
    cc_re = re.compile(r"^([a-zA-Z]+)(?:\(([^)]+)\))?!?:\s*(.+)$")

    parsed_commits = []
    for line in commits_raw.splitlines():
        if "\x1f" not in line:
            continue
        sha, subj = line.split("\x1f", 1)
        sha = sha.strip()
        subj = subj.strip()
        if not subj:
            continue
        parsed_commits.append((sha, subj))

    for sha, subj in parsed_commits:
        m = cc_re.match(subj)
        if m:
            ctype = m.group(1).lower()
            scope = (m.group(2) or "").strip()
            desc = m.group(3).strip()
            label = f"<b>{esc(scope)}</b>: {esc(desc)}" if scope else esc(desc)
            placed = False
            for cat_name, prefixes in categories:
                if ctype in prefixes:
                    grouped[cat_name].append((sha, label))
                    placed = True
                    break
            if not placed:
                grouped["Other Changes"].append((sha, label))
        else:
            grouped["Other Changes"].append((sha, esc(subj)))

    heading = f"<b>Changelog ({len(parsed_commits)} commits):</b>" if len(parsed_commits) > 1 else "<b>Changelog:</b>"
    section_lines = [heading]
    remaining_commits = len(parsed_commits)
    shown_commits = 0
    budget = max_visible - visible_len(header) - visible_len(footer) - 2
    used = visible_len(heading)
    truncated = False

    for cat_name, _ in categories:
        items = grouped[cat_name]
        if not items:
            continue
        cat_header = f"\n<b>{esc(cat_name)}</b>"
        if len(parsed_commits) == 1:
            cat_header = ""
        cat_header_len = visible_len(cat_header) if cat_header else 0
        cat_added = False
        for sha, label in items:
            # Trim very long single commit subjects cleanly before rendering
            raw_plain = html.unescape(re.sub(r"<[^>]+>", "", label))
            if len(raw_plain) > 110:
                label = esc(raw_plain[:107].rstrip() + "...")
            entry = f"• <code>{esc(sha)}</code> {label}"
            needed = (cat_header_len + 1 if (cat_header and not cat_added) else 0) + 1 + visible_len(entry)
            # Reserve 28 chars for "+N more commits" trailer if not the last commit
            reserve = 28 if (shown_commits + 1) < len(parsed_commits) else 0
            if used + needed + reserve > budget:
                truncated = True
                break
            if cat_header and not cat_added:
                section_lines.append(cat_header)
                used += cat_header_len + 1
                cat_added = True
            section_lines.append(entry)
            used += 1 + visible_len(entry)
            shown_commits += 1
        if truncated:
            break

    if truncated and shown_commits < remaining_commits:
        leftover = remaining_commits - shown_commits
        section_lines.append(f"<i>... (+{leftover} more commits)</i>")

    msg = f"{header}\n\n" + "\n".join(section_lines) + footer
elif body:
    overhead = visible_len(header) + visible_len(footer) + 2
    budget = max(80, max_visible - overhead)
    safe_body = esc(body)
    if visible_len(safe_body) > budget:
        safe_body = esc(body[: max(20, budget - 3)].rstrip() + "...")
    msg = f"{header}\n\n{safe_body}{footer}"
else:
    msg = f"{header}{footer}"

print(msg)
EOF
)"

if [ "$DRY_RUN" = "1" ]; then
  printf '%s\n' "$CAPTION"
  exit 0
fi

API_BASE="https://api.telegram.org/bot${BOT_TOKEN}"
RESPONSE=""

send_and_check() {
  local raw="$1"
  local ok
  ok="$(printf '%s' "$raw" | python3 -c 'import json, sys; print(json.load(sys.stdin).get("ok", False))' 2>/dev/null || echo "False")"
  if [ "$ok" != "True" ]; then
    echo "error: Telegram API call failed for chat_id=${CHAT_ID}: $raw" >&2
    exit 1
  fi
  echo "Telegram notification sent successfully to ${CHAT_ID}."
}

if [ -n "$FILE" ]; then
  if [ ! -f "$FILE" ]; then
    echo "error: File not found: $FILE" >&2
    exit 1
  fi
  FILE_SIZE=$(wc -c < "$FILE" | tr -d ' ')
  if [ "$FILE_SIZE" -le "$MAX_BYTES" ]; then
    CURL_ARGS=(
      -sS -X POST "${API_BASE}/sendDocument"
      --form-string "chat_id=${CHAT_ID}"
      -F "document=@${FILE}"
      --form-string "parse_mode=HTML"
      --form-string "disable_web_page_preview=true"
      --form-string "caption=${CAPTION}"
    )
    if [ -f "$THUMB" ]; then
      CURL_ARGS+=(-F "thumbnail=@${THUMB}")
    fi
    RESPONSE="$(curl "${CURL_ARGS[@]}")"
    send_and_check "$RESPONSE"
    exit 0
  else
    echo "warning: File size (${FILE_SIZE} bytes) exceeds Telegram bot limit (${MAX_BYTES} bytes); falling back to link message."
  fi
fi

if [ -f "$THUMB" ] && [ "$NOTIFY_TYPE" != "ci" ]; then
  # Ensure caption fits sendPhoto limit (1024 chars)
  if [ "${#CAPTION}" -le 1024 ]; then
    RESPONSE="$(curl -sS -X POST "${API_BASE}/sendPhoto" \
      --form-string "chat_id=${CHAT_ID}" \
      -F "photo=@${THUMB}" \
      --form-string "parse_mode=HTML" \
      --form-string "caption=${CAPTION}")"
    send_and_check "$RESPONSE"
    exit 0
  fi
fi

RESPONSE="$(curl -sS -X POST "${API_BASE}/sendMessage" \
  --form-string "chat_id=${CHAT_ID}" \
  --form-string "parse_mode=HTML" \
  --form-string "disable_web_page_preview=true" \
  --form-string "text=${CAPTION}")"
send_and_check "$RESPONSE"
