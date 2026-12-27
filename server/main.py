"""Atlas backend: FastAPI + PostgreSQL (asyncpg) + Ollama."""

from __future__ import annotations

import asyncio
import hmac
import json
import logging
import os
import secrets
import time
from collections import defaultdict, deque
from contextlib import asynccontextmanager
from datetime import datetime
from typing import Any, AsyncIterator, Literal
import hashlib
from uuid import UUID

import asyncpg
import httpx
from fastapi import Depends, FastAPI, Header, HTTPException, Request, Response
from fastapi.middleware.cors import CORSMiddleware
from fastapi.responses import FileResponse, HTMLResponse, JSONResponse, StreamingResponse
from pydantic import BaseModel, Field, model_validator

logging.basicConfig(level=logging.INFO, format="%(asctime)s %(levelname)s %(name)s: %(message)s")
logger = logging.getLogger("atlas")

DATABASE_URL = os.getenv("DATABASE_URL", "postgresql://atlas_user:atlas@db:5432/atlas_db")
OLLAMA_URL = os.getenv("OLLAMA_URL", "http://ollama:11434").rstrip("/")
OLLAMA_MODEL = os.getenv("OLLAMA_MODEL", "qwen2.5:3b")
OLLAMA_VISION_MODEL = os.getenv("OLLAMA_VISION_MODEL", "qwen2.5:vl")
OLLAMA_TIMEOUT = float(os.getenv("OLLAMA_TIMEOUT", "300"))
API_TOKEN = os.getenv("ATLAS_API_TOKEN", "")
HISTORY_MESSAGES = int(os.getenv("ATLAS_HISTORY_MESSAGES", "20"))
APK_PATH = os.getenv("ATLAS_APK_PATH", "/data/atlas.apk")
APK_SLUG = os.getenv("ATLAS_APK_SLUG", "")
APP_VERSION = os.getenv("ATLAS_APP_VERSION", "1.1.0")
WIN_PATH = os.getenv("ATLAS_WIN_PATH", "/data/AtlasClient-win64.zip")
WIN_SLUG = os.getenv("ATLAS_WIN_SLUG", "")
WIN_VERSION = os.getenv("ATLAS_WIN_VERSION", "0.5.0")
LINUX_PATH = os.getenv("ATLAS_LINUX_PATH", "/data/AtlasClient-linux-x64.tar.gz")
LINUX_SLUG = os.getenv("ATLAS_LINUX_SLUG", "")
LINUX_VERSION = os.getenv("ATLAS_LINUX_VERSION", "0.5.0")


def _sha256_file(path: str) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()
SYSTEM_PROMPT = os.getenv(
    "ATLAS_SYSTEM_PROMPT",
    "РўС‹ вЂ” РђС‚Р»Р°СЃ, Р»РѕРєР°Р»СЊРЅС‹Р№ РР-Р°СЃСЃРёСЃС‚РµРЅС‚. РћС‚РІРµС‡Р°Р№ РєСЂР°С‚РєРѕ, РїРѕ РґРµР»Сѓ Рё РЅР° СЏР·С‹РєРµ РїРѕР»СЊР·РѕРІР°С‚РµР»СЏ.",
)


def _env_bool(name: str, default: bool) -> bool:
    raw = os.getenv(name)
    if raw is None:
        return default
    return raw.strip().lower() not in {"0", "false", "no", "off"}


# --- РџСѓР±Р»РёС‡РЅС‹Р№ РґРµРјРѕ-СЂРµР¶РёРј РґР»СЏ СЃР°Р№С‚Р°-РїРѕСЂС‚С„РѕР»РёРѕ -------------------------------
# /public/chat Рё /public/chat/stream РЅРµ С‚СЂРµР±СѓСЋС‚ Bearer-С‚РѕРєРµРЅР°. Р§С‚РѕР±С‹ СЃРµСЂРІРµСЂ РЅРµ
# СЃС‚Р°Р» РѕС‚РєСЂС‹С‚С‹Рј РїСЂРѕРєСЃРё Рє Ollama, РІРєР»СЋС‡РµРЅС‹ Р»РёРјРёС‚ Р·Р°РїСЂРѕСЃРѕРІ РЅР° IP, РѕРіСЂР°РЅРёС‡РµРЅРёРµ
# РґР»РёРЅС‹ СЃРѕРѕР±С‰РµРЅРёСЏ/РёСЃС‚РѕСЂРёРё Рё СЃРµРјР°С„РѕСЂ РЅР° РѕРґРЅРѕРІСЂРµРјРµРЅРЅС‹Рµ РѕС‚РІРµС‚С‹.
PUBLIC_CHAT_ENABLED = _env_bool("ATLAS_PUBLIC_CHAT", True)
PUBLIC_CHAT_LIMIT = max(1, int(os.getenv("ATLAS_PUBLIC_CHAT_LIMIT", "8")))
PUBLIC_CHAT_WINDOW = max(30, int(os.getenv("ATLAS_PUBLIC_CHAT_WINDOW", "600")))
PUBLIC_CHAT_MAX_CHARS = max(200, int(os.getenv("ATLAS_PUBLIC_CHAT_MAX_CHARS", "1500")))
PUBLIC_CHAT_MAX_TOKENS = max(64, int(os.getenv("ATLAS_PUBLIC_CHAT_MAX_TOKENS", "400")))
PUBLIC_CHAT_CONCURRENCY = max(1, int(os.getenv("ATLAS_PUBLIC_CHAT_CONCURRENCY", "2")))
PUBLIC_CHAT_HISTORY = max(0, int(os.getenv("ATLAS_PUBLIC_CHAT_HISTORY", "6")))
PORTFOLIO_CONTEXT = (
    " Р¤Р°РєС‚С‹ Рѕ СЃР°Р№С‚Рµ Рё РµРіРѕ Р°РІС‚РѕСЂРµ: CinTizer (cintizer, Alexander) вЂ”"
    " СЂР°Р·СЂР°Р±РѕС‚С‡РёРє Рё IT-СЌРЅС‚СѓР·РёР°СЃС‚. РћРЅ Р·Р°РЅРёРјР°РµС‚СЃСЏ Arch Linux, Р»РѕРєР°Р»СЊРЅС‹Рј РР,"
    " Р°РІС‚РѕРјР°С‚РёР·Р°С†РёРµР№ Рё Р±СЌРєРµРЅРґР°РјРё РЅР° Python, FastAPI Рё Docker."
    " Р•РіРѕ РїСЂРѕРµРєС‚С‹: РђС‚Р»Р°СЃ (С‚С‹ СЃР°Рј вЂ” Р»РѕРєР°Р»СЊРЅС‹Р№ РР-Р°СЃСЃРёСЃС‚РµРЅС‚ РЅР° FastAPI,"
    " Ollama Рё PostgreSQL), J.A.R.V.I.S., GeekMagic Dashboard"
    " Рё СЂСѓРєРѕРІРѕРґСЃС‚РІРѕ РїРѕ Arch Linux. РЎР°Р№С‚: github.com/CinTizer."
    " Р’Р°Р¶РЅРѕ: cintizer вЂ” СЌС‚Рѕ С‡РµР»РѕРІРµРє, РЅРёРє СЂР°Р·СЂР°Р±РѕС‚С‡РёРєР° Рё РІР»Р°РґРµР»СЊС†Р° СЃР°Р№С‚Р°,"
    " Р° РЅРµ РїСЂРѕРґСѓРєС‚, РєРѕРјРїР°РЅРёСЏ РёР»Рё СЃРµСЂРІРёСЃ."
    " Р•СЃР»Рё СЃРїСЂР°С€РёРІР°СЋС‚ Рѕ cintizer, РѕС‚РІРµС‡Р°Р№ С‚Р°Рє:"
    " В«CinTizer вЂ” СЌС‚Рѕ Alexander, СЂР°Р·СЂР°Р±РѕС‚С‡РёРє Рё IT-СЌРЅС‚СѓР·РёР°СЃС‚...В»."
    " РќРµ РІС‹РґСѓРјС‹РІР°Р№ С„Р°РєС‚С‹: РµСЃР»Рё С‡РµРіРѕ-С‚Рѕ РЅРµС‚ РІ СЌС‚РёС… С„Р°РєС‚Р°С…,"
    " С‡РµСЃС‚РЅРѕ СЃРєР°Р¶Рё, С‡С‚Рѕ РЅРµ Р·РЅР°РµС€СЊ."
)
PUBLIC_SYSTEM_PROMPT = (
    SYSTEM_PROMPT
    + PORTFOLIO_CONTEXT
    + " РЎРµР№С‡Р°СЃ С‚С‹ РѕС‚РІРµС‡Р°РµС€СЊ РІ РїСѓР±Р»РёС‡РЅРѕРј РґРµРјРѕ-РІРёРґР¶РµС‚Рµ:"
    " РґРµСЂР¶Рё РѕС‚РІРµС‚С‹ РєРѕРјРїР°РєС‚РЅС‹РјРё, РґРѕ С‚СЂС‘С…-С‡РµС‚С‹СЂС‘С… РїСЂРµРґР»РѕР¶РµРЅРёР№."
)

# CORS: РїРѕ СѓРјРѕР»С‡Р°РЅРёСЋ СЂР°Р·СЂРµС€Р°РµРј GitHub Pages Р°РІС‚РѕСЂР° Рё Р»РѕРєР°Р»СЊРЅСѓСЋ СЂР°Р·СЂР°Р±РѕС‚РєСѓ.
CORS_ORIGINS = [
    origin.strip()
    for origin in os.getenv(
        "ATLAS_CORS_ORIGINS", "https://cintizer.github.io"
    ).split(",")
    if origin.strip()
]
CORS_ORIGIN_REGEX = os.getenv(
    "ATLAS_CORS_ORIGIN_REGEX", r"^https?://(localhost|127\.0\.0\.1)(:\d+)?$"
)

_public_hits: dict[str, deque[float]] = defaultdict(deque)
_public_hits_lock = asyncio.Lock()
_public_slots = asyncio.Semaphore(PUBLIC_CHAT_CONCURRENCY)


class ChatRequest(BaseModel):
    message: str | None = Field(default=None, max_length=32_000)
    conversation_id: UUID | None = None
    model: str | None = None
    system: str | None = None
    images: list[str] | None = None

    @model_validator(mode="after")
    def _check(self) -> "ChatRequest":
        if not (self.message or "").strip() and not (self.images or []):
            raise ValueError("РќСѓР¶РЅРѕ СѓРєР°Р·Р°С‚СЊ message РёР»Рё images")
        if not (self.message or "").strip() and self.images:
            self.message = "Р¤РѕС‚Рѕ"
        return self


class ChatResponse(BaseModel):
    reply: str
    model: str
    elapsed_ms: int
    conversation_id: UUID | None = None


class PublicMessage(BaseModel):
    role: Literal["user", "assistant"]
    content: str = Field(..., min_length=1, max_length=4_000)


class PublicChatRequest(BaseModel):
    message: str | None = Field(default=None, max_length=PUBLIC_CHAT_MAX_CHARS)
    history: list[PublicMessage] = Field(
        default_factory=list, max_length=PUBLIC_CHAT_HISTORY
    )
    images: list[str] | None = None

    @model_validator(mode="after")
    def _check(self) -> "PublicChatRequest":
        if not (self.message or "").strip() and not (self.images or []):
            raise ValueError("РќСѓР¶РЅРѕ СѓРєР°Р·Р°С‚СЊ message РёР»Рё images")
        if not (self.message or "").strip() and self.images:
            self.message = "Р¤РѕС‚Рѕ"
        return self


class PublicChatResponse(BaseModel):
    reply: str
    model: str
    elapsed_ms: int
    public: bool = True


class ConversationSummary(BaseModel):
    id: UUID
    title: str
    created_at: datetime
    updated_at: datetime
    message_count: int = 0


class MessageOut(BaseModel):
    id: int
    role: str
    content: str
    created_at: datetime


class ConversationDetail(ConversationSummary):
    messages: list[MessageOut] = Field(default_factory=list)


async def require_token(authorization: str | None = Header(default=None)) -> None:
    """РџСЂРѕРІРµСЂСЏРµС‚ Bearer-С‚РѕРєРµРЅ, РµСЃР»Рё ATLAS_API_TOKEN Р·Р°РґР°РЅ."""
    if not API_TOKEN:
        return
    expected = f"Bearer {API_TOKEN}"
    if not authorization or not hmac.compare_digest(authorization, expected):
        raise HTTPException(
            status_code=401,
            detail="Invalid or missing API token",
            headers={"WWW-Authenticate": "Bearer"},
        )


async def connect_db() -> asyncpg.Pool:
    """РџРѕРґРєР»СЋС‡Р°РµС‚СЃСЏ Рє PostgreSQL СЃ СЂРµС‚СЂР°СЏРјРё Рё СЃРѕР·РґР°С‘С‚/РѕР±РЅРѕРІР»СЏРµС‚ СЃС…РµРјСѓ."""
    last_error: Exception | None = None
    for attempt in range(1, 31):
        try:
            pool = await asyncpg.create_pool(DATABASE_URL, min_size=1, max_size=5)
            async with pool.acquire() as conn:
                await conn.execute(
                    """
                    CREATE TABLE IF NOT EXISTS conversations (
                        id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
                        title TEXT NOT NULL DEFAULT 'РќРѕРІС‹Р№ С‡Р°С‚',
                        created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
                        updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
                    )
                    """
                )
                await conn.execute(
                    """
                    CREATE TABLE IF NOT EXISTS messages (
                        id BIGSERIAL PRIMARY KEY,
                        conversation_id UUID REFERENCES conversations(id) ON DELETE CASCADE,
                        role TEXT NOT NULL CHECK (role IN ('user', 'assistant', 'system')),
                        content TEXT NOT NULL,
                        model TEXT,
                        created_at TIMESTAMPTZ NOT NULL DEFAULT now()
                    )
                    """
                )
                await conn.execute(
                    "ALTER TABLE messages ADD COLUMN IF NOT EXISTS conversation_id "
                    "UUID REFERENCES conversations(id) ON DELETE CASCADE"
                )
                await conn.execute(
                    "CREATE INDEX IF NOT EXISTS idx_messages_conversation "
                    "ON messages (conversation_id, created_at, id)"
                )
                await conn.execute(
                    """
                    CREATE TABLE IF NOT EXISTS pairings (
                        id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
                        code TEXT UNIQUE NOT NULL,
                        name1 TEXT NOT NULL DEFAULT '',
                        name2 TEXT,
                        device1 TEXT,
                        device2 TEXT,
                        created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
                        expires_at TIMESTAMPTZ NOT NULL DEFAULT now() + interval '1 minute'
                    )
                    """
                )
                await conn.execute(
                    """
                    CREATE TABLE IF NOT EXISTS clipboard (
                        id INT PRIMARY KEY DEFAULT 1,
                        text TEXT NOT NULL DEFAULT '',
                        updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
                    )
                    """
                )
                await conn.execute(
                    """
                    CREATE TABLE IF NOT EXISTS remote_commands (
                        id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
                        pairing_id UUID REFERENCES pairings(id) ON DELETE CASCADE,
                        from_token TEXT NOT NULL,
                        to_token TEXT NOT NULL,
                        tool TEXT NOT NULL,
                        args TEXT NOT NULL DEFAULT '{}',
                        status TEXT NOT NULL DEFAULT 'pending',
                        result TEXT,
                        created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
                        updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
                    )
                    """
                )
            logger.info("Connected to PostgreSQL")
            return pool
        except Exception as exc:  # noqa: BLE001
            last_error = exc
            logger.warning("PostgreSQL is not ready (attempt %s/30): %s", attempt, exc)
            await asyncio.sleep(min(2 * attempt, 10))
    raise RuntimeError(f"Could not connect to PostgreSQL: {last_error}")


@asynccontextmanager
async def lifespan(app: FastAPI) -> AsyncIterator[None]:
    app.state.pool = await connect_db()
    app.state.http = httpx.AsyncClient(timeout=httpx.Timeout(OLLAMA_TIMEOUT, connect=10.0))
    try:
        yield
    finally:
        await app.state.http.aclose()
        await app.state.pool.close()


app = FastAPI(
    title="Atlas",
    description="Р›РѕРєР°Р»СЊРЅС‹Р№ Р°СЃСЃРёСЃС‚РµРЅС‚: FastAPI + PostgreSQL + Ollama",
    version="0.3.0",
    lifespan=lifespan,
)

app.add_middleware(
    CORSMiddleware,
    allow_origins=CORS_ORIGINS,
    allow_origin_regex=CORS_ORIGIN_REGEX or None,
    allow_credentials=False,
    allow_methods=["GET", "POST", "PUT", "OPTIONS"],
    allow_headers=["Accept", "Authorization", "Content-Type"],
    expose_headers=["Retry-After"],
    max_age=86_400,
)


def _client_ip(request: Request) -> str:
    """IP РєР»РёРµРЅС‚Р° РґР»СЏ Р»РёРјРёС‚Р°.

    Tailscale Funnel РѕС‚РґР°С‘С‚ СЂРµР°Р»СЊРЅС‹Р№ Р°РґСЂРµСЃ РєР»РёРµРЅС‚Р° РєР°Рє Р°РґСЂРµСЃ TCP-СЃРѕРµРґРёРЅРµРЅРёСЏ,
    РїРѕСЌС‚РѕРјСѓ РІ РїРµСЂРІСѓСЋ РѕС‡РµСЂРµРґСЊ РёСЃРїРѕР»СЊР·СѓРµРј РµРіРѕ. X-Forwarded-For С‡РёС‚Р°РµРј С‚РѕР»СЊРєРѕ
    РґР»СЏ Р»РѕРєР°Р»СЊРЅРѕРіРѕ reverse-proxy (loopback), РїСЂРёС‡С‘Рј Р±РµСЂС‘Рј РїРѕСЃР»РµРґРЅРёР№ С…РѕРї вЂ”
    РµРіРѕ РґРѕР±Р°РІР»СЏРµС‚ РґРѕРІРµСЂРµРЅРЅС‹Р№ РїСЂРѕРєСЃРё, Р° РЅРµ РєР»РёРµРЅС‚.
    """
    host = request.client.host if request.client else ""
    if host in {"127.0.0.1", "::1"}:
        forwarded = request.headers.get("x-forwarded-for")
        if forwarded:
            candidate = forwarded.split(",")[-1].strip()
            if candidate:
                return candidate
    return host or "unknown"


async def _check_public_rate(request: Request) -> str:
    if not PUBLIC_CHAT_ENABLED:
        raise HTTPException(status_code=404, detail="Public chat is disabled")
    ip = _client_ip(request)
    now = time.monotonic()
    async with _public_hits_lock:
        hits = _public_hits[ip]
        while hits and now - hits[0] >= PUBLIC_CHAT_WINDOW:
            hits.popleft()
        if len(hits) >= PUBLIC_CHAT_LIMIT:
            retry_after = max(1, int(PUBLIC_CHAT_WINDOW - (now - hits[0])) + 1)
            raise HTTPException(
                status_code=429,
                detail=f"РЎР»РёС€РєРѕРј РјРЅРѕРіРѕ Р·Р°РїСЂРѕСЃРѕРІ. РџРѕРїСЂРѕР±СѓР№С‚Рµ С‡РµСЂРµР· {retry_after} СЃ.",
                headers={"Retry-After": str(retry_after)},
            )
        hits.append(now)
        if len(_public_hits) > 4096:
            for key in [key for key, value in _public_hits.items() if not value]:
                del _public_hits[key]
    return ip


def _public_messages(payload: PublicChatRequest) -> list[dict[str, str]]:
    messages: list[dict[str, str]] = [
        {"role": "system", "content": PUBLIC_SYSTEM_PROMPT}
    ]
    for item in payload.history[-PUBLIC_CHAT_HISTORY:]:
        messages.append({"role": item.role, "content": item.content})
    messages.append({"role": "user", "content": payload.message})
    return messages


async def ensure_conversation(
    conn: asyncpg.Connection,
    conversation_id: UUID | None,
    first_message: str,
) -> UUID:
    if conversation_id is not None:
        exists = await conn.fetchval("SELECT 1 FROM conversations WHERE id = $1", conversation_id)
        if not exists:
            raise HTTPException(status_code=404, detail="Conversation not found")
        return conversation_id

    clean = " ".join(first_message.split())
    title = (clean[:60] + "вЂ¦") if len(clean) > 60 else (clean or "РќРѕРІС‹Р№ С‡Р°С‚")
    new_id = await conn.fetchval(
        "INSERT INTO conversations (title) VALUES ($1) RETURNING id", title
    )
    return new_id


async def add_message(
    conn: asyncpg.Connection,
    conversation_id: UUID,
    role: str,
    content: str,
    model: str | None,
) -> None:
    await conn.execute(
        "INSERT INTO messages (conversation_id, role, content, model) VALUES ($1, $2, $3, $4)",
        conversation_id,
        role,
        content,
        model,
    )
    await conn.execute(
        "UPDATE conversations SET updated_at = now() WHERE id = $1", conversation_id
    )


async def load_history(
    conn: asyncpg.Connection,
    conversation_id: UUID,
    limit: int = HISTORY_MESSAGES,
) -> list[dict[str, str]]:
    rows = await conn.fetch(
        """
        SELECT role, content FROM messages
        WHERE conversation_id = $1
        ORDER BY created_at DESC, id DESC
        LIMIT $2
        """,
        conversation_id,
        limit,
    )
    return [{"role": row["role"], "content": row["content"]} for row in reversed(rows)]


def build_messages(history: list[dict[str, str]], system: str | None) -> list[dict[str, str]]:
    messages: list[dict[str, str]] = []
    if system:
        messages.append({"role": "system", "content": system})
    messages.extend(history)
    return messages


def strip_image_data(img: str) -> str:
    """РЈР±РёСЂР°РµС‚ data:image/...;base64 РїСЂРµС„РёРєСЃ, РµСЃР»Рё РѕРЅ РµСЃС‚СЊ (Ollama Р¶РґС‘С‚ С‡РёСЃС‚С‹Р№ base64)."""
    if img.startswith("data:image") and "," in img:
        return img.split(",", 1)[1]
    return img


def ollama_error_detail(status_code: int, body: str) -> str:
    """РџРѕРЅСЏС‚РЅРѕРµ РѕРїРёСЃР°РЅРёРµ РѕС€РёР±РєРё Ollama (Р±РµР· СЃС‹СЂРѕРіРѕ JSON, РµСЃР»Рё СЌС‚Рѕ РІРѕР·РјРѕР¶РЅРѕ)."""
    text = body[:500]
    try:
        parsed = json.loads(body)
        if isinstance(parsed, dict) and isinstance(parsed.get("error"), str):
            text = parsed["error"]
    except Exception:  # noqa: BLE001
        pass
    low = text.lower()
    if "does not support multimodal" in low or "multimodal" in low:
        return (
            "Р’С‹Р±СЂР°РЅРЅР°СЏ РјРѕРґРµР»СЊ РЅРµ РїРѕРґРґРµСЂР¶РёРІР°РµС‚ РёР·РѕР±СЂР°Р¶РµРЅРёСЏ. "
            "РћС‚РїСЂР°РІСЊС‚Рµ С‚РµРєСЃС‚ РёР»Рё СѓРєР°Р¶РёС‚Рµ РјРѕРґРµР»СЊ СЃРѕ Р·СЂРµРЅРёРµРј."
        )
    return f"Ollama error {status_code}: {text}"


def attach_images(messages: list[dict[str, Any]], images: list[str]) -> None:
    """РџСЂРёРІСЏР·С‹РІР°РµС‚ РёР·РѕР±СЂР°Р¶РµРЅРёСЏ Рє РїРѕСЃР»РµРґРЅРµРјСѓ СЃРѕРѕР±С‰РµРЅРёСЋ (Ollama СЌС‚РѕРіРѕ РѕРєСЂСѓР¶РµРЅРёСЏ РёРіРЅРѕСЂРёСЂСѓРµС‚ top-level images)."""
    if not images:
        return
    imgs = [strip_image_data(i) for i in images]
    if not imgs:
        return
    if messages and isinstance(messages[-1], dict):
        msg = messages[-1]
        msg.setdefault("images", []).extend(imgs)


def sse(event: str, data: dict[str, Any]) -> str:
    return f"event: {event}\ndata: {json.dumps(data, ensure_ascii=False)}\n\n"


@app.get("/", response_class=HTMLResponse)
async def root() -> HTMLResponse:
    """РџСѓР±Р»РёС‡РЅР°СЏ СЃС‚СЂР°РЅРёС†Р°: СЃРєР°С‡РёРІР°РЅРёРµ РєР»РёРµРЅС‚РѕРІ Atlas (Windows / Linux / Android)."""
    apk_ready = bool(APK_SLUG) and os.path.isfile(APK_PATH)
    win_ready = bool(WIN_SLUG) and os.path.isfile(WIN_PATH)
    linux_ready = bool(LINUX_SLUG) and os.path.isfile(LINUX_PATH)
    href = f"/download/{APK_SLUG}/atlas.apk" if apk_ready else "#"
    win_href = f"/download/{WIN_SLUG}/AtlasClient-win64.zip" if win_ready else "#"
    linux_href = (
        f"/download/{LINUX_SLUG}/AtlasClient-linux-x64.tar.gz" if linux_ready else "#"
    )
    apk_size = (
        f"{os.path.getsize(APK_PATH) / (1024 * 1024):.1f} РњР‘" if apk_ready else ""
    )
    win_size = (
        f"{os.path.getsize(WIN_PATH) / (1024 * 1024):.1f} РњР‘" if win_ready else ""
    )
    linux_size = (
        f"{os.path.getsize(LINUX_PATH) / (1024 * 1024):.1f} РњР‘" if linux_ready else ""
    )
    win_button = (
        f'<a class="btn" href="{win_href}">РЎРєР°С‡Р°С‚СЊ РґР»СЏ Windows <span>{win_size}</span></a>'
        if win_ready
        else '<span class="btn btn-off">РЎР±РѕСЂРєР° СЃРєРѕСЂРѕ РїРѕСЏРІРёС‚СЃСЏ</span>'
    )
    linux_button = (
        f'<a class="btn btn-linux" href="{linux_href}">РЎРєР°С‡Р°С‚СЊ РґР»СЏ Linux <span>{linux_size}</span></a>'
        if linux_ready
        else '<span class="btn btn-off">РЎР±РѕСЂРєР° СЃРєРѕСЂРѕ РїРѕСЏРІРёС‚СЃСЏ</span>'
    )
    apk_button = (
        f'<a class="btn btn-android" href="{href}">РЎРєР°С‡Р°С‚СЊ APK <span>{apk_size}</span></a>'
        if apk_ready
        else '<span class="btn btn-off">РЎР±РѕСЂРєР° СЃРєРѕСЂРѕ РїРѕСЏРІРёС‚СЃСЏ</span>'
    )
    html = f"""<!DOCTYPE html>
<html lang="ru">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Atlas вЂ” Р»РѕРєР°Р»СЊРЅС‹Р№ РР-Р°РіРµРЅС‚</title>
<style>
:root {{ --accent: #22d3ee; --accent-soft: #7ee7f4; --text: #eaf0f7; --muted: #8e9aaa; --line: rgba(34, 211, 238, 0.16); --surface: rgba(13, 18, 25, 0.82); }}
* {{ box-sizing: border-box; }}
body {{ margin: 0; min-height: 100vh; font-family: "Segoe UI", system-ui, -apple-system, Arial, sans-serif; color: var(--text); background: #05070b; }}
body::before {{ content: ""; position: fixed; inset: 0; pointer-events: none; background:
  radial-gradient(60% 45% at 20% 10%, rgba(34, 211, 238, 0.16), transparent 65%),
  radial-gradient(55% 45% at 85% 90%, rgba(150, 110, 255, 0.14), transparent 65%),
  linear-gradient(rgba(120, 160, 200, 0.035) 1px, transparent 1px),
  linear-gradient(90deg, rgba(120, 160, 200, 0.035) 1px, transparent 1px);
  background-size: auto, auto, 46px 46px, 46px 46px; }}
.wrap {{ position: relative; max-width: 900px; margin: 0 auto; padding: 44px 22px 56px; }}
header {{ display: flex; align-items: center; justify-content: space-between; gap: 16px; margin-bottom: 26px; }}
.brand {{ display: flex; align-items: center; gap: 14px; }}
.brand b {{ display: block; font-size: 22px; letter-spacing: 3px; }}
.brand small {{ display: block; font-family: Consolas, monospace; font-size: 11px; letter-spacing: 2px; color: var(--muted); }}
.chip {{ font-family: Consolas, monospace; font-size: 11px; color: var(--accent-soft); border: 1px solid var(--line); background: rgba(13, 18, 25, 0.7); padding: 6px 12px; border-radius: 999px; white-space: nowrap; }}
.hero {{ text-align: center; margin-bottom: 30px; }}
.atlas-orb {{ position: relative; width: 168px; height: 168px; margin: 0 auto 6px; animation: orbpulse 3.4s ease-in-out infinite; filter: drop-shadow(0 0 26px rgba(34, 211, 238, 0.35)); }}
.atlas-orb svg {{ position: absolute; inset: 0; width: 100%; height: 100%; overflow: visible; fill: none; stroke: #22d3ee; }}
.atlas-orb g {{ transform-origin: 75px 75px; will-change: transform; }}
.r1 {{ animation: rot 120s linear infinite; }}
.r2 {{ animation: rot 40s linear infinite reverse; }}
.r3 {{ animation: rot 70s linear infinite; }}
.r4 {{ animation: rot 22s linear infinite reverse; }}
.r5 {{ animation: rot 30s linear infinite; }}
@keyframes rot {{ to {{ transform: rotate(360deg); }} }}
@keyframes orbpulse {{ 0%, 100% {{ opacity: 0.85; transform: scale(0.985); }} 50% {{ opacity: 1; transform: scale(1.015); }} }}
h1 {{ margin: 0; font-size: clamp(38px, 7vw, 58px); letter-spacing: 1px; }}
.lead {{ max-width: 560px; margin: 12px auto 0; color: var(--muted); font-size: 17px; line-height: 1.5; }}
.pills {{ display: flex; flex-wrap: wrap; justify-content: center; gap: 8px; margin-top: 18px; }}
.pill {{ display: inline-flex; align-items: center; gap: 7px; font-size: 12.5px; color: #b9c6d6; border: 1px solid rgba(38, 52, 68, 0.9); background: rgba(13, 18, 25, 0.8); padding: 6px 12px; border-radius: 999px; }}
.pill i {{ width: 6px; height: 6px; border-radius: 50%; background: var(--accent); display: inline-block; }}
.cards {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(258px, 1fr)); gap: 16px; margin-top: 28px; }}
.card {{ position: relative; border: 1px solid rgba(38, 52, 68, 0.95); border-radius: 18px; background: var(--surface); padding: 22px 20px 20px; overflow: hidden; display: flex; flex-direction: column; }}
.card::before {{ content: ""; position: absolute; left: 0; right: 0; top: 0; height: 2px; background: linear-gradient(90deg, var(--accent), rgba(150, 110, 255, 0.8)); opacity: 0.85; }}
.card.win {{ border-color: rgba(34, 211, 238, 0.38); box-shadow: 0 18px 50px -28px rgba(34, 211, 238, 0.55); }}
.card.linux {{ border-color: rgba(140, 92, 255, 0.42); box-shadow: 0 18px 50px -28px rgba(140, 92, 255, 0.6); }}
.card.linux li::before {{ color: #b79bff; }}
.btn-linux {{ background: linear-gradient(90deg, #7ee7f4, #b79bff); }}
.btn-linux:hover {{ background: linear-gradient(90deg, #a5f0fa, #cbb8ff); box-shadow: 0 10px 30px -10px rgba(140, 92, 255, 0.65); }}
.card.win .btn, .card.linux .btn, .card .btn-off {{ margin-top: auto; }}
.card-head {{ display: flex; align-items: center; justify-content: space-between; gap: 10px; margin-bottom: 8px; }}
.card h2 {{ margin: 0; font-size: 20px; }}
.ver {{ font-family: Consolas, monospace; font-size: 11px; color: var(--accent-soft); background: rgba(34, 211, 238, 0.1); border: 1px solid rgba(34, 211, 238, 0.32); border-radius: 8px; padding: 3px 8px; }}
.card p {{ margin: 0 0 12px; color: var(--muted); font-size: 14px; line-height: 1.5; }}
.card ul {{ list-style: none; margin: 0 0 18px; padding: 0; display: grid; gap: 7px; }}
.card li {{ font-size: 13.5px; color: #c7d2df; padding-left: 20px; position: relative; }}
.card li::before {{ content: "вњ“"; position: absolute; left: 0; top: 0; color: var(--accent); font-weight: 700; }}
.btn {{ display: flex; align-items: center; justify-content: center; gap: 10px; width: 100%; padding: 14px 18px; border-radius: 12px; background: var(--accent); color: #05121a; font-weight: 700; font-size: 15.5px; text-decoration: none; transition: transform 0.15s ease, background 0.15s ease, box-shadow 0.15s ease; box-shadow: 0 0 0 0 rgba(34, 211, 238, 0.45); }}
.btn span {{ font-family: Consolas, monospace; font-weight: 400; font-size: 12px; opacity: 0.75; }}
.btn:hover {{ background: var(--accent-soft); transform: translateY(-1px); box-shadow: 0 10px 30px -10px rgba(34, 211, 238, 0.65); }}
.btn-android {{ background: #7ee7f4; }}
.btn-off {{ background: rgba(23, 32, 44, 0.9); color: var(--muted); box-shadow: none; cursor: default; }}
footer {{ margin-top: 34px; text-align: center; color: #5a6676; font-size: 12.5px; line-height: 1.6; }}
footer code {{ font-family: Consolas, monospace; color: #7a8ba1; }}
@media (max-width: 520px) {{ .wrap {{ padding-top: 28px; }} header {{ margin-bottom: 18px; }} }}
</style>
</head>
<body>
<div class="wrap">
  <header>
    <div class="brand">
      <b>ATLAS</b>
      <small>AI AGENT</small>
    </div>
    <span class="chip">РЅР° РІР°С€РµРј СЃРµСЂРІРµСЂРµ В· Ollama</span>
  </header>

  <section class="hero">
    <div class="atlas-orb" aria-hidden="true">
      <svg viewBox="0 0 150 150">
        <g class="r1"><circle cx="75" cy="75" r="72" stroke-width="3" stroke-dasharray="1 6" opacity="0.6"/></g>
        <g class="r1"><circle cx="75" cy="75" r="72" stroke-width="16" stroke-dasharray="2 40"/></g>
        <g class="r2"><circle cx="75" cy="75" r="60" stroke-width="2.5" stroke-dasharray="290 70"/></g>
        <g class="r3"><circle cx="75" cy="75" r="52" stroke-width="7" stroke-dasharray="38 13" opacity="0.3"/></g>
        <g class="r4"><circle cx="75" cy="75" r="44" stroke-width="1.5" stroke-dasharray="210 230"/></g>
        <g class="r5"><circle cx="75" cy="75" r="36" stroke-width="3" stroke-dasharray="60 120" opacity="0.8"/></g>
        <circle cx="75" cy="75" r="28" stroke-width="1" opacity="0.5"/>
        <g class="r5"><circle cx="75" cy="75" r="44" stroke-width="4" stroke-dasharray="90 640"/></g>
        <circle cx="75" cy="75" r="9" fill="#67e8f9" stroke="none"/>
      </svg>
    </div>
    <h1>Atlas</h1>
    <p class="lead">Р›РѕРєР°Р»СЊРЅС‹Р№ РР-Р°РіРµРЅС‚, РєРѕС‚РѕСЂС‹Р№ СЂР°Р±РѕС‚Р°РµС‚ РЅР° РІР°С€РµРј СЃРµСЂРІРµСЂРµ. РћС‚РІРµС‡Р°РµС‚ РЅР° СЂСѓСЃСЃРєРѕРј, РїРёС€РµС‚ РєРѕРґ, С‡РёС‚Р°РµС‚ С„РѕС‚Рѕ Рё РІС‹РїРѕР»РЅСЏРµС‚ Р·Р°РґР°С‡Рё РЅР° РєРѕРјРїСЊСЋС‚РµСЂРµ вЂ” С‚РѕР»СЊРєРѕ СЃ РІР°С€РµРіРѕ РїРѕРґС‚РІРµСЂР¶РґРµРЅРёСЏ.</p>
    <div class="pills">
      <span class="pill"><i></i>РџРѕС‚РѕРєРѕРІС‹Рµ РѕС‚РІРµС‚С‹</span>
      <span class="pill"><i></i>Markdown Рё РєРѕРґ</span>
      <span class="pill"><i></i>Р РµР¶РёРј Р°РіРµРЅС‚Р°</span>
      <span class="pill"><i></i>РР·РѕР±СЂР°Р¶РµРЅРёСЏ</span>
    </div>
  </section>

  <section class="cards">
    <article class="card win">
      <div class="card-head">
        <h2>Р”Р»СЏ Windows</h2>
        <span class="ver">v{WIN_VERSION}</span>
      </div>
      <p>РќР°С‚РёРІРЅС‹Р№ РґРµСЃРєС‚РѕРїРЅС‹Р№ РєР»РёРµРЅС‚: С‚С‘РјРЅС‹Р№ HUD, Р°РіРµРЅС‚РЅС‹Р№ СЂРµР¶РёРј Рё СЂР°Р±РѕС‚Р° СЃ С„Р°Р№Р»Р°РјРё.</p>
      <ul>
        <li>PowerShell, С„Р°Р№Р»С‹ Рё РїР°РїРєРё, СЃРІРµРґРµРЅРёСЏ Рѕ СЃРёСЃС‚РµРјРµ</li>
        <li>РћРїР°СЃРЅС‹Рµ РґРµР№СЃС‚РІРёСЏ вЂ” С‚РѕР»СЊРєРѕ РїРѕСЃР»Рµ РїРѕРґС‚РІРµСЂР¶РґРµРЅРёСЏ</li>
        <li>РљРЅРѕРїРєР° В«РЎС‚РѕРїВ», РІС‹Р±РѕСЂ СЂР°Р±РѕС‡РµР№ РїР°РїРєРё, РёСЃС‚РѕСЂРёСЏ РґРёР°Р»РѕРіРѕРІ</li>
        <li>Р­РєСЃРїРѕСЂС‚ РІ Markdown Рё РІР»РѕР¶РµРЅРёСЏ-РёР·РѕР±СЂР°Р¶РµРЅРёСЏ</li>
      </ul>
      {win_button}
    </article>
    <article class="card linux">
      <div class="card-head">
        <h2>Р”Р»СЏ Linux</h2>
        <span class="ver">v{LINUX_VERSION}</span>
      </div>
      <p>РўРѕС‚ Р¶Рµ РЅР°С‚РёРІРЅС‹Р№ РєР»РёРµРЅС‚ РґР»СЏ Linux x86_64: С‚С‘РјРЅС‹Р№ HUD Рё Р°РіРµРЅС‚РЅС‹Р№ СЂРµР¶РёРј СЃ bash.</p>
      <ul>
        <li>РљРѕРјР°РЅРґС‹ bash, С„Р°Р№Р»С‹ Рё РїР°РїРєРё, СЃРІРµРґРµРЅРёСЏ Рѕ СЃРёСЃС‚РµРјРµ</li>
        <li>Р”РёР°Р»РѕРіРё РїРѕРґС‚РІРµСЂР¶РґРµРЅРёСЏ Рё РєРЅРѕРїРєР° В«РЎС‚РѕРїВ»</li>
        <li>РЁСЂРёС„С‚С‹ РІСЃС‚СЂРѕРµРЅС‹ вЂ” РЅРµ РЅСѓР¶РЅС‹ СЃРёСЃС‚РµРјРЅС‹Рµ</li>
        <li>РђСЂС…РёРІ tar.gz: СЂР°СЃРїР°РєСѓР№С‚Рµ Рё Р·Р°РїСѓСЃС‚РёС‚Рµ <code>./AtlasClient</code></li>
      </ul>
      {linux_button}
    </article>
    <article class="card">
      <div class="card-head">
        <h2>Р”Р»СЏ Android</h2>
        <span class="ver">v{APP_VERSION}</span>
      </div>
      <p>РњРѕР±РёР»СЊРЅС‹Р№ РєР»РёРµРЅС‚ Atlas: РѕС‚РІРµС‚С‹ СЃРµСЂРІРµСЂР°, С„РѕС‚Рѕ Рё РіРѕР»РѕСЃРѕРІРѕР№ РІРІРѕРґ РЅР° С‚РµР»РµС„РѕРЅРµ.</p>
      <ul>
        <li>Р¤РѕС‚Рѕ РёР· РіР°Р»РµСЂРµРё Рё РєР°РјРµСЂС‹: РґРѕ 4 СЃРЅРёРјРєРѕРІ Рє СЃРѕРѕР±С‰РµРЅРёСЋ</li>
        <li>РџСЂРµРІСЊСЋ РІ РєРѕРјРїРѕР·РµСЂРµ Рё РІ СЃРѕРѕР±С‰РµРЅРёРё, РїСЂРѕСЃРјРѕС‚СЂ РЅР° РІРµСЃСЊ СЌРєСЂР°РЅ</li>
        <li>Р“РѕР»РѕСЃРѕРІРѕР№ РІРІРѕРґ, РёСЃС‚РѕСЂРёСЏ РґРёР°Р»РѕРіРѕРІ, РІС‹Р±РѕСЂ РјРѕРґРµР»Рё</li>
        <li>РђРІС‚РѕРѕР±РЅРѕРІР»РµРЅРёРµ РїСЂРёР»РѕР¶РµРЅРёСЏ</li>
      </ul>
      {apk_button}
    </article>
  </section>

  <footer>
    Atlas СЂР°Р±РѕС‚Р°РµС‚ РЅР° РІР°С€РµРј СЃРµСЂРІРµСЂРµ: <code>FastAPI В· Ollama В· PostgreSQL</code><br>
    Windows Рё Linux вЂ” РІ Р°СЂС…РёРІРµ РІРјРµСЃС‚Рµ СЃ РєРѕРЅС„РёРіСѓСЂР°С†РёРµР№ Рё РёРЅСЃС‚СЂСѓРєС†РёРµР№; Android вЂ” APK СЃ Р°РІС‚РѕРѕР±РЅРѕРІР»РµРЅРёРµРј.
  </footer>
</div>
</body>
</html>"""
    return HTMLResponse(content=html.encode())


@app.get("/health")
async def health(request: Request) -> JSONResponse:
    db_ok = False
    ollama_ok = False
    model_ready = False
    db_error: str | None = None
    ollama_error: str | None = None

    try:
        async with request.app.state.pool.acquire() as conn:
            await conn.fetchval("SELECT 1")
        db_ok = True
    except Exception as exc:  # noqa: BLE001
        db_error = str(exc)

    try:
        response = await request.app.state.http.get(f"{OLLAMA_URL}/api/tags", timeout=5.0)
        response.raise_for_status()
        models = response.json().get("models", [])
        names = {item.get("name") for item in models}
        base = OLLAMA_MODEL.split(":")[0]
        model_ready = OLLAMA_MODEL in names or any(
            name and name.split(":")[0] == base for name in names
        )
        ollama_ok = True
    except Exception as exc:  # noqa: BLE001
        ollama_error = str(exc)

    status = "ok" if db_ok and ollama_ok else "degraded"
    payload = {
        "status": status,
        "database": {"ok": db_ok, "error": db_error},
        "ollama": {
            "ok": ollama_ok,
            "model": OLLAMA_MODEL,
            "model_ready": model_ready,
            "error": ollama_error,
        },
    }
    return JSONResponse(payload, status_code=200 if status == "ok" else 503)


@app.get("/api/version", include_in_schema=False)
async def app_version(request: Request) -> JSONResponse:
    """РџСѓР±Р»РёС‡РЅР°СЏ РёРЅС„РѕСЂРјР°С†РёСЏ РґР»СЏ Р°РІС‚РѕР·Р°РїСѓСЃРєР° РѕР±РЅРѕРІР»РµРЅРёСЏ APK.

    РџРѕР·РІРѕР»СЏРµС‚ РїСЂРёР»РѕР¶РµРЅРёСЋ СЃСЂР°РІРЅРёС‚СЊ СЃРІРѕСЋ РІРµСЂСЃРёСЋ Рё СЃРєР°С‡Р°С‚СЊ РЅРѕРІС‹Р№ APK.
    """
    if not APK_SLUG or not os.path.isfile(APK_PATH):
        raise HTTPException(status_code=404, detail="APK is not built yet")
    digest = hashlib.sha256()
    with open(APK_PATH, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            digest.update(chunk)
    scope = request.scope
    host = request.headers.get("host")
    if not host:
        host = f"{scope['server'][0]}:{scope['server'][1]}"
    base = f"{request.url.scheme}://{host}/"
    payload = {
        "version": APP_VERSION,
        "apk_url": f"{base}download/{APK_SLUG}/atlas.apk",
        "sha256": digest.hexdigest(),
        "size": os.path.getsize(APK_PATH),
    }
    if WIN_SLUG and os.path.isfile(WIN_PATH):
        payload.update(
            {
                "windows_version": WIN_VERSION,
                "windows_url": f"{base}download/{WIN_SLUG}/AtlasClient-win64.zip",
                "windows_sha256": _sha256_file(WIN_PATH),
                "windows_size": os.path.getsize(WIN_PATH),
            }
        )
    if LINUX_SLUG and os.path.isfile(LINUX_PATH):
        payload.update(
            {
                "linux_version": LINUX_VERSION,
                "linux_url": f"{base}download/{LINUX_SLUG}/AtlasClient-linux-x64.tar.gz",
                "linux_sha256": _sha256_file(LINUX_PATH),
                "linux_size": os.path.getsize(LINUX_PATH),
            }
        )
    return JSONResponse(payload)


class PairingStartRequest(BaseModel):
    nickname: str


class PairingCompleteRequest(BaseModel):
    code: str
    nickname: str | None = None


class ClipboardRequest(BaseModel):
    text: str


def _new_pairing_code() -> str:
    return "".join(secrets.choice("0123456789") for _ in range(6))


def _token_from_request(authorization: str | None) -> str | None:
    if not authorization or not authorization.startswith("Bearer "):
        return None
    return authorization[len("Bearer "):]


@app.post("/pairing/start")
async def pairing_start(
    payload: PairingStartRequest,
    request: Request,
    authorization: str | None = Header(default=None),
    _: None = Depends(require_token),
) -> dict:
    nickname = payload.nickname.strip()[:40] or "Device"
    my_token = _token_from_request(authorization)
    if my_token is None:
        raise HTTPException(status_code=401, detail="Token not found")
    async with request.app.state.pool.acquire() as conn:
        while True:
            code = _new_pairing_code()
            try:
                await conn.execute(
                    "INSERT INTO pairings (code, name1, device1) VALUES ($1, $2, $3)",
                    code, nickname, my_token,
                )
                break
            except asyncpg.UniqueViolationError:
                continue
    return {"code": code, "expires_in": 60, "nickname": nickname}


@app.post("/pairing/complete")
async def pairing_complete(
    payload: PairingCompleteRequest,
    request: Request,
    authorization: str | None = Header(default=None),
    _: None = Depends(require_token),
) -> dict:
    code = payload.code.strip()
    async with request.app.state.pool.acquire() as conn:
        row = await conn.fetchrow("SELECT * FROM pairings WHERE code = $1", code)
        if row is None:
            raise HTTPException(status_code=404, detail="Code not found")
        if row["expires_at"] < datetime.now(row["expires_at"].tzinfo):
            raise HTTPException(status_code=410, detail="Code expired")
        if row["device2"] is not None:
            raise HTTPException(status_code=409, detail="Pairing already created")
        my_token = _token_from_request(authorization)
        if my_token is None:
            raise HTTPException(status_code=401, detail="Token not found")
        nickname = (payload.nickname or "Phone").strip()[:40] or "Phone"
        await conn.execute(
            "UPDATE pairings SET device2=$1, name2=$2 WHERE id=$3",
            my_token, nickname, row["id"],
        )
    return {"paired": True, "with": row["name1"]}


@app.get("/pairings")
async def list_pairings(
    request: Request,
    authorization: str | None = Header(default=None),
    _: None = Depends(require_token),
) -> list[dict]:
    """РЎРїРёСЃРѕРє РїР°СЂ, РІ РєРѕС‚РѕСЂС‹С… СѓС‡Р°СЃС‚РІСѓРµС‚ С‚РµРєСѓС‰РёР№ С‚РѕРєРµРЅ."""
    my_token = _token_from_request(authorization)
    if my_token is None:
        raise HTTPException(status_code=401, detail="РўРѕРєРµРЅ РЅРµ РЅР°Р№РґРµРЅ")
    async with request.app.state.pool.acquire() as conn:
        rows = await conn.fetch(
            "SELECT * FROM pairings WHERE device1=$1 OR device2=$1 ORDER BY created_at",
            my_token,
        )
    out = []
    for row in rows:
        if row["device1"] == my_token:
            other = row["name2"] or "РЈСЃС‚СЂРѕР№СЃС‚РІРѕ"
        else:
            other = row["name1"] or "РЈСЃС‚СЂРѕР№СЃС‚РІРѕ"
        out.append({"id": str(row["id"]), "with": other, "code": row["code"]})
    return out


@app.delete("/pairing/{pairing_id}")
async def delete_pairing(
    pairing_id: str,
    request: Request,
    authorization: str | None = Header(default=None),
    _: None = Depends(require_token),
) -> Response:
    my_token = _token_from_request(authorization)
    if my_token is None:
        raise HTTPException(status_code=401, detail="РўРѕРєРµРЅ РЅРµ РЅР°Р№РґРµРЅ")
    async with request.app.state.pool.acquire() as conn:
        row = await conn.fetchrow("SELECT * FROM pairings WHERE id=$1", pairing_id)
        if row is None or (row["device1"] != my_token and row["device2"] != my_token):
            raise HTTPException(status_code=404, detail="РџР°СЂР° РЅРµ РЅР°Р№РґРµРЅР°")
        await conn.execute("DELETE FROM pairings WHERE id=$1", pairing_id)
    return Response(status_code=204)




class RemoteExecRequest(BaseModel):
    pairing_id: str
    tool: str
    args: dict | None = None


class RemoteResultRequest(BaseModel):
    command_id: str
    status: str = "ok"
    result: str = ""


@app.post("/remote/exec")
async def remote_exec(
    payload: RemoteExecRequest,
    request: Request,
    authorization: str | None = Header(default=None),
    _: None = Depends(require_token),
) -> dict:
    my_token = _token_from_request(authorization)
    if my_token is None:
        raise HTTPException(status_code=401, detail="Token not found")
    async with request.app.state.pool.acquire() as conn:
        row = await conn.fetchrow("SELECT * FROM pairings WHERE id=$1", payload.pairing_id)
        if row is None or (row["device1"] != my_token and row["device2"] != my_token):
            raise HTTPException(status_code=404, detail="Pairing not found")
        if row["device1"] == my_token:
            to_token = row["device2"]
        else:
            to_token = row["device1"]
        if not to_token:
            raise HTTPException(status_code=409, detail="Peer not connected")
        cmd_id = await conn.fetchval(
            """
            INSERT INTO remote_commands (pairing_id, from_token, to_token, tool, args)
            VALUES ($1,$2,$3,$4,$5) RETURNING id
            """,
            row["id"], my_token, to_token, payload.tool.strip()[:80], json.dumps(payload.args or {}, ensure_ascii=False),
        )
    return {"id": str(cmd_id), "status": "pending"}


@app.get("/remote/pending")
async def remote_pending(
    request: Request,
    authorization: str | None = Header(default=None),
    _: None = Depends(require_token),
) -> list[dict]:
    my_token = _token_from_request(authorization)
    if my_token is None:
        raise HTTPException(status_code=401, detail="Token not found")
    async with request.app.state.pool.acquire() as conn:
        rows = await conn.fetch(
            """
            SELECT id, pairing_id, tool, args, status, result, created_at
            FROM remote_commands
            WHERE to_token=$1 AND status='pending'
            ORDER BY created_at ASC LIMIT 20
            """,
            my_token,
        )
    return [dict(r, id=str(r["id"]), pairing_id=str(r["pairing_id"])) for r in rows]


@app.get("/remote/result/{command_id}")
async def remote_result(
    command_id: UUID,
    request: Request,
    authorization: str | None = Header(default=None),
    _: None = Depends(require_token),
) -> dict:
    my_token = _token_from_request(authorization)
    if my_token is None:
        raise HTTPException(status_code=401, detail="Token not found")
    async with request.app.state.pool.acquire() as conn:
        row = await conn.fetchrow(
            "SELECT * FROM remote_commands WHERE id=$1 AND (from_token=$2 OR to_token=$2)",
            str(command_id), my_token,
        )
    if row is None:
        raise HTTPException(status_code=404, detail="Not found")
    return {"id": str(row["id"]), "status": row["status"], "result": row["result"], "tool": row["tool"]}


@app.post("/remote/result")
async def remote_post_result(
    payload: RemoteResultRequest,
    request: Request,
    authorization: str | None = Header(default=None),
    _: None = Depends(require_token),
) -> dict:
    my_token = _token_from_request(authorization)
    if my_token is None:
        raise HTTPException(status_code=401, detail="Token not found")
    async with request.app.state.pool.acquire() as conn:
        row = await conn.fetchrow(
            "SELECT * FROM remote_commands WHERE id=$1 AND to_token=$2",
            str(payload.command_id), my_token,
        )
        if row is None:
            raise HTTPException(status_code=404, detail="Not found")
        await conn.execute(
            "UPDATE remote_commands SET status=$1, result=$2, updated_at=now() WHERE id=$3",
            payload.status[:20], payload.result[:20000], str(payload.command_id),
        )
    return {"ok": True}
@app.put("/clipboard")
async def set_clipboard(
    payload: ClipboardRequest,
    request: Request,
    _: None = Depends(require_token),
) -> dict:
    async with request.app.state.pool.acquire() as conn:
        await conn.execute(
            """
            INSERT INTO clipboard (id, text) VALUES (1, $1)
            ON CONFLICT (id) DO UPDATE SET text=$2, updated_at=now()
            """,
            payload.text,
            payload.text,
        )
    return {"ok": True}


@app.get("/clipboard")
async def get_clipboard(
    request: Request,
    _: None = Depends(require_token),
) -> dict:
    async with request.app.state.pool.acquire() as conn:
        row = await conn.fetchrow("SELECT text FROM clipboard WHERE id = 1")
    return {"text": (row["text"] if row else "")}


@app.get("/conversations", response_model=list[ConversationSummary])
async def list_conversations(
    request: Request, _: None = Depends(require_token)
) -> list[ConversationSummary]:
    async with request.app.state.pool.acquire() as conn:
        rows = await conn.fetch(
            """
            SELECT c.id, c.title, c.created_at, c.updated_at, count(m.id) AS message_count
            FROM conversations c
            LEFT JOIN messages m ON m.conversation_id = c.id
            GROUP BY c.id
            ORDER BY c.updated_at DESC
            LIMIT 100
            """
        )
    return [ConversationSummary(**dict(row)) for row in rows]


@app.get("/conversations/{conversation_id}", response_model=ConversationDetail)
async def get_conversation(
    conversation_id: UUID, request: Request, _: None = Depends(require_token)
) -> ConversationDetail:
    async with request.app.state.pool.acquire() as conn:
        row = await conn.fetchrow(
            "SELECT id, title, created_at, updated_at FROM conversations WHERE id = $1",
            conversation_id,
        )
        if row is None:
            raise HTTPException(status_code=404, detail="Conversation not found")
        messages = await conn.fetch(
            """
            SELECT id, role, content, created_at FROM messages
            WHERE conversation_id = $1
            ORDER BY created_at, id
            """,
            conversation_id,
        )
    return ConversationDetail(
        **dict(row),
        message_count=len(messages),
        messages=[MessageOut(**dict(message)) for message in messages],
    )


@app.delete("/conversations/{conversation_id}", status_code=204)
async def delete_conversation(
    conversation_id: UUID, request: Request, _: None = Depends(require_token)
) -> Response:
    async with request.app.state.pool.acquire() as conn:
        deleted = await conn.fetchval(
            "DELETE FROM conversations WHERE id = $1 RETURNING id", conversation_id
        )
    if deleted is None:
        raise HTTPException(status_code=404, detail="Conversation not found")
    return Response(status_code=204)


@app.post("/chat", response_model=ChatResponse, dependencies=[Depends(require_token)])
async def chat(payload: ChatRequest, request: Request) -> ChatResponse:
    # Р¤РѕС‚Рѕ СЂР°СЃРїРѕР·РЅР°С‘С‚ С‚РѕР»СЊРєРѕ РјРѕРґРµР»СЊ СЃРѕ Р·СЂРµРЅРёРµРј, РїРѕСЌС‚РѕРјСѓ РїСЂРё РЅР°Р»РёС‡РёРё images РѕРЅР°
    # РІР°Р¶РЅРµРµ РІС‹Р±СЂР°РЅРЅРѕР№ РїРѕР»СЊР·РѕРІР°С‚РµР»РµРј С‚РµРєСЃС‚РѕРІРѕР№ РјРѕРґРµР»Рё.
    model = OLLAMA_VISION_MODEL if payload.images else (payload.model or OLLAMA_MODEL)
    system = payload.system if payload.system is not None else SYSTEM_PROMPT

    async with request.app.state.pool.acquire() as conn:
        conversation_id = await ensure_conversation(
            conn, payload.conversation_id, payload.message
        )
        await add_message(conn, conversation_id, "user", payload.message, model)
        history = await load_history(conn, conversation_id)

    messages = build_messages(history, system)
    attach_images(messages, payload.images or [])

    started = time.perf_counter()
    try:
        response = await request.app.state.http.post(
            f"{OLLAMA_URL}/api/chat",
            json={
                "model": model,
                "messages": messages,
                "stream": False,
            },
        )
    except httpx.TimeoutException as exc:
        raise HTTPException(status_code=504, detail=f"Ollama timeout: {exc}") from exc
    except httpx.HTTPError as exc:
        raise HTTPException(status_code=502, detail=f"Ollama is unavailable: {exc}") from exc

    if response.status_code >= 400:
        raise HTTPException(
            status_code=502,
            detail=ollama_error_detail(response.status_code, response.text),
        )

    data = response.json()
    reply = (data.get("message") or {}).get("content", "").strip()
    if not reply:
        raise HTTPException(status_code=502, detail="Ollama returned an empty answer")

    elapsed_ms = int((time.perf_counter() - started) * 1000)

    try:
        async with request.app.state.pool.acquire() as conn:
            await add_message(conn, conversation_id, "assistant", reply, model)
    except Exception:  # noqa: BLE001
        logger.exception("Failed to store assistant message")

    return ChatResponse(
        reply=reply,
        model=model,
        elapsed_ms=elapsed_ms,
        conversation_id=conversation_id,
    )


@app.post("/chat/stream", dependencies=[Depends(require_token)])
async def chat_stream(payload: ChatRequest, request: Request) -> StreamingResponse:
    # Р¤РѕС‚Рѕ СЂР°СЃРїРѕР·РЅР°С‘С‚ С‚РѕР»СЊРєРѕ РјРѕРґРµР»СЊ СЃРѕ Р·СЂРµРЅРёРµРј, РїРѕСЌС‚РѕРјСѓ РїСЂРё РЅР°Р»РёС‡РёРё images РѕРЅР°
    # РІР°Р¶РЅРµРµ РІС‹Р±СЂР°РЅРЅРѕР№ РїРѕР»СЊР·РѕРІР°С‚РµР»РµРј С‚РµРєСЃС‚РѕРІРѕР№ РјРѕРґРµР»Рё.
    model = OLLAMA_VISION_MODEL if payload.images else (payload.model or OLLAMA_MODEL)
    system = payload.system if payload.system is not None else SYSTEM_PROMPT

    async with request.app.state.pool.acquire() as conn:
        conversation_id = await ensure_conversation(
            conn, payload.conversation_id, payload.message
        )
        await add_message(conn, conversation_id, "user", payload.message, model)
        history = await load_history(conn, conversation_id)

    messages = build_messages(history, system)
    attach_images(messages, payload.images or [])
    pool = request.app.state.pool
    http = request.app.state.http

    async def event_stream() -> AsyncIterator[str]:
        started = time.perf_counter()
        full: list[str] = []
        yield sse(
            "meta",
            {"conversation_id": str(conversation_id), "model": model},
        )

        try:
            async with http.stream(
                "POST",
                f"{OLLAMA_URL}/api/chat",
                json={
                    "model": model,
                    "messages": messages,
                    "stream": True,
                    },
            ) as response:
                if response.status_code >= 400:
                    body = (await response.aread()).decode("utf-8", "replace")
                    yield sse("error", {"detail": ollama_error_detail(response.status_code, body)})
                    return

                async for line in response.aiter_lines():
                    line = line.strip()
                    if not line:
                        continue
                    try:
                        chunk = json.loads(line)
                    except json.JSONDecodeError:
                        continue
                    if chunk.get("error"):
                        yield sse("error", {"detail": str(chunk["error"])})
                        return
                    piece = (chunk.get("message") or {}).get("content", "")
                    if piece:
                        full.append(piece)
                        yield sse("token", {"token": piece})
                    if chunk.get("done"):
                        break
        except httpx.TimeoutException as exc:
            yield sse("error", {"detail": f"Ollama timeout: {exc}"})
            return
        except httpx.HTTPError as exc:
            yield sse("error", {"detail": f"Ollama is unavailable: {exc}"})
            return
        except asyncio.CancelledError:
            logger.info("Client disconnected from chat stream")
            raise

        reply = "".join(full).strip()
        if not reply:
            yield sse("error", {"detail": "Ollama returned an empty answer"})
            return

        try:
            async with pool.acquire() as conn:
                await add_message(conn, conversation_id, "assistant", reply, model)
        except Exception as exc:  # noqa: BLE001
            logger.exception("Failed to store assistant message")
            yield sse("error", {"detail": f"Could not save answer: {exc}"})
            return

        elapsed_ms = int((time.perf_counter() - started) * 1000)
        yield sse(
            "done",
            {
                "conversation_id": str(conversation_id),
                "elapsed_ms": elapsed_ms,
            },
        )

    return StreamingResponse(
        event_stream(),
        media_type="text/event-stream",
        headers={
            "Cache-Control": "no-cache",
            "Connection": "keep-alive",
            "X-Accel-Buffering": "no",
        },
    )


@app.post("/public/chat", response_model=PublicChatResponse)
async def public_chat(payload: PublicChatRequest, request: Request) -> PublicChatResponse:
    """РџСѓР±Р»РёС‡РЅС‹Р№ РґРµРјРѕ-С‡Р°С‚ Р±РµР· С‚РѕРєРµРЅР° (РґР»СЏ СЃР°Р№С‚Р°-РїРѕСЂС‚С„РѕР»РёРѕ). Р‘РµР· РёСЃС‚РѕСЂРёРё РІ Р‘Р”."""
    await _check_public_rate(request)
    model = OLLAMA_VISION_MODEL if payload.images else OLLAMA_MODEL
    started = time.perf_counter()

    messages = _public_messages(payload)
    attach_images(messages, payload.images or [])
    async with _public_slots:
        try:
            response = await request.app.state.http.post(
                f"{OLLAMA_URL}/api/chat",
                json={
                    "model": model,
                    "messages": messages,
                    "stream": False,
                    "options": {
                        "num_predict": PUBLIC_CHAT_MAX_TOKENS,
                        "temperature": 0.2,
                    },
                },
            )
        except httpx.TimeoutException as exc:
            raise HTTPException(status_code=504, detail=f"Ollama timeout: {exc}") from exc
        except httpx.HTTPError as exc:
            raise HTTPException(
                status_code=502, detail=f"Ollama is unavailable: {exc}"
            ) from exc

    if response.status_code >= 400:
        raise HTTPException(
            status_code=502,
            detail=f"Ollama error {response.status_code}: {response.text[:500]}",
        )

    data = response.json()
    reply = ((data.get("message") or {}).get("content") or "").strip()
    if not reply:
        raise HTTPException(status_code=502, detail="Ollama returned an empty answer")

    return PublicChatResponse(
        reply=reply,
        model=model,
        elapsed_ms=int((time.perf_counter() - started) * 1000),
    )


@app.post("/public/chat/stream")
async def public_chat_stream(
    payload: PublicChatRequest, request: Request
) -> StreamingResponse:
    """РџСѓР±Р»РёС‡РЅС‹Р№ SSE-СЃС‚СЂРёРј Р±РµР· С‚РѕРєРµРЅР°. Р›РёРјРёС‚С‹ С‚Рµ Р¶Рµ, С‡С‚Рѕ Сѓ /public/chat."""
    await _check_public_rate(request)
    model = OLLAMA_VISION_MODEL if payload.images else OLLAMA_MODEL
    http = request.app.state.http
    messages = _public_messages(payload)
    attach_images(messages, payload.images or [])
    started = time.perf_counter()

    async def event_stream() -> AsyncIterator[str]:
        yield sse("meta", {"conversation_id": None, "model": model})
        try:
            async with _public_slots:
                async with http.stream(
                    "POST",
                    f"{OLLAMA_URL}/api/chat",
                    json={
                        "model": model,
                        "messages": messages,
                        "stream": True,
                                "options": {
                        "num_predict": PUBLIC_CHAT_MAX_TOKENS,
                        "temperature": 0.2,
                    },
                    },
                ) as response:
                    if response.status_code >= 400:
                        body = (await response.aread()).decode("utf-8", "replace")
                        yield sse(
                            "error",
                            {
                                "detail": f"Ollama error {response.status_code}: "
                                f"{body[:500]}"
                            },
                        )
                        return

                    async for line in response.aiter_lines():
                        line = line.strip()
                        if not line:
                            continue
                        try:
                            chunk = json.loads(line)
                        except json.JSONDecodeError:
                            continue
                        if chunk.get("error"):
                            yield sse("error", {"detail": str(chunk["error"])})
                            return
                        piece = (chunk.get("message") or {}).get("content", "")
                        if piece:
                            yield sse("token", {"token": piece})
                        if chunk.get("done"):
                            break
        except httpx.TimeoutException as exc:
            yield sse("error", {"detail": f"Ollama timeout: {exc}"})
            return
        except httpx.HTTPError as exc:
            yield sse("error", {"detail": f"Ollama is unavailable: {exc}"})
            return
        except asyncio.CancelledError:
            logger.info("Client disconnected from public chat stream")
            raise

        yield sse(
            "done",
            {
                "conversation_id": None,
                "elapsed_ms": int((time.perf_counter() - started) * 1000),
            },
        )

    return StreamingResponse(
        event_stream(),
        media_type="text/event-stream",
        headers={
            "Cache-Control": "no-cache",
            "Connection": "keep-alive",
            "X-Accel-Buffering": "no",
        },
    )


@app.api_route(
    "/download/{slug}/atlas.apk",
    methods=["GET", "HEAD"],
    include_in_schema=False,
)
async def download_apk(slug: str) -> FileResponse:
    # Р’ APK РІС€РёС‚ API-С‚РѕРєРµРЅ, РїРѕСЌС‚РѕРјСѓ СЃСЃС‹Р»РєР° РґРѕР»Р¶РЅР° Р±С‹С‚СЊ РЅРµРїСѓР±Р»РёС‡РЅРѕР№.
    if not APK_SLUG or not hmac.compare_digest(slug, APK_SLUG):
        raise HTTPException(status_code=404, detail="Not found")
    if not os.path.isfile(APK_PATH):
        raise HTTPException(status_code=404, detail="APK is not built yet")
    return FileResponse(
        APK_PATH,
        media_type="application/vnd.android.package-archive",
        filename="atlas.apk",
        headers={"Cache-Control": "no-store"},
    )


@app.api_route(
    "/download/{slug}/AtlasClient-win64.zip",
    methods=["GET", "HEAD"],
    include_in_schema=False,
)
async def download_windows_client(slug: str) -> FileResponse:
    # Р’ Р°СЂС…РёРІ РІС…РѕРґРёС‚ РєРѕРЅС„РёРі СЃ API-С‚РѕРєРµРЅРѕРј, РїРѕСЌС‚РѕРјСѓ СЃСЃС‹Р»РєР° СЃРѕ slug (РєР°Рє Сѓ APK).
    if not WIN_SLUG or not hmac.compare_digest(slug, WIN_SLUG):
        raise HTTPException(status_code=404, detail="Not found")
    if not os.path.isfile(WIN_PATH):
        raise HTTPException(status_code=404, detail="Windows build is not uploaded yet")
    return FileResponse(
        WIN_PATH,
        media_type="application/zip",
        filename="AtlasClient-win64.zip",
        headers={"Cache-Control": "no-store"},
    )


@app.api_route(
    "/download/{slug}/AtlasClient-linux-x64.tar.gz",
    methods=["GET", "HEAD"],
    include_in_schema=False,
)
async def download_linux_client(slug: str) -> FileResponse:
    # Р’ Р°СЂС…РёРІ РІС…РѕРґРёС‚ РєРѕРЅС„РёРі СЃ API-С‚РѕРєРµРЅРѕРј, РїРѕСЌС‚РѕРјСѓ СЃСЃС‹Р»РєР° СЃРѕ slug (РєР°Рє Сѓ APK Рё Windows).
    if not LINUX_SLUG or not hmac.compare_digest(slug, LINUX_SLUG):
        raise HTTPException(status_code=404, detail="Not found")
    if not os.path.isfile(LINUX_PATH):
        raise HTTPException(status_code=404, detail="Linux build is not uploaded yet")
    return FileResponse(
        LINUX_PATH,
        media_type="application/gzip",
        filename="AtlasClient-linux-x64.tar.gz",
        headers={"Cache-Control": "no-store"},
    )
