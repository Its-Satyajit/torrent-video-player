# VERSION: 1.0
# Author: Test Suite
from novaprinter import prettyPrinter


class pipe:
    name = "Pipe Engine"
    url = "https://pipe.example/"
    supported_categories = {'all': 'all'}

    def search(self, what, cat='all'):
        # The result name contains the record delimiter; prettyPrinter
        # percent-encodes names so the record stays parseable.
        prettyPrinter({
            'link': 'magnet:?xt=urn:btih:dddddddddddddddddddddddddddddddddddddddd&dn=pipe',
            'name': 'Movie | Remastered | 1999',
            'size': '10 MB',
            'seeds': 3,
            'leech': 0,
            'engine_url': self.url,
            'desc_link': '',
            'pub_date': -1,
        })
