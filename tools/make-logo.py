from pathlib import Path
import subprocess
import sys

REPO = Path(__file__).resolve().parent.parent


def main() -> None:
    generator = REPO / "native-ui" / "crates" / "exo-kit" / "tools" / "app-icons.mjs"
    subprocess.run(["node", str(generator), *sys.argv[1:]], check=True)


if __name__ == "__main__":
    main()
