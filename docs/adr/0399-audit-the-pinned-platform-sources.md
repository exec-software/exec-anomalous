# 0399 Audit the pinned platform sources

## Status

Proposed for the five-component tree on `port/gigarepo-canon-specs`.

## Problem

The source audit on the firmware baseline stops at the first submodule
directory. No scanner runs. A parent Git tree records only the child commit,
so treating that directory as an ordinary file cannot cover the driver code.

## Decision

Backport the reviewed pin inventory and mounted source handling from
`2913318a` and `e4e411cb` on the main line. Keep the five existing commits
unchanged. Check every path, URL, index stage and commit. In public CI,
fetch exactly EDID, Radeon and Atoma via fixed HTTPS remotes, without
recursion or persisted credentials. Require those three clean checkouts
and empty Effigy and Matrix directories. Include all five Git index records
and the files of all three public checkouts in the snapshot.

A local audit also includes the files of any initialized, clean, pinned
child. Reject unknown, nested, dirty or substituted checkouts and reserved
snapshot names. Keep reports private. Retain the existing scanner version,
rules, staged diff and full fetched parent history checks.

## Tradeoffs

Pin changes require an explicit inventory update. CI requires access to
three public repositories. Child history and unmounted private source
remain the responsibility of the corresponding repositories.

## Verification

Run `python3 -B tools/test_audit_secrets.py`. Exercise the source audit
workflow in a clean checkout. Its three populated public components and
two empty private directories must produce five pin records. A missing
public checkout, changed revision, substituted URL, or populated private
directory must stop the public audit before scanning.
