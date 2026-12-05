| From | Via | Sample | Class | Notes |
| --- | --- | --- | --- | --- |
| docx | docx | package-docx | byte-identical |  |
| docx | epub | package-docx | byte-identical |  |
| docx | html | package-docx | byte-identical |  |
| docx | markdown | package-docx | byte-identical |  |
| docx | pdf | package-docx | declared-loss | paginating semantic document into fixed-layout pages discards AST structure; extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics |
| docx | rtf | package-docx | declared-loss | basic RTF encoding flattens structural blocks, links, images, and code |
| docx | srt | package-docx | declared-loss | SRT drops document structure and rich inline formatting; SRT assigns synthetic cue timestamps |
| docx | txt | package-docx | declared-loss | plain text drops document structure and inline formatting |
| docx | typst | package-docx | byte-identical |  |
| docx | vtt | package-docx | declared-loss | WebVTT drops document structure and rich inline formatting; WebVTT assigns synthetic cue timestamps |
| epub | docx | book-epub | byte-identical |  |
| epub | epub | book-epub | byte-identical |  |
| epub | html | book-epub | byte-identical |  |
| epub | markdown | book-epub | byte-identical |  |
| epub | pdf | book-epub | declared-loss | paginating semantic document into fixed-layout pages discards AST structure; extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics |
| epub | rtf | book-epub | declared-loss | basic RTF encoding flattens structural blocks, links, images, and code |
| epub | srt | book-epub | declared-loss | SRT drops document structure and rich inline formatting; SRT assigns synthetic cue timestamps |
| epub | txt | book-epub | declared-loss | plain text drops document structure and inline formatting |
| epub | typst | book-epub | byte-identical |  |
| epub | vtt | book-epub | declared-loss | WebVTT drops document structure and rich inline formatting; WebVTT assigns synthetic cue timestamps |
| html | docx | semantic-html | byte-identical |  |
| html | epub | semantic-html | byte-identical |  |
| html | html | semantic-html | byte-identical |  |
| html | markdown | semantic-html | byte-identical |  |
| html | pdf | semantic-html | declared-loss | paginating semantic document into fixed-layout pages discards AST structure; extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics |
| html | rtf | semantic-html | declared-loss | basic RTF encoding flattens structural blocks, links, images, and code |
| html | srt | semantic-html | declared-loss | SRT drops document structure and rich inline formatting; SRT assigns synthetic cue timestamps |
| html | txt | semantic-html | declared-loss | plain text drops document structure and inline formatting |
| html | typst | semantic-html | byte-identical |  |
| html | vtt | semantic-html | declared-loss | WebVTT drops document structure and rich inline formatting; WebVTT assigns synthetic cue timestamps |
| markdown | docx | rich-md | byte-identical |  |
| markdown | epub | rich-md | byte-identical |  |
| markdown | html | rich-md | byte-identical |  |
| markdown | markdown | rich-md | byte-identical |  |
| markdown | pdf | rich-md | declared-loss | paginating semantic document into fixed-layout pages discards AST structure; extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics |
| markdown | rtf | rich-md | declared-loss | basic RTF encoding flattens structural blocks, links, images, and code |
| markdown | srt | rich-md | declared-loss | SRT drops document structure and rich inline formatting; SRT assigns synthetic cue timestamps |
| markdown | txt | rich-md | declared-loss | plain text drops document structure and inline formatting |
| markdown | typst | rich-md | byte-identical |  |
| markdown | vtt | rich-md | declared-loss | WebVTT drops document structure and rich inline formatting; WebVTT assigns synthetic cue timestamps |
| ods | ods | workbook-ods | byte-identical |  |
| ods | xlsx | workbook-ods | byte-identical |  |
| pdf | docx | page-pdf | declared-loss | extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics; paginating semantic document into fixed-layout pages discards AST structure |
| pdf | epub | page-pdf | declared-loss | extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics; paginating semantic document into fixed-layout pages discards AST structure |
| pdf | html | page-pdf | declared-loss | extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics; paginating semantic document into fixed-layout pages discards AST structure |
| pdf | markdown | page-pdf | declared-loss | extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics; paginating semantic document into fixed-layout pages discards AST structure |
| pdf | pdf | page-pdf | byte-identical |  |
| pdf | rtf | page-pdf | declared-loss | extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics; paginating semantic document into fixed-layout pages discards AST structure |
| pdf | srt | page-pdf | declared-loss | extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics; SRT assigns synthetic cue timestamps; paginating semantic document into fixed-layout pages discards AST structure |
| pdf | txt | page-pdf | declared-loss | extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics; paginating semantic document into fixed-layout pages discards AST structure |
| pdf | typst | page-pdf | declared-loss | extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics; paginating semantic document into fixed-layout pages discards AST structure |
| pdf | vtt | page-pdf | declared-loss | extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics; WebVTT assigns synthetic cue timestamps; paginating semantic document into fixed-layout pages discards AST structure |
| rtf | docx | styled-rtf | byte-identical |  |
| rtf | epub | styled-rtf | byte-identical |  |
| rtf | html | styled-rtf | byte-identical |  |
| rtf | markdown | styled-rtf | byte-identical |  |
| rtf | pdf | styled-rtf | declared-loss | paginating semantic document into fixed-layout pages discards AST structure; extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics |
| rtf | rtf | styled-rtf | byte-identical |  |
| rtf | srt | styled-rtf | declared-loss | SRT drops document structure and rich inline formatting; SRT assigns synthetic cue timestamps |
| rtf | txt | styled-rtf | declared-loss | plain text drops document structure and inline formatting |
| rtf | typst | styled-rtf | byte-identical |  |
| rtf | vtt | styled-rtf | declared-loss | WebVTT drops document structure and rich inline formatting; WebVTT assigns synthetic cue timestamps |
| srt | docx | cues-srt | byte-identical | SRT assigns synthetic cue timestamps |
| srt | epub | cues-srt | byte-identical | SRT assigns synthetic cue timestamps |
| srt | html | cues-srt | byte-identical | SRT assigns synthetic cue timestamps |
| srt | markdown | cues-srt | byte-identical | SRT assigns synthetic cue timestamps |
| srt | pdf | cues-srt | declared-loss | paginating semantic document into fixed-layout pages discards AST structure; extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics; SRT assigns synthetic cue timestamps |
| srt | rtf | cues-srt | byte-identical | SRT assigns synthetic cue timestamps |
| srt | srt | cues-srt | byte-identical | SRT assigns synthetic cue timestamps |
| srt | txt | cues-srt | byte-identical | SRT assigns synthetic cue timestamps |
| srt | typst | cues-srt | byte-identical | SRT assigns synthetic cue timestamps |
| srt | vtt | cues-srt | byte-identical | WebVTT assigns synthetic cue timestamps; SRT assigns synthetic cue timestamps |
| txt | docx | plain-txt | byte-identical |  |
| txt | epub | plain-txt | byte-identical |  |
| txt | html | plain-txt | byte-identical |  |
| txt | markdown | plain-txt | byte-identical |  |
| txt | pdf | plain-txt | declared-loss | paginating semantic document into fixed-layout pages discards AST structure; extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics |
| txt | rtf | plain-txt | byte-identical |  |
| txt | srt | plain-txt | byte-identical | SRT assigns synthetic cue timestamps |
| txt | txt | plain-txt | byte-identical |  |
| txt | typst | plain-txt | byte-identical |  |
| txt | vtt | plain-txt | byte-identical | WebVTT assigns synthetic cue timestamps |
| typst | docx | markup-typst | byte-identical |  |
| typst | epub | markup-typst | byte-identical |  |
| typst | html | markup-typst | byte-identical |  |
| typst | markdown | markup-typst | byte-identical |  |
| typst | pdf | markup-typst | declared-loss | paginating semantic document into fixed-layout pages discards AST structure; extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics |
| typst | rtf | markup-typst | declared-loss | basic RTF encoding flattens structural blocks, links, images, and code |
| typst | srt | markup-typst | declared-loss | SRT drops document structure and rich inline formatting; SRT assigns synthetic cue timestamps |
| typst | txt | markup-typst | declared-loss | plain text drops document structure and inline formatting |
| typst | typst | markup-typst | byte-identical |  |
| typst | vtt | markup-typst | declared-loss | WebVTT drops document structure and rich inline formatting; WebVTT assigns synthetic cue timestamps |
| vtt | docx | cues-vtt | byte-identical | WebVTT assigns synthetic cue timestamps |
| vtt | epub | cues-vtt | byte-identical | WebVTT assigns synthetic cue timestamps |
| vtt | html | cues-vtt | byte-identical | WebVTT assigns synthetic cue timestamps |
| vtt | markdown | cues-vtt | byte-identical | WebVTT assigns synthetic cue timestamps |
| vtt | pdf | cues-vtt | declared-loss | paginating semantic document into fixed-layout pages discards AST structure; extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics; WebVTT assigns synthetic cue timestamps |
| vtt | rtf | cues-vtt | byte-identical | WebVTT assigns synthetic cue timestamps |
| vtt | srt | cues-vtt | byte-identical | SRT assigns synthetic cue timestamps; WebVTT assigns synthetic cue timestamps |
| vtt | txt | cues-vtt | byte-identical | WebVTT assigns synthetic cue timestamps |
| vtt | typst | cues-vtt | byte-identical | WebVTT assigns synthetic cue timestamps |
| vtt | vtt | cues-vtt | byte-identical | WebVTT assigns synthetic cue timestamps |
| xlsx | ods | workbook-xlsx | byte-identical |  |
| xlsx | xlsx | workbook-xlsx | byte-identical |  |
