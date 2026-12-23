## Summary

<!-- What does this PR do? Link to the issue if applicable. -->

## Checklist

Run from `blood/`:

- [ ] `tools/blood1 check` passes (typecheck + ownership)
- [ ] `tools/blood1 test` passes (0 failures)
- [ ] `tools/blood1 build` produces the `cruor` binary
- [ ] `tools/check_sizes.sh` passes (400-line target, 500 hard cap)
- [ ] Goldens byte-identical (if applicable)
- [ ] No new `unsafe` unless the package declares it in `package.blood`
- [ ] Commit messages follow conventional format, signed off (`-s`)
- [ ] Documentation updated (if applicable)

## AI Assistance

- [ ] This PR was written or assisted by AI (please disclose which tool/model)

## Testing

<!-- How was this tested? Paste the command output with exit codes. -->

## Notes

<!-- Any additional context -->
