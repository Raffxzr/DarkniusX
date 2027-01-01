#!/usr/bin/env bash
set -euo pipefail

# Telegram notification helper for DarkniusX CI builds, releases, and announcements.
#
# Required env:
#   BOT_TOKEN   - Telegram bot token from @BotFather
#   CHAT_ID     - Target chat ID or @channelusername
#
# Optional env:
#   NOTIFY_TYPE      - "ci" (default), "release", or "info"
#   RELEASE_STYLE    - "banner" (formatted photo card for @ZrPrjkt) or default
#   RELEASE_DATE     - Optional DD-MM-YYYY date string (defaults to current UTC+7 date)
#   TITLE            - Message header (default: "DarkniusX")
#   VERSION          - Build number / version tag
#   BUILD_VERSION    - Semantic version from `version` file
#   BUILD_TYPE       - Build type from `version_type` file
#   BRANCH_NAME      - Git branch name
#   EVENT_NAME       - GitHub event name (push, workflow_dispatch, etc.)
#   ACTOR            - GitHub actor / author triggering the build
#   LAST_SUCCESS_SHA - Most recent successful CI commit SHA on this branch
#   BEFORE_SHA       - Push base SHA (github.event.before)
#   AFTER_SHA        - Head commit SHA (github.sha)
#   SHORT_SHA        - Short commit hash
#   COMMIT_MESSAGE   - Commit message or release/announcement body
#   COMMIT_URL       - Link to commit
#   COMPARE_URL      - Link to GitHub compare range for multi-commit pushes
#   RUN_URL          - Link to workflow run
#   RELEASE_URL      - Link to GitHub release page
#   DOWNLOAD_URL     - Direct download link for release asset
#   FILE_PATH        - Path to document to upload (or pass as first arg $1)
#   THUMB_PATH       - Path to thumbnail/banner image (default: $GITHUB_WORKSPACE/logo.jpg)
#   MAX_BYTES        - Telegram Bot API upload limit (default: 52428800 = 50 MB)
#   DRY_RUN          - If set to "1", print formatted caption (and reply if any) without sending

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
CI_CHANGED_FILES=""
CI_DIFFSTAT=""
CI_COMMIT_COUNT="0"
CI_RANGE_VALID="0"

is_valid_base() {
  local cand="$1"
  local head="$2"
  local zero="0000000000000000000000000000000000000000"
  [ -n "$cand" ] \
    && [ "$cand" != "$zero" ] \
    && [ "$cand" != "$head" ] \
    && git cat-file -e "${cand}^{commit}" 2>/dev/null \
    && git merge-base --is-ancestor "$cand" "$head" 2>/dev/null
}

# Collect detailed commit history, body bullets, touched files, and accurate links for CI builds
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

  BASE_SHA=""
  if is_valid_base "${LAST_SUCCESS_SHA:-}" "$AFTER_SHA"; then
    BASE_SHA="${LAST_SUCCESS_SHA}"
  elif is_valid_base "${BEFORE_SHA:-}" "$AFTER_SHA"; then
    BASE_SHA="${BEFORE_SHA}"
  fi

  if [ -n "$BASE_SHA" ]; then
    RANGE_SPEC="${BASE_SHA}..${AFTER_SHA}"
    CI_COMMITS_RAW="$(git log --no-merges --pretty=format:'%h%x1f%s%x1f%b%x1e' "$RANGE_SPEC" 2>/dev/null || true)"
    if [ -n "$CI_COMMITS_RAW" ]; then
      CI_COMMIT_COUNT="$(git rev-list --no-merges --count "$RANGE_SPEC" 2>/dev/null | tr -d ' ' || echo "0")"
      CI_DIFFSTAT="$(git diff --shortstat "$BASE_SHA" "$AFTER_SHA" 2>/dev/null | sed 's/^ *//' || true)"
      CI_CHANGED_FILES="$(git diff --name-only "$BASE_SHA" "$AFTER_SHA" 2>/dev/null || true)"
      CI_RANGE_VALID="1"
      if [ "$CI_COMMIT_COUNT" -gt 1 ] && [ -n "$REPO_BASE" ]; then
        BASE_SHORT="$(git rev-parse --short "$BASE_SHA")"
        COMPARE_URL="${REPO_BASE}/compare/${BASE_SHORT}...${SHORT_SHA}"
      fi
    fi
  fi

  if [ -z "$CI_COMMITS_RAW" ]; then
    CI_COMMITS_RAW="$(git log -1 --pretty=format:'%h%x1f%s%x1f%b%x1e' "$AFTER_SHA" 2>/dev/null || true)"
    CI_COMMIT_COUNT="1"
    CI_DIFFSTAT="$(git show --shortstat --format='' "$AFTER_SHA" 2>/dev/null | sed '/^$/d; s/^ *//' | tail -n 1 || true)"
    CI_CHANGED_FILES="$(git show --name-only --format='' "$AFTER_SHA" 2>/dev/null | sed '/^$/d' || true)"
    COMPARE_URL=""
  fi

  if [ -z "${COMMIT_MESSAGE:-}" ]; then
    COMMIT_MESSAGE="$(git log -1 --pretty=%B "$AFTER_SHA" 2>/dev/null || true)"
  fi
fi

# Build Telegram HTML payload (caption + optional threaded reply for long detailed changelogs).
PAYLOAD_JSON="$(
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
  CI_CHANGED_FILES="${CI_CHANGED_FILES:-}" \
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
import json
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

def detect_areas(files_raw):
    rules = [
        ("Daemon", ("zrdaemon/", "sysdaemon/")),
        ("Config", ("zrconfig/",)),
        ("Zygisk", ("zygisk_spoof/",)),
        ("Manager UI", ("manager/",)),
        ("Module Scripts", ("mainfiles/",)),
        ("CI", (".github/",)),
        ("Docs & Data", ("README.md", "changelog.md", "NOTICE.md", "update.json", "darkniusxApplist.json")),
    ]
    found = []
    files = [line.strip() for line in files_raw.splitlines() if line.strip()]
    for area, prefixes in rules:
        if any(f == p or f.startswith(p) for f in files for p in prefixes):
            found.append(area)
    return found, files

def extract_body_bullets(body_raw, max_items=3):
    bullets = []
    trailer_re = re.compile(r"^(Signed-off-by|Co-Authored-By|Reviewed-by|Acked-by|Change-Id|Fixes|Closes):", re.I)
    for raw_line in (body_raw or "").splitlines():
        line = raw_line.strip()
        if not line or trailer_re.match(line):
            continue
        if line.startswith(("- ", "* ", "• ")):
            line = line[2:].strip()
        if not line:
            continue
        if len(line) > 130:
            line = line[:127].rstrip() + "..."
        bullets.append(line)
        if len(bullets) >= max_items:
            break
    return bullets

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
changed_files_raw = os.environ.get("CI_CHANGED_FILES", "").strip()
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
        "• Don't combine with any performance modules",
        "• DWYOR",
    ]
    print(json.dumps({"caption": "\n".join(lines), "reply": ""}))
    raise SystemExit(0)

# Telegram enforces 1024 visible chars for media captions and 4096 for plain text
caption_limit = 980 if has_file else 3900
reply_limit = 3900

areas, changed_files = detect_areas(changed_files_raw)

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
    if areas:
        header_lines.append("Areas: <code>" + esc(", ".join(areas)) + "</code>")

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

def build_categorized_block(parsed_commits, include_bullets, budget, include_file_fallback):
    categories = [
        ("Features", ("feat", "ui", "i18n")),
        ("Fixes & Tuning", ("fix", "perf")),
        ("Refactor & Maintenance", ("refactor", "chore", "ci", "build", "test", "style", "docs")),
        ("Other Changes", ()),
    ]
    grouped = {name: [] for name, _ in categories}
    cc_re = re.compile(r"^([a-zA-Z]+)(?:\(([^)]+)\))?!?:\s*(.+)$")

    for sha, subj, bullets in parsed_commits:
        m = cc_re.match(subj)
        if m:
            ctype = m.group(1).lower()
            scope = (m.group(2) or "").strip()
            desc = m.group(3).strip()
            label = f"<b>{esc(scope)}</b>: {esc(desc)}" if scope else esc(desc)
            placed = False
            for cat_name, prefixes in categories:
                if ctype in prefixes:
                    grouped[cat_name].append((sha, label, bullets))
                    placed = True
                    break
            if not placed:
                grouped["Other Changes"].append((sha, label, bullets))
        else:
            grouped["Other Changes"].append((sha, esc(subj), bullets))

    total = len(parsed_commits)
    heading = f"<b>Changelog ({total} commits):</b>" if total > 1 else "<b>Changelog:</b>"
    lines = [heading]
    used = visible_len(heading)
    shown = 0
    truncated = False

    for cat_name, _ in categories:
        items = grouped[cat_name]
        if not items:
            continue
        cat_header = f"\n<b>{esc(cat_name)}</b>" if total > 1 else ""
        cat_header_len = visible_len(cat_header) if cat_header else 0
        cat_added = False
        for sha, label, bullets in items:
            raw_plain = html.unescape(re.sub(r"<[^>]+>", "", label))
            if len(raw_plain) > 120:
                label = esc(raw_plain[:117].rstrip() + "...")
            entry_lines = [f"• <code>{esc(sha)}</code> {label}"]
            if include_bullets:
                for b in bullets:
                    entry_lines.append(f"  - {esc(b)}")
            entry_text = "\n".join(entry_lines)
            needed = (cat_header_len + 1 if (cat_header and not cat_added) else 0) + 1 + visible_len(entry_text)
            reserve = 42 if (shown + 1) < total else 0
            if used + needed + reserve > budget:
                # Try fitting just the commit line without sub-bullets if bullets caused overflow
                if include_bullets and len(entry_lines) > 1:
                    entry_only = entry_lines[0]
                    needed_only = (cat_header_len + 1 if (cat_header and not cat_added) else 0) + 1 + visible_len(entry_only)
                    if used + needed_only + reserve <= budget:
                        if cat_header and not cat_added:
                            lines.append(cat_header)
                            used += cat_header_len + 1
                            cat_added = True
                        lines.append(entry_only)
                        used += 1 + visible_len(entry_only)
                        shown += 1
                        continue
                truncated = True
                break
            if cat_header and not cat_added:
                lines.append(cat_header)
                used += cat_header_len + 1
                cat_added = True
            lines.append(entry_text)
            used += 1 + visible_len(entry_text)
            shown += 1
        if truncated:
            break

    # When a single commit has no body bullets, list changed files so the changelog shows what changed.
    if include_file_fallback and total == 1 and not parsed_commits[0][2] and changed_files and not truncated:
        file_header = "\n<b>Changed Files:</b>"
        file_lines = []
        file_budget = budget - used - visible_len(file_header) - 2
        if file_budget > 40:
            cur_used = 0
            shown_files = 0
            for path in changed_files[:8]:
                fline = f"  - <code>{esc(path)}</code>"
                if cur_used + 1 + visible_len(fline) > file_budget:
                    break
                file_lines.append(fline)
                cur_used += 1 + visible_len(fline)
                shown_files += 1
            if file_lines:
                lines.append(file_header)
                lines.extend(file_lines)
                if len(changed_files) > shown_files:
                    lines.append(f"  <i>... (+{len(changed_files) - shown_files} more files)</i>")

    return "\n".join(lines), shown, truncated

reply_msg = ""

if notify_type == "ci" and commits_raw:
    parsed_commits = []
    for record in commits_raw.split("\x1e"):
        record = record.strip("\r\n")
        if "\x1f" not in record:
            continue
        parts = record.split("\x1f", 2)
        sha = parts[0].strip()
        subj = parts[1].strip() if len(parts) > 1 else ""
        cbody = parts[2].strip() if len(parts) > 2 else ""
        if not subj:
            continue
        bullets = extract_body_bullets(cbody, max_items=3)
        parsed_commits.append((sha, subj, bullets))

    total = len(parsed_commits)
    cap_budget = caption_limit - visible_len(header) - visible_len(footer) - 2

    # First try fitting the full detailed changelog inside the document caption.
    detailed_cap, shown_detailed, trunc_detailed = build_categorized_block(
        parsed_commits, include_bullets=True, budget=cap_budget, include_file_fallback=True
    )

    if not trunc_detailed and shown_detailed == total:
        msg = f"{header}\n\n{detailed_cap}{footer}"
    elif has_file:
        # Caption overflowed: send concise summary on the ZIP and full detailed changelog as a threaded reply.
        trailer_note = "\n<i>Full detailed changelog in reply below.</i>"
        summary_budget = max(120, cap_budget - visible_len(trailer_note) - 30)
        compact_cap, shown_compact, _ = build_categorized_block(
            parsed_commits, include_bullets=False, budget=summary_budget, include_file_fallback=False
        )
        if shown_compact < total:
            compact_cap += f"\n<i>... (+{total - shown_compact} more commits)</i>"
        compact_cap += trailer_note
        msg = f"{header}\n\n{compact_cap}{footer}"

        reply_head_parts = [f"<b>{title} Detailed Changelog</b>"]
        rmeta = []
        if version:
            rmeta.append(f"#ci_{esc(version)}")
        if build_version:
            rmeta.append(f"<code>v{esc(build_version)}</code>")
        if total > 1:
            rmeta.append(f"<code>{total} commits</code>")
        if rmeta:
            reply_head_parts.append(" | ".join(rmeta))
        reply_header = "\n".join(reply_head_parts)
        reply_budget = reply_limit - visible_len(reply_header) - visible_len(footer) - 2
        detailed_reply, shown_reply, trunc_reply = build_categorized_block(
            parsed_commits, include_bullets=True, budget=reply_budget, include_file_fallback=True
        )
        if trunc_reply and shown_reply < total:
            detailed_reply += f"\n<i>... (+{total - shown_reply} more commits, see Compare link)</i>"
        reply_msg = f"{reply_header}\n\n{detailed_reply}{footer}"
    else:
        if shown_detailed < total:
            detailed_cap += f"\n<i>... (+{total - shown_detailed} more commits)</i>"
        msg = f"{header}\n\n{detailed_cap}{footer}"
elif body:
    overhead = visible_len(header) + visible_len(footer) + 2
    budget = max(80, caption_limit - overhead)
    safe_body = esc(body)
    if visible_len(safe_body) > budget:
        safe_body = esc(body[: max(20, budget - 3)].rstrip() + "...")
    msg = f"{header}\n\n{safe_body}{footer}"
else:
    msg = f"{header}{footer}"

print(json.dumps({"caption": msg, "reply": reply_msg}))
EOF
)"

CAPTION="$(printf '%s' "$PAYLOAD_JSON" | python3 -c 'import json,sys; print(json.load(sys.stdin)["caption"], end="")')"
REPLY_TEXT="$(printf '%s' "$PAYLOAD_JSON" | python3 -c 'import json,sys; print(json.load(sys.stdin)["reply"], end="")')"

if [ "$DRY_RUN" = "1" ]; then
  printf '%s\n' "$CAPTION"
  if [ -n "$REPLY_TEXT" ]; then
    printf '\n=== THREADED REPLY ===\n%s\n' "$REPLY_TEXT"
  fi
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

extract_message_id() {
  local raw="$1"
  printf '%s' "$raw" | python3 -c 'import json, sys; d=json.load(sys.stdin); print(d.get("result", {}).get("message_id", ""))' 2>/dev/null || true
}

send_reply_if_needed() {
  local parent_id="$1"
  if [ -z "$REPLY_TEXT" ]; then
    return 0
  fi
  local reply_args=(
    -sS -X POST "${API_BASE}/sendMessage"
    --form-string "chat_id=${CHAT_ID}"
    --form-string "parse_mode=HTML"
    --form-string "disable_web_page_preview=true"
    --form-string "text=${REPLY_TEXT}"
  )
  if [ -n "$parent_id" ]; then
    reply_args+=(--form-string "reply_to_message_id=${parent_id}")
  fi
  local r_resp
  r_resp="$(curl "${reply_args[@]}")"
  send_and_check "$r_resp"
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
    DOC_MSG_ID="$(extract_message_id "$RESPONSE")"
    send_reply_if_needed "$DOC_MSG_ID"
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
