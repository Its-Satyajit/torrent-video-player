# VERSION: 2.0
# Author: Test Suite
from novaprinter import prettyPrinter


class multcat:
    name = "Multi Category Engine"
    url = "https://multcat.example/"
    supported_categories = {
        'all': 'all',
        'movies': 'movies',
        'tv': 'tv',
        'music': 'music',
    }

    def search(self, what, cat='all'):
        prettyPrinter({
            'link': 'magnet:?xt=urn:btih:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa&dn=multcat',
            'name': f'Multi {cat} result',
            'size': 4096,
            'seeds': 5,
            'leech': 1,
            'engine_url': self.url,
        })
