"""SQLite storage and online snapshot operations for the private archive."""

import json
import os
from pathlib import Path
import shutil
import sqlite3
import sys
from contextlib import closing
from tempfile import TemporaryDirectory


DATABASE = Path(os.environ.get("WHISPERBUDDY_DATA", "./data")) / "meetings.sqlite3"
APPLICATION_ID = 0x57425544  # WBUD
SCHEMA_VERSION = 1


def connect(path=DATABASE, read_only=False):
    target = f"{path.resolve().as_uri()}?mode=ro" if read_only else path
    connection = sqlite3.connect(target, uri=read_only, timeout=10)
    connection.execute("PRAGMA trusted_schema=OFF")
    return connection


def check_version(connection):
    version = connection.execute("PRAGMA user_version").fetchone()[0]
    application = connection.execute("PRAGMA application_id").fetchone()[0]
    if (application, version) != (APPLICATION_ID, SCHEMA_VERSION):
        raise ValueError("El archivo no corresponde al esquema de WhisperBuddy")


def initialize():
    os.umask(0o077)
    DATABASE.parent.mkdir(parents=True, exist_ok=True)
    exists = DATABASE.exists()
    with closing(connect()) as connection, connection:
        if exists:
            check_version(connection)
        connection.execute("PRAGMA journal_mode=WAL")
        if not exists:
            connection.executescript(f"""
                BEGIN;
                CREATE TABLE meetings (
                    id TEXT PRIMARY KEY,
                    title TEXT NOT NULL,
                    documents TEXT NOT NULL,
                    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
                ) STRICT;
                PRAGMA application_id={APPLICATION_ID};
                PRAGMA user_version={SCHEMA_VERSION};
                COMMIT;
            """)


def publish(meeting):
    with closing(connect()) as connection, connection:
        connection.execute("BEGIN IMMEDIATE")
        existing = connection.execute(
            "SELECT 1 FROM meetings WHERE id=?", (meeting["id"],)
        ).fetchone()
        connection.execute(
            """INSERT INTO meetings(id, title, documents) VALUES (?, ?, ?)
               ON CONFLICT(id) DO UPDATE SET
                   title=excluded.title,
                   documents=excluded.documents,
                   updated_at=excluded.updated_at""",
            (meeting["id"], meeting["title"], json.dumps(meeting["documents"], ensure_ascii=False)),
        )
        return existing is None


def meetings():
    with closing(connect(read_only=True)) as connection:
        return connection.execute(
            "SELECT id, title, updated_at FROM meetings ORDER BY updated_at DESC, id"
        ).fetchall()


def meeting(meeting_id):
    with closing(connect(read_only=True)) as connection:
        row = connection.execute(
            "SELECT title, documents FROM meetings WHERE id=?", (meeting_id,)
        ).fetchone()
    if row is None:
        return None
    return row[0], json.loads(row[1])


def remove(meeting_id):
    with closing(connect()) as connection, connection:
        return connection.execute("DELETE FROM meetings WHERE id=?", (meeting_id,)).rowcount > 0


def backup(snapshot):
    with closing(connect(read_only=True)) as source, closing(connect(snapshot)) as target:
        check_version(source)
        source.backup(target)
    with snapshot.open("rb") as contents:
        shutil.copyfileobj(contents, sys.stdout.buffer)


def restore(snapshot):
    if DATABASE.exists():
        raise ValueError("Restaura en un volumen nuevo. La base de datos de destino ya existe")
    with snapshot.open("xb") as contents:
        shutil.copyfileobj(sys.stdin.buffer, contents)
        contents.flush()
        os.fsync(contents.fileno())
    with closing(connect(snapshot, read_only=True)) as connection:
        check_version(connection)
        if connection.execute("PRAGMA integrity_check").fetchone() != ("ok",):
            raise ValueError("La copia no supera la comprobación de integridad de SQLite")
        connection.execute("SELECT id, title, documents, updated_at FROM meetings LIMIT 0")
    os.link(snapshot, DATABASE)


def main():
    if len(sys.argv) != 2 or sys.argv[1] not in ("backup", "restore"):
        sys.exit("Uso: storage.py backup | restore")
    os.umask(0o077)
    DATABASE.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(prefix=".whisperbuddy-", dir=DATABASE.parent) as temporary:
        snapshot = Path(temporary) / "snapshot.sqlite3"
        try:
            if sys.argv[1] == "backup":
                backup(snapshot)
            else:
                restore(snapshot)
        except (OSError, sqlite3.Error, ValueError) as error:
            sys.exit(str(error))


if __name__ == "__main__":
    main()
