#!/usr/bin/env bash
# =============================================================
#  ISO (iso.kgarden.co.th) บน ServerKG — แนวเดียวกับ kgf-deploy.sh แต่หลาย container
#  รันจาก Git Bash บนเครื่อง Windows ที่ root ของ repo หรือที่ไหนก็ได้ (สคริปต์หา root เอง)
#
#  kgf-iso.sh setup      ครั้งแรก: สร้าง DB/user iso บน kgf-postgres + .env + ฟอนต์ + credentials tunnel
#  kgf-iso.sh deploy     build ARM64 (api/web) → ส่งขึ้น server → รัน → health check
#  kgf-iso.sh forms      ส่งแบบฟอร์มออนไลน์ (data/eform/FM-*.json, _lists.json) + แม่แบบเติมค่า (data/docs/_fill) เข้า volume iso-data แล้วรีสตาร์ต api
#  kgf-iso.sh signatures [โฟลเดอร์] [--dry-run]  นำเข้ารูปลายเซ็นพนักงาน ("<ลำดับ>. <ชื่อ นามสกุล>.png" จับคู่ชื่อพนักงาน) ค่าเริ่มต้น data/storage/signatures
#  kgf-iso.sh ovadd <หมวด> <ชื่อกลุ่ม> <ไฟล์...>  เพิ่มไฟล์เข้า "ภาพรวมองค์กร" (หมวด: profile|role|swot|general) — รายการละไฟล์ ไม่ทับของเดิม
#  kgf-iso.sh status | logs [service] | rollback | restart
# =============================================================
set -euo pipefail
SERVER=${KGF_SERVER:-server@192.168.1.10}
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
HERE="$ROOT/deploy/kgf"
DIR='~/server/apps/iso'
SERVICES=(api web)
FONTS_DIR=/c/Windows/Fonts
CF_DIR=~/.cloudflared
CF_CONF="$CF_DIR/iso-config.yml"

# บังคับ docker context ของ Colima — บน Mac มี Docker Desktop ด้วย ถ้า context ปัจจุบันถูกสลับไป จะ deploy ผิดที่ (ไม่มี network kgf, พอร์ตชน)
DCTX=${KGF_DOCKER_CONTEXT:-colima}
R(){ ssh -o ConnectTimeout=5 "$SERVER" "export PATH=/opt/homebrew/bin:/usr/local/bin:\$PATH DOCKER_CONTEXT=$DCTX; $1"; }
RI(){ ssh -o ConnectTimeout=5 "$SERVER" "export PATH=/opt/homebrew/bin:/usr/local/bin:\$PATH DOCKER_CONTEXT=$DCTX; $1"; }   # รับ stdin
COMPOSE="cd $DIR && docker compose -p iso"
# เขียนข้อมูลจาก stdin (tar.gz) ลง named volume โดยล้างของเดิมก่อน
to_volume(){ RI "docker run --rm -i -v iso_$1:/v alpine sh -c 'find /v -mindepth 1 -delete && tar xzf - -C /v'"; }
health(){ R "for i in \$(seq 1 30); do c=\$(curl -s http://127.0.0.1:8001/api/health); case \"\$c\" in *'\"db\":\"ok\"'*) echo \"\$c\"; exit 0;; esac; sleep 2; done; echo \"\${c:-ไม่ตอบ}\"; exit 1"; }
CMD=${1:-}; shift || true
case "$CMD" in
# -------------------------------------------------------------
setup)
  echo "== ตรวจ server =="
  R "docker network inspect kgf >/dev/null && docker exec kgf-postgres pg_isready -U kgf" || { echo "✖ ไม่พบ network kgf หรือ kgf-postgres"; exit 1; }
  R "mkdir -p $DIR && touch $DIR/.env && chmod 600 $DIR/.env"
  R "for v in data fonts cloudflared; do docker volume create iso_iso-\$v >/dev/null; done"

  echo "== DB/user iso บน kgf-postgres =="
  if R "grep -q '^DB_PASSWORD=' $DIR/.env"; then
    echo "  มี DB_PASSWORD อยู่แล้ว — ข้าม"
  else
    PW=$(head -c 32 /dev/urandom | base64 | tr -dc 'A-Za-z0-9' | head -c 32)
    R "docker exec kgf-postgres psql -U kgf -d postgres -v ON_ERROR_STOP=1 -c \"CREATE USER iso WITH PASSWORD '$PW';\" -c 'CREATE DATABASE iso OWNER iso;'"
    R "echo DB_PASSWORD=$PW >> $DIR/.env"
    unset PW
    echo "  ✔ สร้างแล้ว (รหัสเก็บใน $DIR/.env บน server เท่านั้น)"
  fi
  # ONLYOFFICE ลงนาม/ตรวจ JWT ร่วมกับ iso-api
  R "grep -q '^ONLYOFFICE_JWT_SECRET=' $DIR/.env || echo ONLYOFFICE_JWT_SECRET=\$(head -c 32 /dev/urandom | base64 | tr -dc A-Za-z0-9) >> $DIR/.env"

  echo "== ฟอนต์เอกสาร (ไทย + Office) → volume iso-fonts =="
  ( cd "$FONTS_DIR" && ls | grep -iE '^(angsana|browalia|cordia|upc[a-z]+|tahoma|leela|arial|times|calibri|cambria|cour[a-z]*\.ttf|micross|segoeui|symbol|wingding)' \
      | tar czf - -T - ) | to_volume iso-fonts
  echo "  ✔ ส่งฟอนต์แล้ว"

  echo "== credentials ของ tunnel iso-kgarden → volume iso-cloudflared =="
  TID=$(sed -n 's/^tunnel:[[:space:]]*//p' "$CF_CONF" | tr -d '\r')
  [ -f "$CF_DIR/$TID.json" ] || { echo "✖ ไม่พบ $CF_DIR/$TID.json"; exit 1; }
  TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
  cp "$CF_DIR/$TID.json" "$TMP/"
  printf 'tunnel: %s\ncredentials-file: /etc/cloudflared/%s.json\ningress:\n  - hostname: iso.kgarden.co.th\n    service: http://iso-web:8090\n  - hostname: iso-office.kgarden.co.th\n    service: http://iso-office:80\n  - service: http_status:404\n' "$TID" "$TID" > "$TMP/config.yml"
  tar czf - -C "$TMP" . | to_volume iso-cloudflared
  echo "  ✔ เสร็จ — ต่อไป: kgf-iso.sh deploy" ;;
# -------------------------------------------------------------
deploy)
  VER=$(date +%Y%m%d-%H%M%S)
  PG_MAJOR=$(R "docker exec kgf-postgres sh -c 'echo \$PG_MAJOR'" | tr -d '\r')
  echo "== 1/5 Build ARM64 ($VER, pg_dump $PG_MAJOR) =="
  for s in "${SERVICES[@]}"; do
    docker buildx build --platform linux/arm64 --load --build-arg PG_MAJOR="$PG_MAJOR" \
      -f "$HERE/Dockerfile.$s" -t kgf/iso-$s:$VER -t kgf/iso-$s:latest "$ROOT"
  done

  echo "== 2/5 ส่ง image ขึ้น server =="
  IMGS=(); for s in "${SERVICES[@]}"; do IMGS+=(kgf/iso-$s:$VER kgf/iso-$s:latest); done
  docker save "${IMGS[@]}" | gzip | RI "gunzip | docker load" | tail -3

  echo "== 3/5 ส่ง compose =="
  R "mkdir -p $DIR"
  RI "cat > $DIR/docker-compose.yml" < "$HERE/compose.yml"

  echo "== 4/5 รันบน server =="
  R "$COMPOSE up -d --remove-orphans"   # ลบ container ของ service ที่เลิกใช้ (เช่น iso-converter เดิม)
  for s in "${SERVICES[@]}"; do
    R "docker images kgf/iso-$s --format '{{.Tag}}' | grep -v latest | sort -r | tail -n +4 | xargs -I{} docker rmi kgf/iso-$s:{} >/dev/null 2>&1; true"
  done
  R "docker image prune -f >/dev/null"
  docker image prune -f >/dev/null

  echo "== 5/5 Health check =="
  if health; then echo "  ✔ http://${SERVER#*@}:8001  (เวอร์ชัน $VER)"; else echo "  ⚠ ดู log: kgf-iso.sh logs api"; exit 1; fi ;;
# -------------------------------------------------------------
forms)
  # เพิ่ม/แทนที่เฉพาะไฟล์แบบฟอร์ม — ไม่ลบข้อมูลอื่นใน volume (ต่างจาก to_volume)
  # ไม่ส่งไฟล์ข้อมูลพนักงานจริง (fmhr008-import.json) — ส่งเฉพาะ schema FM-*.json และ _lists.json
  [ -d "$ROOT/data/docs/_fill" ] || { echo "✖ ไม่พบ data/docs/_fill (แม่แบบเติมค่า)"; exit 1; }
  N=$(ls "$ROOT"/data/eform/FM-*.json | wc -l | tr -d ' ')
  echo "== ส่ง schema $N ฉบับ + _lists.json + แม่แบบ _fill =="
  ( cd "$ROOT/data" && tar czf - eform/FM-*.json eform/_lists.json docs/_fill ) \
    | RI "docker run --rm -i -v iso_iso-data:/v alpine sh -c 'mkdir -p /v/eform /v/docs && tar xzf - -C /v && ls /v/eform | grep -c ^FM- && ls /v/docs/_fill | wc -l'"
  echo "== รีสตาร์ต api ให้โหลด schema/รายการตัวเลือกใหม่ =="
  R "$COMPOSE restart api"
  if health; then echo "  ✔ แบบฟอร์มพร้อม — ผู้ดูแลตรวจตำแหน่งช่องที่ /api/forms/templates/<รหัส>/preview แล้วกดยืนยันฉบับที่ต้นฉบับบน server ต่างจากที่ใช้วางตำแหน่ง"; else echo "  ⚠ ดู log: kgf-iso.sh logs api"; exit 1; fi ;;
# -------------------------------------------------------------
signatures)
  # รูปลายเซ็นจริงไม่อยู่ใน git — ส่งตรงเข้า container ชั่วคราวแล้วลบทิ้งหลังนำเข้า
  SIGDIR="${1:-$ROOT/data/storage/signatures}"; FLAG="${2:-}"
  [ "${1:-}" = "--dry-run" ] && { SIGDIR="$ROOT/data/storage/signatures"; FLAG="--dry-run"; }
  [ -d "$SIGDIR" ] || { echo "✖ ไม่พบโฟลเดอร์ $SIGDIR"; exit 1; }
  N=$(ls "$SIGDIR"/*.png 2>/dev/null | wc -l | tr -d ' ')
  [ "$N" -gt 0 ] || { echo "✖ ไม่มีไฟล์ .png ใน $SIGDIR"; exit 1; }
  echo "== นำเข้าลายเซ็น $N ไฟล์ ${FLAG:+(ทดลอง)} =="
  ( cd "$SIGDIR" && COPYFILE_DISABLE=1 tar --no-xattrs --exclude "._*" -czf - *.png ) \
    | RI "docker exec -i iso-api sh -c 'rm -rf /tmp/sigs && mkdir -p /tmp/sigs && tar xzf - -C /tmp/sigs && /app/iso-api import-signatures /tmp/sigs $FLAG; rc=\$?; rm -rf /tmp/sigs; exit \$rc'" ;;
# -------------------------------------------------------------
ovadd)
  # ส่งไฟล์เข้า container ชั่วคราว → iso-api overview-add (ไฟล์เก็บใน volume: storage/overview/<id>/) → ลบไฟล์ชั่วคราว
  [ $# -ge 3 ] || { echo "ใช้: kgf-iso.sh ovadd <profile|role|swot|general> <ชื่อกลุ่ม> <ไฟล์...>"; exit 1; }
  SEC=$1; GRP=$2; shift 2
  TMP=$(mktemp -d); for f in "$@"; do [ -f "$f" ] || { echo "✖ ไม่พบไฟล์ $f"; exit 1; }; cp "$f" "$TMP/"; done
  GRPQ=$(printf '%q' "$GRP")
  ( cd "$TMP" && COPYFILE_DISABLE=1 tar --no-xattrs -czf - . ) \
    | RI "docker exec -i iso-api sh -c 'rm -rf /tmp/ovadd && mkdir -p /tmp/ovadd && tar xzf - -C /tmp/ovadd && /app/iso-api overview-add $SEC \"\$1\" /tmp/ovadd/*; rc=\$?; rm -rf /tmp/ovadd; exit \$rc' _ $GRPQ"
  rm -rf "$TMP" ;;
# -------------------------------------------------------------
status)
  R "docker ps -a --filter name=iso- --format 'table {{.Names}}\t{{.Status}}\t{{.Ports}}'"
  echo; echo "เวอร์ชันบน server:"; R "docker images kgf/iso-api --format '  {{.Tag}}  {{.CreatedSince}}' | grep -v latest"
  echo; R "curl -s http://127.0.0.1:8001/api/health"; echo ;;
logs)
  ssh -t "$SERVER" "export PATH=/opt/homebrew/bin:\$PATH; docker logs -f --tail 100 iso-${1:-api}" ;;
rollback)
  R "TAGS=\$(docker images kgf/iso-api --format '{{.Tag}}' | grep -v latest | sort -r)
     NEW=\$(echo \"\$TAGS\" | sed -n 1p); PREV=\$(echo \"\$TAGS\" | sed -n 2p)
     [ -z \"\$PREV\" ] && { echo '✖ ไม่มีเวอร์ชันก่อนหน้า'; exit 1; }
     for s in ${SERVICES[*]}; do docker tag kgf/iso-\$s:\$PREV kgf/iso-\$s:latest && docker rmi kgf/iso-\$s:\$NEW >/dev/null; done
     $COMPOSE up -d && echo \"✔ rollback: \$NEW → \$PREV\"" ;;
restart)
  R "$COMPOSE restart" ;;
*)
  sed -n '6,10p' "$0" | sed 's/^#  //' ;;
esac
