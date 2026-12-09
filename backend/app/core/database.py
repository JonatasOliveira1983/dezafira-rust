"""SQLAlchemy database engine and session management."""

from sqlalchemy import create_engine
from sqlalchemy.orm import DeclarativeBase, sessionmaker

from app.core.config import get_settings


settings = get_settings()
connect_args = {"check_same_thread": False} if settings.DATABASE_URL.startswith("sqlite") else {}

engine = create_engine(settings.DATABASE_URL, connect_args=connect_args)
SessionLocal = sessionmaker(autocommit=False, autoflush=False, bind=engine)


class Base(DeclarativeBase):
    """Base declarative class for all ORM models."""


def get_db():
    """Yield a database session per request."""
    db = SessionLocal()
    try:
        yield db
    finally:
        db.close()


def init_db() -> None:
    """Create all database tables if they do not exist and apply safe column migrations."""
    from sqlalchemy import text
    from app.models import project  # noqa: F401
    Base.metadata.create_all(bind=engine)
    with engine.connect() as conn:
        cols = [row[1] for row in conn.execute(text("PRAGMA table_info(video_projects)")).fetchall()]
        if "bgm_id" not in cols:
            conn.execute(text("ALTER TABLE video_projects ADD COLUMN bgm_id VARCHAR(80) DEFAULT 'bgm-carefree'"))
            conn.commit()
        sc_cols = [row[1] for row in conn.execute(text("PRAGMA table_info(video_scenes)")).fetchall()]
        if "char_pose" not in sc_cols:
            conn.execute(text("ALTER TABLE video_scenes ADD COLUMN char_pose VARCHAR(100) DEFAULT 'holding_item'"))
            conn.commit()
