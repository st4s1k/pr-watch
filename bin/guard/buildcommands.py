"""A repo's build and test commands, read from the build files at the root of a checkout: PR Watch's own fixer may run
them (bin/fixtools.py), and nothing else of the repo's tools. A table, not an if-chain: a build tool is one more row.
A step that ships the build (NEVER, as an argument of its own: `mvn deploy`, `npm run release`) stays refused whatever
the row allows; `cargo test --release` is no such step."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

# (a file at the checkout's root, the commands its repo builds and tests with): a command is its start, any arguments
# after it. npm, yarn and pnpm only run the repo's own scripts and install what its lock file says.
BUILDS = (
    ("mvnw", ("./mvnw",)),
    ("pom.xml", ("mvn",)),
    ("gradlew", ("./gradlew",)),
    ("build.gradle", ("gradle",)),
    ("build.gradle.kts", ("gradle",)),
    ("package-lock.json", ("npm ci", "npm test", "npm run")),
    ("package.json", ("npm test", "npm run")),
    ("yarn.lock", ("yarn install", "yarn test", "yarn run")),
    ("pnpm-lock.yaml", ("pnpm install", "pnpm test", "pnpm run")),
    ("Makefile", ("make",)),
    ("go.mod", ("go build", "go test", "go vet")),
    ("Cargo.toml", ("cargo build", "cargo test", "cargo check")),
    ("pyproject.toml", ("pytest", "python3 -m pytest")),
    ("pytest.ini", ("pytest", "python3 -m pytest")),
    ("tox.ini", ("tox",)),
)
NEVER = ("deploy", "publish", "release")               # a step that ships the build somewhere: never the fixer's


def of(*folders):
    """The commands the checkouts in `folders` build and test with, in BUILDS' order, each once; none when they have no
    build file of the table (its fixer then runs none, and reports what it needed)."""
    found = [start for name, starts in BUILDS for folder in folders if os.path.isfile(os.path.join(folder, name))
             for start in starts]
    return list(dict.fromkeys(found))
