# syntax=docker/dockerfile:1
FROM python:3.13-slim AS base

ENV PYTHONDONTWRITEBYTECODE=1 \
    PYTHONUNBUFFERED=1 \
    PIP_NO_CACHE_DIR=1 \
    PIP_DISABLE_PIP_VERSION_CHECK=1

WORKDIR /app

COPY requirements.txt ./
RUN pip install --no-cache-dir -r requirements.txt

COPY main.py ./

RUN useradd --create-home --uid 10001 --shell /usr/sbin/nologin atlas \
    && chown -R atlas:atlas /app

# ---------------------------------------------------------------------------
# API-образ (по умолчанию)
# ---------------------------------------------------------------------------
FROM base AS api

USER atlas
EXPOSE 8000

CMD ["uvicorn", "main:app", "--host", "0.0.0.0", "--port", "8000", "--proxy-headers", "--forwarded-allow-ips", "*"]

# ---------------------------------------------------------------------------
# UI-образ (Gradio), собирается только при --profile ui
# ---------------------------------------------------------------------------
FROM base AS ui

USER root
COPY requirements-ui.txt ./
RUN pip install --no-cache-dir -r requirements-ui.txt \
    && rm -f requirements-ui.txt
COPY ui.py ./
RUN chown atlas:atlas /app/ui.py

USER atlas
EXPOSE 7860

CMD ["python", "ui.py"]
