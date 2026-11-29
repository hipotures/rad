# Published reference schemes (third-party, for cross-checking our tensor definitions)

Source: https://github.com/khoruzhii/flip-cpd (MIT License, Copyright (c) 2025 Kirill Khoruzhii; the license text is kept in [`LICENSE-flip-cpd.txt`](LICENSE-flip-cpd.txt) as the MIT terms require for copies), `data/schemes_paper/`, commit `9eeb17f487f14103d7128cf290ae61535d8983b1` (2025-11-27); accompanying paper arXiv:2511.10786 (ISSAC '26). Files are unmodified copies (five of 227 text schemes); the `-z` / `-q` suffix is the authors' (integer / rational coefficients).

Check: `python3 -I code/verify_struct_zt.py <op> 5 <file>` (op = `wt`, `st`, `ut`, `kt`); the script parses this format. All five verify with 0 mismatches against our independently built tensors; the same `wt` rank-44 file checked as `st` gives 20 mismatches.
