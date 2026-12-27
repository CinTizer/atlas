"""Optional Gradio UI for Atlas. Runs in a separate container (profile: ui)."""

from __future__ import annotations

import os

import gradio as gr
import httpx

BACKEND_URL = os.getenv("BACKEND_URL", "http://backend:8000").rstrip("/")
API_TOKEN = os.getenv("ATLAS_API_TOKEN", "")
TIMEOUT = float(os.getenv("OLLAMA_TIMEOUT", "300"))


def respond(message: str, _history: list) -> str:
    headers = {"Authorization": f"Bearer {API_TOKEN}"} if API_TOKEN else {}
    try:
        response = httpx.post(
            f"{BACKEND_URL}/chat",
            json={"message": message},
            headers=headers,
            timeout=TIMEOUT,
        )
    except httpx.HTTPError as exc:
        return f"Backend недоступен: {exc}"

    if response.status_code != 200:
        return f"Ошибка {response.status_code}: {response.text[:300]}"
    return response.json()["reply"]


demo = gr.ChatInterface(
    fn=respond,
    title="Атлас",
    description="Локальный ассистент (Ollama, qwen2.5:3b)",
    examples=["Привет! Кто ты?", "Кратко объясни, что такое FastAPI."],
)

if __name__ == "__main__":
    demo.launch(server_name="0.0.0.0", server_port=7860)
