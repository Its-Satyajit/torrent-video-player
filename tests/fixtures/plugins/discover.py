# VERSION: 1.0
# Author: Test Suite <tests@example.org>
from novaprinter import prettyPrinter


class discover:
    name = "Discover Test Engine"
    url = "https://discover.example/"
    supported_categories = {
        'all': 'all',
        'anime': 'anime',
        'movies': 'movies',
        'tv': 'tv',
        'games': 'games',
        'music': 'music',
        'books': 'books',
        'software': 'software',
    }

    def search(self, what, cat='all'):
        prettyPrinter({
            'link': 'magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=fixture',
            'name': 'Fixture Movie 2023 1080p',
            'size': '1.5 GB',
            'seeds': 12,
            'leech': 3,
            'engine_url': self.url,
            'desc_link': 'https://discover.example/p/1',
            'pub_date': 1700000000,
        })
