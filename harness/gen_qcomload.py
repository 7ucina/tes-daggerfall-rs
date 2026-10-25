"""qcom's quest loader (type 8 of the interpreter 29958) on real S quests,
the set-up's area loads running for real: gen_qinit.py run with
PART = 'qcom' (tests/vectors/qcomload.txt, tests/qinit.rs). Its block
draws from its own stream (seed * 1000 + 5)."""
import os
import runpy
import sys

if False:
    import gen_qinit  # noqa: F401 - for tools/regen_key.py's dependency scan

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
runpy.run_path(os.path.join(HERE, 'gen_qinit.py'), init_globals={'PART': 'qcom'}, run_name='__main__')
