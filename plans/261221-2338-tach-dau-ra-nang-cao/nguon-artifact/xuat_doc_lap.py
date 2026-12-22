# Chuyển Main.dc.html (cần support.js của artifact) thành một file HTML mở thẳng bằng trình duyệt.
import sys, pathlib
src, rt, out = map(pathlib.Path, sys.argv[1:4])
s = src.read_text()
title = s[s.index('<title>') + 7:s.index('</title>')]
x = s[s.index('<x-dc>') + 6:s.index('</x-dc>')]
helmet = x[x.index('<helmet>') + 8:x.index('</helmet>')]
tpl = x[x.index('</helmet>') + 9:]
a = s.index('data-dc-script'); a = s.index('>', a) + 1; b = s.index('</script>', a)
logic = s[a:b]
html = f'''<!doctype html>
<html lang="vi">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
{helmet.strip()}
</head>
<body>
<div id="app"></div>
<template id="mau-dc">{tpl}</template>
<script>
{rt.read_text()}
{logic.strip()}
</script>
</body>
</html>
'''
out.write_text(html)
print(out, len(html))
