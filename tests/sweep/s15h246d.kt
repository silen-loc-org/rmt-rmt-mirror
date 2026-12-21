class Bank {
    private var balance = 0L
    private var count = 0
    private var name = "n"
    private lateinit var label: String

    inner class Account {
        fun relabel(s: String) {
            label = s
        }

        fun text(): String = label

        fun set(a: Long) {
            balance = a
        }

        fun add(a: Long) {
            balance += a
        }

        fun sub(a: Long) {
            balance -= a
        }

        fun inc() {
            count += 2
        }

        fun label(s: String) {
            name += s
        }

        fun bump() {
            balance++
        }

        fun dec(): Int {
            --count
            count -= 3
            return count
        }

        fun ctr(): Int = ++count
    }

    class Teller {
        fun deposit(bank: Bank, a: Long) {
            bank.balance += a
        }

        fun set(bank: Bank, a: Long) {
            bank.balance = a
        }

        fun inc(bank: Bank) {
            bank.count += 1
        }
    }

    fun show(): String = "$balance $count $name"
}

fun main() {
    val b = Bank()
    val acc = b.Account()
    acc.set(3L)
    acc.add(4L)
    acc.sub(1L)
    acc.inc()
    acc.label("x")
    acc.bump()
    acc.relabel("L")
    println(acc.text())
    println(acc.dec())
    println(acc.ctr())
    val t = Bank.Teller()
    t.deposit(b, 3L)
    t.set(b, 4L)
    t.inc(b)
    println(b.show())
}
