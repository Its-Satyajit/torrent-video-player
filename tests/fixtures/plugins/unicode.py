# VERSION: 1.0
# Author: Test Suite
from novaprinter import prettyPrinter


class unicode:
    name = "Unicode Engine"
    url = "https://unicode.example/"
    supported_categories = {'all': 'all'}

    def search(self, what, cat='all'):
        prettyPrinter({
            'link': 'magnet:?xt=urn:btih:cccccccccccccccccccccccccccccccccccccccc&dn=unicode',
            'name': 'Amélie — 日本語 タイトル ✓ 1080p',
            'size': '700 MB',
            'seeds': 21,
            'leech': 4,
            'engine_url': self.url,
            'desc_link': 'https://unicode.example/p/ünicode',
            'pub_date': 1700000001,
        })
