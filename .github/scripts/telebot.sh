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
#   SHORT_SHA      - Short commit hash
#   COMMIT_MESSAGE - Commit message or release/announcement body
#   COMMIT_URL     - Link to commit
#   RUN_URL        - Link to workflow run
#   RELEASE_URL    - Link to GitHub release page
#   DOWNLOAD_URL   - Direct download link for release asset
#   FILE_PATH      - Path to document to upload (or pass as first arg $1)
#   THUMB_PATH     - Path to thumbnail/banner image (default: $GITHUB_WORKSPACE/logo.jpg)
#   MAX_BYTES      - Telegram Bot API upload limit (default: 52428800 = 50 MB)

if [ -z "${BOT_TOKEN:-}" ] || [ -z "${CHAT_ID:-}" ]; then
  echo "Telegram secrets (BOT_TOKEN / CHAT_ID) not configured; skipping notification."
  exit 0
fi

FILE="${1:-${FILE_PATH:-}}"
NOTIFY_TYPE="${NOTIFY_TYPE:-ci}"
TITLE="${TITLE:-DarkniusX}"
WORKSPACE="${GITHUB_WORKSPACE:-$(pwd)}"
THUMB="${THUMB_PATH:-$WORKSPACE/logo.jpg}"
MAX_BYTES="${MAX_BYTES:-52428800}"

# Fallback commit metadata for CI builds (e.g. when triggered via workflow_dispatch)
if [ "$NOTIFY_TYPE" = "ci" ]; then
  if [ -z "${COMMIT_MESSAGE:-}" ] && git rev-parse --git-dir >/dev/null 2>&1; then
    COMMIT_MESSAGE="$(git log -1 --pretty=%B)"
  fi
  if [ -z "${SHORT_SHA:-}" ] && git rev-parse --git-dir >/dev/null 2>&1; then
    SHORT_SHA="$(git rev-parse --short HEAD)"
  fi
  if [ -z "${VERSION:-}" ] && git rev-parse --git-dir >/dev/null 2>&1; then
    VERSION="$(git rev-list --count HEAD)"
  fi
  if [ -z "${COMMIT_URL:-}" ] && [ -n "${GITHUB_SERVER_URL:-}" ] && [ -n "${GITHUB_REPOSITORY:-}" ] && git rev-parse --git-dir >/dev/null 2>&1; then
    COMMIT_URL="${GITHUB_SERVER_URL}/${GITHUB_REPOSITORY}/commit/$(git rev-parse HEAD)"
  fi
  if [ -z "${RUN_URL:-}" ] && [ -n "${GITHUB_SERVER_URL:-}" ] && [ -n "${GITHUB_REPOSITORY:-}" ] && [ -n "${GITHUB_RUN_ID:-}" ]; then
    RUN_URL="${GITHUB_SERVER_URL}/${GITHUB_REPOSITORY}/actions/runs/${GITHUB_RUN_ID}"
  fi
fi

# Build Telegram HTML message safely and enforce caption/text length limits.
CAPTION="$(
  NOTIFY_TYPE="$NOTIFY_TYPE" \
  RELEASE_STYLE="${RELEASE_STYLE:-}" \
  RELEASE_DATE="${RELEASE_DATE:-}" \
  TITLE="$TITLE" \
  VERSION="${VERSION:-}" \
  BUILD_VERSION="${BUILD_VERSION:-}" \
  BUILD_TYPE="${BUILD_TYPE:-}" \
  BRANCH_NAME="${BRANCH_NAME:-}" \
  SHORT_SHA="${SHORT_SHA:-}" \
  COMMIT_MESSAGE="${COMMIT_MESSAGE:-}" \
  COMMIT_URL="${COMMIT_URL:-}" \
  RUN_URL="${RUN_URL:-}" \
  RELEASE_URL="${RELEASE_URL:-}" \
  DOWNLOAD_URL="${DOWNLOAD_URL:-}" \
  HAS_FILE="$([ -n "$FILE" ] && [ -f "$FILE" ] && echo "1" || echo "0")" \
  python3 - <<'EOF'
import datetime
import html
import os

def esc(s):
    return html.escape(s or "", quote=True)

notify_type = os.environ.get("NOTIFY_TYPE", "ci").strip().lower()
release_style = os.environ.get("RELEASE_STYLE", "").strip().lower()
release_date = os.environ.get("RELEASE_DATE", "").strip()
title = esc(os.environ.get("TITLE", "DarkniusX"))
version = os.environ.get("VERSION", "").strip()
build_version = os.environ.get("BUILD_VERSION", "").strip()
build_type = os.environ.get("BUILD_TYPE", "").strip()
branch = os.environ.get("BRANCH_NAME", "").strip()
short_sha = os.environ.get("SHORT_SHA", "").strip()
body = os.environ.get("COMMIT_MESSAGE", "").strip()
commit_url = os.environ.get("COMMIT_URL", "").strip()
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
        "• Disable upstream AZenith before flashing",
        "• DWYOR",
    ]
    print("\n".join(lines))
    raise SystemExit(0)

# Telegram limit: 1024 chars for media captions, 4096 chars for plain text
max_len = 1000 if has_file else 3900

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
    header_lines.append(" • ".join(meta_parts))
if notify_type == "ci" and branch:
    header_lines.append(f"Branch: <code>{esc(branch)}</code>")

link_parts = []
if commit_url:
    link_parts.append(f'<a href="{esc(commit_url)}">Commit</a>')
if run_url:
    link_parts.append(f'<a href="{esc(run_url)}">Workflow Run</a>')
if release_url:
    link_parts.append(f'<a href="{esc(release_url)}">Release</a>')
if download_url:
    link_parts.append(f'<a href="{esc(download_url)}">Download</a>')

header = "\n".join(header_lines)
footer = ("\n\n" + " • ".join(link_parts)) if link_parts else ""

if body:
    if notify_type == "ci":
        overhead = len(header) + len(footer) + len("\n\n<pre></pre>")
        budget = max(80, max_len - overhead)
        safe_body = esc(body)
        if len(safe_body) > budget:
            safe_body = safe_body[: budget - 3].rstrip() + "..."
        msg = f"{header}\n\n<pre>{safe_body}</pre>{footer}"
    else:
        overhead = len(header) + len(footer) + 2
        budget = max(80, max_len - overhead)
        safe_body = esc(body)
        if len(safe_body) > budget:
            safe_body = safe_body[: budget - 3].rstrip() + "..."
        msg = f"{header}\n\n{safe_body}{footer}"
else:
    msg = f"{header}{footer}"

print(msg)
EOF
)"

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
