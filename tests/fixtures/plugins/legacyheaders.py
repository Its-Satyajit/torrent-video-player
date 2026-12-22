# VERSION: 1.0
# Author: Test Suite <tests@example.org>
from helpers import headers, retrieve_url
from novaprinter import prettyPrinter


class legacyheaders:
    name = "Legacy Headers Engine"
    url = "https://legacy.example/"
    supported_categories = {'all': 'all'}

    def search(self, what, cat='all'):
        assert isinstance(headers, dict) and headers.get('User-Agent')
        assert callable(retrieve_url)
        prettyPrinter({
            'link': 'magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=legacy',
            'name': 'Legacy Headers Movie 1080p',
            'size': '700 MB',
            'seeds': 5,
            'leech': 2,
            'engine_url': self.url,
        })
