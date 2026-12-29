public class Main {
    public static void main(String[] args) {
        Ledger ledger = new Ledger(1250);
        assert !ledger.refund("", 1);
        assert !ledger.refund("invalid", -100);
        assert ledger.refund("order", 1000);
        assert ledger.refund("order", 1000);
        assert !ledger.refund("order", 101);
        assert ledger.balance() == 250;
        assert !ledger.refund("last", 251);
        assert ledger.refund("last", 250);
        assert ledger.balance() == 0;
    }
}
