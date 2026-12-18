# VERSION: 1.0
# Author: Test Suite
import time


class slow:
    name = "Timeout Engine"
    url = "https://slow.example/"
    supported_categories = {'all': 'all'}

    def search(self, what, cat='all'):
        time.sleep(60)
