"""Exercise the Windows reader against isolated SQLite databases, including live WALs."""
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile
import time
from contextlib import closing

with tempfile.TemporaryDirectory(prefix='磁贴-') as tmp, \
        closing(sqlite3.connect(Path(tmp, 'state_5.sqlite'))) as state, \
        closing(sqlite3.connect(Path(tmp, 'thread_history_1.sqlite'))) as history:
    state.executescript('''PRAGMA journal_mode=WAL;
        CREATE TABLE threads(id, name, title, cwd, updated_at, archived, source, agent_role, created_at, archived_at, first_user_message);''')
    history.executescript('''PRAGMA journal_mode=WAL;
        CREATE TABLE thread_turns(thread_id, turn_id, rollout_ordinal, status, completed_at);
        CREATE TABLE thread_items(thread_id, turn_id, rollout_ordinal, item_type, item_json);''')
    now = int(time.time())
    for idx, status in enumerate(['inProgress', 'completed', 'failed', 'inProgress', 'inProgress', 'inProgress']):
        key = f'thread-{idx}'
        stamp = now - [60, 10, 20, 3600, 1, 0][idx]
        state.execute('INSERT INTO threads VALUES(?,?,?,?,?,?,?,?,?,?,?)',
                      (key, None, '# Files mentioned by the user:', r'C:\本地项目', stamp,
                       int(idx == 4), 'vscode' if idx != 5 else 'subagent', None, now-8000+idx, now-50 if idx==4 else None, '测试当前任务'))
        history.execute('INSERT INTO thread_turns VALUES(?,?,?,?,?)', (key, 'old', 1, 'completed', now - 8000))
        history.execute('INSERT INTO thread_turns VALUES(?,?,?,?,?)',
                        (key, 'current', 4, status, stamp if status != 'inProgress' else None))
        def item(turn, order, kind, **data):
            history.execute('INSERT INTO thread_items VALUES(?,?,?,?,?)', (key, turn, order, kind, json.dumps(data)))
        item('old', 2, 'agentMessage', phase='final_answer', text='上一轮已完成')
        item('current', 5, 'userMessage', content=[{'text': '测试当前任务'}])
        if idx == 0:
            item('current', 6, 'agentMessage', phase='commentary', text='开始')
            item('current', 7, 'agentMessage', phase='commentary', text='正在核对')
            item('current', 8, 'commandExecution', text='不展示命令')
        if idx == 1:
            item('current', 6, 'agentMessage', phase='final_answer', text='已核对')
    state.commit()
    history.commit()
    subprocess.run(['cargo', 'test', '--locked', 'codex_fixture', '--', '--ignored'], check=True,
                   env={**os.environ, 'DFACM_CODEX_FIXTURE': tmp})
