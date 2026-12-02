import { describe, expect, test } from "bun:test";
import { cutRelease, nextVersion, releaseNotes } from "./changelog";

const changelog = `# Changelog

## [Unreleased]

### Fixed

- The picker works in iframes.

## [0.0.1] - 2026-12-01

### Added

- First release.
`;

describe("nextVersion", () => {
  test("bumps patch, minor and major", () => {
    expect(nextVersion("0.0.9", "patch")).toEqual({ ok: true, value: "0.0.10" });
    expect(nextVersion("0.3.4", "minor")).toEqual({ ok: true, value: "0.4.0" });
    expect(nextVersion("0.3.4", "major")).toEqual({ ok: true, value: "1.0.0" });
  });

  test("accepts an explicit greater version", () => {
    expect(nextVersion("0.0.1", "1.0.5")).toEqual({ ok: true, value: "1.0.5" });
  });

  test("rejects a version that isn't greater, or isn't x.y.z", () => {
    expect(nextVersion("1.0.5", "1.0.5").ok).toBe(false);
    expect(nextVersion("1.0.5", "0.9.9").ok).toBe(false);
    expect(nextVersion("1.0.5", "v1.1").ok).toBe(false);
  });
});

describe("cutRelease", () => {
  test("moves the Unreleased notes under the new version and leaves Unreleased empty", () => {
    const result = cutRelease(changelog, "0.0.2", "2026-12-02");
    if (!result.ok) throw new Error(result.error);
    expect(result.value).toContain(
      "## [Unreleased]\n\n## [0.0.2] - 2026-12-02\n\n### Fixed\n\n- The picker works in iframes.\n\n## [0.0.1]",
    );
    expect(releaseNotes(result.value, "0.0.2")).toEqual({
      ok: true,
      value: "### Fixed\n\n- The picker works in iframes.",
    });
  });

  test("refuses to release when nothing is written under Unreleased", () => {
    const empty = changelog.replace("### Fixed\n\n- The picker works in iframes.\n\n", "");
    const result = cutRelease(empty, "0.0.2", "2026-12-02");
    expect(result.ok).toBe(false);
  });

  test("refuses a version that already has a section", () => {
    expect(cutRelease(changelog, "0.0.1", "2026-12-02").ok).toBe(false);
  });

  test("refuses a changelog without an Unreleased section", () => {
    expect(cutRelease("# Changelog\n", "0.0.2", "2026-12-02").ok).toBe(false);
  });
});

describe("releaseNotes", () => {
  test("returns one version's notes, without the next section", () => {
    expect(releaseNotes(changelog, "0.0.1")).toEqual({
      ok: true,
      value: "### Added\n\n- First release.",
    });
  });

  test("fails for a version with no section", () => {
    expect(releaseNotes(changelog, "0.0.3").ok).toBe(false);
  });
});
