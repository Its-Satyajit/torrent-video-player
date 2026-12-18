# VERSION: 1.0
# Author: Test Suite
import this_module_definitely_does_not_exist_12345
from novaprinter import prettyPrinter


class badimport:
    name = "Broken Import Engine"
    url = "https://badimport.example/"
    supported_categories = {'all': 'all'}

    def search(self, what, cat='all'):
        pass
