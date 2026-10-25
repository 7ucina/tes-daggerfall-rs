# Round status files

One file per round (`docs/rounds/<short-name>.md`), written by the fork
that runs it: what was ported or wired, cases, mutations (each miss's
reason), kept bugs, surprises, what remains. Parallel rounds never edit
the same file, so status never conflicts at merge. docs/ROUNDS.md keeps
the audits; the next audit folds these files into its tables.
