/**
 * Pure helpers for CHANGELOG.md (Keep a Changelog format) and semantic versions.
 * The release script and the release workflow both go through these, so a version can only be
 * released when its changes are written down.
 */

export type Result<T> = { ok: true; value: T } | { ok: false; error: string };

export type Bump = "patch" | "minor" | "major";

const SEMVER = /^(\d+)\.(\d+)\.(\d+)$/;
const UNRELEASED_HEADING = /^## \[Unreleased\][^\n]*\n/m;
const NEXT_HEADING = /^## /m;

function parse(version: string): [number, number, number] | undefined {
  const match = SEMVER.exec(version);
  if (!match) return undefined;
  return [Number(match[1]), Number(match[2]), Number(match[3])];
}

function isGreater(a: [number, number, number], b: [number, number, number]): boolean {
  for (let i = 0; i < 3; i++) {
    if (a[i] !== b[i]) return (a[i] ?? 0) > (b[i] ?? 0);
  }
  return false;
}

/** The next version from a bump kind ("patch") or an explicit version ("1.0.5"). */
export function nextVersion(current: string, request: string): Result<string> {
  const now = parse(current);
  if (!now) return { ok: false, error: `The current version "${current}" isn't x.y.z.` };
  const [major, minor, patch] = now;
  if (request === "patch") return { ok: true, value: `${major}.${minor}.${patch + 1}` };
  if (request === "minor") return { ok: true, value: `${major}.${minor + 1}.0` };
  if (request === "major") return { ok: true, value: `${major + 1}.0.0` };
  const wanted = parse(request);
  if (!wanted) {
    return {
      ok: false,
      error: `Use patch, minor, major or a version like 1.0.5 (got "${request}").`,
    };
  }
  if (!isGreater(wanted, now)) {
    return { ok: false, error: `${request} must be greater than the current version ${current}.` };
  }
  return { ok: true, value: request };
}

/** Splits the changelog around the Unreleased section's body. */
function splitUnreleased(changelog: string): Result<{ head: string; body: string; tail: string }> {
  const heading = UNRELEASED_HEADING.exec(changelog);
  if (!heading) return { ok: false, error: "CHANGELOG.md has no `## [Unreleased]` section." };
  const bodyStart = heading.index + heading[0].length;
  const rest = changelog.slice(bodyStart);
  const next = NEXT_HEADING.exec(rest);
  const bodyEnd = next ? bodyStart + next.index : changelog.length;
  return {
    ok: true,
    value: {
      head: changelog.slice(0, bodyStart),
      body: changelog.slice(bodyStart, bodyEnd).trim(),
      tail: changelog.slice(bodyEnd),
    },
  };
}

/** Moves the Unreleased notes under a new `## [version] - date` heading. */
export function cutRelease(changelog: string, version: string, date: string): Result<string> {
  const split = splitUnreleased(changelog);
  if (!split.ok) return split;
  const { head, body, tail } = split.value;
  if (!body) {
    return {
      ok: false,
      error: "Nothing under `## [Unreleased]` in CHANGELOG.md. Write what changed, then release.",
    };
  }
  if (releaseNotes(changelog, version).ok) {
    return { ok: false, error: `CHANGELOG.md already has a section for ${version}.` };
  }
  return { ok: true, value: `${head}\n## [${version}] - ${date}\n\n${body}\n\n${tail}` };
}

/** The notes written under `## [version]`, for the GitHub release. */
export function releaseNotes(changelog: string, version: string): Result<string> {
  const escaped = version.replaceAll(".", "\\.");
  const heading = new RegExp(`^## \\[${escaped}\\][^\\n]*\\n`, "m").exec(changelog);
  if (!heading) return { ok: false, error: `CHANGELOG.md has no section for ${version}.` };
  const rest = changelog.slice(heading.index + heading[0].length);
  const next = NEXT_HEADING.exec(rest);
  const notes = (next ? rest.slice(0, next.index) : rest).trim();
  if (!notes) return { ok: false, error: `The ${version} section of CHANGELOG.md is empty.` };
  return { ok: true, value: notes };
}
