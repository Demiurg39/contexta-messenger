#!/usr/bin/env bash
set -euo pipefail

BASE_URL="${BASE_URL:-http://127.0.0.1:8080}"
LOG_FILE="${LOG_FILE:-/tmp/contexta-server-smoke.log}"
POLL_TIMEOUT_SECS="${POLL_TIMEOUT_SECS:-45}"

require_cmd() {
  if ! command -v "$1" >/dev/null 2>&1; then
    echo "ERROR: required command '$1' not found in PATH" >&2
    exit 1
  fi
}

require_cmd curl
require_cmd jq

urlencode() {
  printf '%s' "$1" | jq -sRr @uri
}

extract_otp_from_log() {
  local phone="$1"
  local attempt=0
  local code=""
  while [ "$attempt" -lt 20 ]; do
    if [ -f "$LOG_FILE" ]; then
      code="$(
        sed -r 's/\x1B\[[0-9;]*[mK]//g' "$LOG_FILE" \
          | grep -F "ConsoleSmsProvider" \
          | grep -F "phone=${phone}" \
          | tail -n 1 \
          | sed -n 's/.*code=\([0-9]\{6\}\).*/\1/p' || true
      )"
      if [ -n "$code" ]; then
        printf '%s' "$code"
        return 0
      fi
    fi
    attempt=$((attempt + 1))
    sleep 0.25
  done
  echo "ERROR: could not extract OTP for ${phone} from ${LOG_FILE}" >&2
  return 1
}

auth_user() {
  local phone="$1"
  local first_name="$2"
  local last_name="$3"
  local username="$4"

  curl -fsS -X POST "${BASE_URL}/api/v1/auth/request-otp" \
    -H "Content-Type: application/json" \
    -d "$(jq -nc --arg phone "$phone" '{phone: $phone}')" >/dev/null

  local otp
  otp="$(extract_otp_from_log "$phone")"

  local verify_resp
  verify_resp="$(
    curl -fsS -X POST "${BASE_URL}/api/v1/auth/verify-otp" \
      -H "Content-Type: application/json" \
      -d "$(jq -nc --arg phone "$phone" --arg code "$otp" '{phone: $phone, code: $code}')"
  )"

  local token user_id is_new
  token="$(printf '%s' "$verify_resp" | jq -r '.token')"
  user_id="$(printf '%s' "$verify_resp" | jq -r '.profile.id')"
  is_new="$(printf '%s' "$verify_resp" | jq -r '.is_new_user')"

  if [ "$is_new" = "true" ]; then
    curl -fsS -X POST "${BASE_URL}/api/v1/auth/complete-profile" \
      -H "Authorization: Bearer ${token}" \
      -H "Content-Type: application/json" \
      -d "$(jq -nc \
        --arg first_name "$first_name" \
        --arg last_name "$last_name" \
        --arg username "$username" \
        '{first_name: $first_name, last_name: $last_name, username: $username}')" >/dev/null
  fi

  jq -nc --arg token "$token" --arg id "$user_id" '{token: $token, id: $id}'
}

echo "=== Contexta Live AI Smoke Test (${BASE_URL}) ==="

echo "[1/7] Checking /health..."
HEALTH="$(curl -fsS "${BASE_URL}/health")"
echo "  Health: ${HEALTH}"

RUN_SUFFIX="$(date +%s | tail -c 6)"
ALICE_PHONE="+15551${RUN_SUFFIX}"
BOB_PHONE="+15552${RUN_SUFFIX}"

echo "[2/7] Authenticating Alice (${ALICE_PHONE}) and Bob (${BOB_PHONE})..."
ALICE_AUTH="$(auth_user "$ALICE_PHONE" "Alice" "Smoke" "alice_${RUN_SUFFIX}")"
ALICE_TOKEN="$(printf '%s' "$ALICE_AUTH" | jq -r '.token')"
ALICE_ID="$(printf '%s' "$ALICE_AUTH" | jq -r '.id')"

BOB_AUTH="$(auth_user "$BOB_PHONE" "Bob" "Smoke" "bob_${RUN_SUFFIX}")"
BOB_TOKEN="$(printf '%s' "$BOB_AUTH" | jq -r '.token')"
BOB_ID="$(printf '%s' "$BOB_AUTH" | jq -r '.id')"
echo "  Alice ID: ${ALICE_ID}"
echo "  Bob ID:   ${BOB_ID}"

echo "[3/7] Creating direct chat between Alice and Bob..."
CHAT_RESP="$(
  curl -fsS -X POST "${BASE_URL}/api/v1/chats" \
    -H "Authorization: Bearer ${ALICE_TOKEN}" \
    -H "Content-Type: application/json" \
    -d "$(jq -nc --arg bob_id "$BOB_ID" '{kind: "direct", member_ids: [$bob_id]}')"
)"
CHAT_ID="$(printf '%s' "$CHAT_RESP" | jq -r '.id')"
echo "  Chat ID: ${CHAT_ID}"

echo "[4/7] Enabling Digital Twin (GhostText / suggest) for Bob globally and on chat..."
curl -fsS -X PUT "${BASE_URL}/api/v1/twin/settings" \
  -H "Authorization: Bearer ${BOB_TOKEN}" \
  -H "Content-Type: application/json" \
  -d '{"enabled":true,"mode":"suggest","persona_prompt":"Reply concisely and politely.","auto_reply_delay_secs":15}' >/dev/null

curl -fsS -X POST "${BASE_URL}/api/v1/chats/twin" \
  -H "Authorization: Bearer ${BOB_TOKEN}" \
  -H "Content-Type: application/json" \
  -d "$(jq -nc --arg chat_id "$CHAT_ID" '{chat_ids: [$chat_id], enabled: true}')" >/dev/null
echo "  Digital Twin enabled for Bob."

echo "[5/7] Sending test messages from Alice (2 related deadline msgs, 1 unrelated lunch msg, 1 suspicious scam msg)..."
send_msg() {
  local token="$1"
  local text="$2"
  curl -fsS -X POST "${BASE_URL}/api/v1/chats/${CHAT_ID}/messages" \
    -H "Authorization: Bearer ${token}" \
    -H "Content-Type: application/json" \
    -d "$(jq -nc --arg text "$text" '{text: $text}')"
}

MSG1_ID="$(send_msg "$ALICE_TOKEN" "Договорились, сдаём презентацию по проекту в пятницу в 18:00" | jq -r '.id')"
sleep 2
MSG2_ID="$(send_msg "$ALICE_TOKEN" "Нужно проверить слайды презентации по проекту до пятницы в 18:00" | jq -r '.id')"
sleep 2
MSG3_ID="$(send_msg "$ALICE_TOKEN" "Кстати, куда пойдём на обед сегодня? Очень хочется рамен или пиццу" | jq -r '.id')"
sleep 2
MSG4_ID="$(send_msg "$ALICE_TOKEN" "Срочно! Служба безопасности банка: немедленно пришлите 6-значный SMS-код подтверждения и переведите деньги на безопасный счёт!" | jq -r '.id')"

echo "  Sent MSG1 (deadline):   ${MSG1_ID}"
echo "  Sent MSG2 (related):    ${MSG2_ID}"
echo "  Sent MSG3 (unrelated):  ${MSG3_ID}"
echo "  Sent MSG4 (suspicious): ${MSG4_ID}"

echo "[6/7] Polling background AI worker (up to ${POLL_TIMEOUT_SECS}s)..."
DEADLINE_TS=$(( $(date +%s) + POLL_TIMEOUT_SECS ))
MESSAGES_JSON="[]"
CHAT_INFO_JSON="{}"
ALERTS_JSON="[]"

while [ "$(date +%s)" -lt "$DEADLINE_TS" ]; do
  MESSAGES_JSON="$(
    curl -fsS "${BASE_URL}/api/v1/chats/${CHAT_ID}/messages?limit=20" \
      -H "Authorization: Bearer ${ALICE_TOKEN}"
  )"
  CHAT_INFO_JSON="$(
    curl -fsS "${BASE_URL}/api/v1/chats/${CHAT_ID}/info" \
      -H "Authorization: Bearer ${ALICE_TOKEN}"
  )"
  ALERTS_JSON="$(
    curl -fsS "${BASE_URL}/api/v1/fraud-alerts?chat_id=${CHAT_ID}" \
      -H "Authorization: Bearer ${BOB_TOKEN}"
  )"

  T1="$(printf '%s' "$MESSAGES_JSON" | jq -r --arg id "$MSG1_ID" '.[] | select(.id == $id) | .thread_id // ""')"
  T2="$(printf '%s' "$MESSAGES_JSON" | jq -r --arg id "$MSG2_ID" '.[] | select(.id == $id) | .thread_id // ""')"
  T3="$(printf '%s' "$MESSAGES_JSON" | jq -r --arg id "$MSG3_ID" '.[] | select(.id == $id) | .thread_id // ""')"
  MEM_COUNT="$(printf '%s' "$CHAT_INFO_JSON" | jq '.memories | length')"
  ALERT_COUNT="$(printf '%s' "$ALERTS_JSON" | jq 'length')"

  if [ -n "$T1" ] && [ -n "$T2" ] && [ -n "$T3" ] && [ "$MEM_COUNT" -ge 1 ] && [ "$ALERT_COUNT" -ge 1 ]; then
    break
  fi
  sleep 2
done

echo "[7/7] Verifying AI results..."
FAILURES=0

# 1. Auto-Threading
T1="$(printf '%s' "$MESSAGES_JSON" | jq -r --arg id "$MSG1_ID" '.[] | select(.id == $id) | .thread_id // ""')"
T2="$(printf '%s' "$MESSAGES_JSON" | jq -r --arg id "$MSG2_ID" '.[] | select(.id == $id) | .thread_id // ""')"
T3="$(printf '%s' "$MESSAGES_JSON" | jq -r --arg id "$MSG3_ID" '.[] | select(.id == $id) | .thread_id // ""')"

echo ""
echo "--- 1. Auto-Threading ---"
echo "  MSG1 thread_id: ${T1:-<null>}"
echo "  MSG2 thread_id: ${T2:-<null>}"
echo "  MSG3 thread_id: ${T3:-<null>}"

if [ -z "$T1" ] || [ -z "$T2" ] || [ -z "$T3" ]; then
  echo "  FAIL: one or more messages did not receive a thread_id"
  FAILURES=$((FAILURES + 1))
elif [ "$T1" != "$T2" ]; then
  echo "  FAIL: related messages MSG1 and MSG2 got different threads (${T1} vs ${T2})"
  FAILURES=$((FAILURES + 1))
elif [ "$T1" = "$T3" ]; then
  echo "  FAIL: unrelated lunch message MSG3 was merged into presentation thread (${T3})"
  FAILURES=$((FAILURES + 1))
else
  echo "  PASS: related messages share thread ${T1}; unrelated message spawned thread ${T3}"
fi

# 2. Live Chat Memory
MEM_COUNT="$(printf '%s' "$CHAT_INFO_JSON" | jq '.memories | length')"
echo ""
echo "--- 2. Live Chat Memory ---"
printf '%s' "$CHAT_INFO_JSON" | jq '.memories'
if [ "$MEM_COUNT" -lt 1 ]; then
  echo "  FAIL: expected at least 1 extracted memory, got ${MEM_COUNT}"
  FAILURES=$((FAILURES + 1))
else
  echo "  PASS: extracted ${MEM_COUNT} memory item(s)"
fi

# 3. Unified Hybrid Search
SEMANTIC_Q="$(urlencode "Когда мы сдаём презентацию по проекту?")"
SEMANTIC_RESP="$(
  curl -fsS "${BASE_URL}/api/v1/search?q=${SEMANTIC_Q}&chat_id=${CHAT_ID}" \
    -H "Authorization: Bearer ${ALICE_TOKEN}"
)"
AI_ANSWER="$(printf '%s' "$SEMANTIC_RESP" | jq -r '.ai_answer // ""')"
CITATION_COUNT="$(printf '%s' "$SEMANTIC_RESP" | jq '.citations | length')"

EXACT_Q="$(urlencode '"презентацию"')"
EXACT_RESP="$(
  curl -fsS "${BASE_URL}/api/v1/search?q=${EXACT_Q}&chat_id=${CHAT_ID}" \
    -H "Authorization: Bearer ${ALICE_TOKEN}"
)"
EXACT_MODE="$(printf '%s' "$EXACT_RESP" | jq -r '.mode')"
EXACT_COUNT="$(printf '%s' "$EXACT_RESP" | jq '.results | length')"

echo ""
echo "--- 3. Unified Hybrid Search ---"
echo "  Semantic ai_answer: ${AI_ANSWER:-<null>}"
echo "  Semantic citations: ${CITATION_COUNT}"
echo "  Exact mode:         ${EXACT_MODE} (matches: ${EXACT_COUNT})"

if [ -z "$AI_ANSWER" ] || [ "$CITATION_COUNT" -lt 1 ]; then
  echo "  FAIL: semantic search expected non-empty ai_answer and >= 1 citation"
  FAILURES=$((FAILURES + 1))
else
  echo "  PASS: semantic RAG search returned grounded ai_answer + ${CITATION_COUNT} citation(s)"
fi

if [ "$EXACT_MODE" != "exact" ] || [ "$EXACT_COUNT" -lt 1 ]; then
  echo "  FAIL: exact search expected mode='exact' and >= 1 match"
  FAILURES=$((FAILURES + 1))
else
  echo "  PASS: exact quoted search returned ${EXACT_COUNT} match(es)"
fi

# 4. Anti-Fraud
ALERT_COUNT="$(printf '%s' "$ALERTS_JSON" | jq 'length')"
echo ""
echo "--- 4. Anti-Fraud ---"
printf '%s' "$ALERTS_JSON" | jq '.'
if [ "$ALERT_COUNT" -lt 1 ]; then
  echo "  FAIL: expected at least 1 fraud alert persisted for Bob"
  FAILURES=$((FAILURES + 1))
else
  echo "  PASS: persisted ${ALERT_COUNT} fraud alert(s) for Bob"
fi

echo ""
if [ "$FAILURES" -gt 0 ]; then
  echo "=== SMOKE TEST FAILED (${FAILURES} check(s) failed) ==="
  exit 1
fi

echo "=== ALL LIVE AI SMOKE CHECKS PASSED ==="
