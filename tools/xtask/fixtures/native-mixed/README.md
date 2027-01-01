# Native Matrix and Ny fixture

`mixed.nil` is the complete textual compiler output of the Matrix entry
and its Ny helper. The compiler comes from NIL source
`8445a2de58d4b0b26d15faa13a4444c97dc6d607`. Its binary SHA-256 is
`9a1f4feb38bfae5036180ebcf486b0123fd87b8f1e9a2138a76cff8211a8a86b`.
The SDK manifest SHA-256 is
`5ce04b9c771b5f2e159336433cecdd075eea1b35753401950a6f6e0da93d9551`.

Run this command in the fixture directory with `NIL_SDK` set to the
absolute path to that SDK.

```sh
output=$(mktemp)
trap 'rm -f -- "$output"' EXIT
"$NIL_SDK/nilcompiler" --quiet --no-bundle --no-stdlib --no-context-registration \
    -I "$PWD" -o "$output" main.matrix probe/math.ny
cmp mixed.nil "$output"
```

The compiler retains the authored context in the edition. Preserve the
generated whitespace, including its final blank line. The entry calls the
Ny helper with 40 and returns 42. The profile-2 package uses a service
ceiling of zero. It is generated during qualification under
`build/native-mixed/mixed.re`.
