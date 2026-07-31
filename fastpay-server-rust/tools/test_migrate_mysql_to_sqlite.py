import unittest
from datetime import datetime
from decimal import Decimal
from zoneinfo import ZoneInfo

from migrate_mysql_to_sqlite import cents, epoch_seconds


class MigrationConversionTest(unittest.TestCase):
    def test_cents_preserves_two_decimal_money(self):
        self.assertEqual(cents(Decimal("123.40")), 12340)

    def test_cents_rejects_fractional_cent(self):
        with self.assertRaises(ValueError):
            cents(Decimal("0.001"))

    def test_epoch_seconds_respects_configured_source_timezone(self):
        value = datetime(1970, 1, 1, 8, 0, 0)
        self.assertEqual(epoch_seconds(value, ZoneInfo("Asia/Shanghai")), 0)


if __name__ == "__main__":
    unittest.main()
