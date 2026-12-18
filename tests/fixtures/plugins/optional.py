# VERSION: 0.9
# Author: Test Suite
from novaprinter import prettyPrinter


class optional:
    name = "Optional Fields Engine"
    url = "https://optional.example/"
    supported_categories = {'all': 'all', 'tv': 'tv'}

    def search(self, what, cat='all'):
        # No desc_link, no pub_date, unknown size/seeds/leech.
        prettyPrinter({
            'link': 'magnet:?xt=urn:btih:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb&dn=optional',
            'name': 'Bare Result',
            'size': -1,
            'seeds': -1,
            'leech': -1,
            'engine_url': self.url,
        })
