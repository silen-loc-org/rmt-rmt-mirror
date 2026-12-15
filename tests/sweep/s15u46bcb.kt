// Interface delegation to class-typed delegate expressions: members and a `var` property are called on
// the delegate class (`invokevirtual`), with a getter and a setter.
interface Counter {
    var count: Int
    fun bump(by: Int): Int
    fun label(): String = "count=$count"
}

class Tally(var start: Int) : Counter {
    override var count: Int
        get() = start
        set(value) {
            start = value
        }

    override fun bump(by: Int): Int {
        start += by
        return start
    }
}

class Ledger(initial: Int) : Counter by Tally(initial) {
    fun twice(): Int = bump(1) + bump(1)
}

class Wrapper(private val inner: Tally) : Counter by inner

fun main() {
    val ledger = Ledger(5)
    println(ledger.count)
    println(ledger.bump(3))
    println(ledger.label())
    ledger.count = 10
    println(ledger.count)
    println(ledger.twice())
    println(ledger.label())
    val w = Wrapper(Tally(2))
    println(w.bump(4))
    w.count = 7
    println(w.label())
}
