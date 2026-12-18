# VERSION: 1.0
# Author: Test Suite <tests@example.org>
from novaprinter import prettyPrinter


class minimal:
    name = "Minimal Test Engine"
    url = "https://minimal.example/"
    supported_categories = {'all': 'all'}

    def search(self, what, cat='all'):
        prettyPrinter({
            'link': 'magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=minimal',
            'name': 'Minimal Movie 1080p',
            'size': '1.5 GB',
            'seeds': 12,
            'leech': 3,
            'engine_url': self.url,
            'desc_link': 'https://minimal.example/p/1',
            'pub_date': 1700000000,
        })
