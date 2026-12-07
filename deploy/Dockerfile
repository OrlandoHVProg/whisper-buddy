FROM python:3.13-slim-bookworm@sha256:a5a7017efc5969e00ae2b91c8eb0631049a569652aa4ffc4501769049ae45c72

WORKDIR /app
RUN install -d -o 10001 -g 10001 -m 0700 /data && touch /data/.whisperbuddy
COPY --chown=10001:10001 server.py storage.py style.css /app/
COPY --chown=10001:10001 assets/ /app/assets/

ENV PYTHONDONTWRITEBYTECODE=1 PYTHONUNBUFFERED=1 WHISPERBUDDY_DATA=/data
USER 10001:10001
EXPOSE 8790
CMD ["python", "server.py"]
