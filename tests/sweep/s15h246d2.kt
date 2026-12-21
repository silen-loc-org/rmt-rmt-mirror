class Bank {
    private var total = 0
        set(value) {
            field = value * 2
        }
    private var rate = 1
        get() = field + 1
    private var both = 0
        get() = field + 10
        set(value) {
            field = value * 3
        }
    private var name = "n"
    var shown = 0
        private set

    inner class A {
        fun run(a: Int) {
            val f = { both += a }
            f()
        }

        fun put(a: Int) {
            total = a
        }

        fun rate(): Int = rate

        fun bump(a: Int) {
            both += a
            both++
        }

        fun label(s: String) {
            name = s
        }

        fun show(a: Int) {
            shown = a
        }

        fun inc(): Int = ++total
    }

    class Teller {
        fun deposit(bank: Bank, a: Int) {
            bank.total = a
        }

        fun read(bank: Bank): Int = bank.rate

        fun add(bank: Bank, a: Int) {
            bank.both += a
        }
    }

    fun text(): String = "$total $rate $both $name $shown"
}

fun main() {
    val b = Bank()
    val a = b.A()
    a.run(2)
    a.put(3)
    println(a.rate())
    a.bump(4)
    a.label("x")
    a.show(5)
    println(a.inc())
    val t = Bank.Teller()
    t.deposit(b, 6)
    println(t.read(b))
    t.add(b, 7)
    println(b.text())
}
