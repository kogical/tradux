| From | Via | Sample | Class | Notes |
| --- | --- | --- | --- | --- |
| wasm | wasm | add_binary | byte-identical |  |
| wasm | wat | add_binary | byte-identical | compiling WAT text to WASM binary drops comments and formatting |
| wat | wasm | add_canonical | byte-identical | compiling WAT text to WASM binary drops comments and formatting |
| wat | wasm | add_commented | declared-loss | compiling WAT text to WASM binary drops comments and formatting |
| wat | wat | add_canonical | byte-identical |  |
| wat | wat | add_commented | byte-identical |  |
