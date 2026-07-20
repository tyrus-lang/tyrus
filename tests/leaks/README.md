# Leak corpus

Every program here is compiled and run under valgrind by `scripts/leak-check`.

- **`clean/`** — must report `definitely lost: 0 bytes`. A category that has
  been fixed lives here, and any regression fails the run.
- **`known/`** — still leaks. Each file names the category it exercises and the
  phase that will close it. The script requires these to *keep* leaking: when
  one stops, it tells you to move the file to `clean/`, so a fix is never
  merged without locking it in.

`known/` shrinking to empty is the definition of done.

Programs are wrapped in a throwaway project by the script, so a file here is
just the body of `src/main.tyr`. Keep them small and about one category each:
the point is to say precisely what leaks, not to exercise the language.
