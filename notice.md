# Anomalous build tools

Copyright MMVIII - MMXXVI Execute Software. All rights reserved.

The Djinn command line and project standards are adapted
from the [Execute Starter Kit at 610ead3](https://github.com/exec-software/exec/tree/610ead39ee131492a4c01c27546c0d43852876f5).
The workspace model draws on Execute Software’s Nora project. The bundled
Linux executable includes the Matrix runtime from the
[NIL Framework at 22516aa](https://github.com/exec-software/exec-nilf/tree/22516aada30733d39dea3384dc9e6ff7d815e7b9).
These components share the [MIT license](LICENSE).

The repository contains the [Djinn source](.execute/djinn/code/) and
[rebuild instructions](docs/djinn.md). Gitleaks and Ruff are optional
downloads during setup and retain their respective upstream licenses.

## Windows x64 test references

The [console experiment](tools/windows-x64/README.md) uses Microsoft's
published [PE format](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format),
[x64 calling convention](https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention),
[GetStdHandle](https://learn.microsoft.com/en-us/windows/console/getstdhandle)
and [WriteFile](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-writefile)
interfaces. The [LLVM project](https://llvm.org/) supplies the external
compiler and linker. The [Wine project and its contributors](https://www.winehq.org/)
provide the optional host comparison. The guest uses Anomalous's own
binding. No Windows DLL, Wine implementation or third-party source is
included in this experiment.

The [GetKey test](tools/windows-x64/README.md#run-getkey) uses the
[GetKey x64 utility by Olof Lagerkvist, LTR Data](https://www.ltr-data.se/opencode.html/#CmdUtils).
The opt-in driver obtains the [2016-02-21 distribution](https://static.ltr-data.se/files/win64/getkey64.zip)
from its publisher or reads the operator's own copy. The executable and
generated images containing its code stay local. They are outside the
repository's MIT license. Consult the publisher's terms before redistribution.

The guest implements a narrow subset of Microsoft's
[SetConsoleMode](https://learn.microsoft.com/en-us/windows/console/setconsolemode),
[ReadFile](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-readfile)
and [ExitProcess](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-exitprocess)
interfaces in addition to the two console imports above.
