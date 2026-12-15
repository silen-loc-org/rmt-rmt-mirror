// `ledger.count = 10` on a class that inherits an interface `var` (row 15u46bcbc): the setter call is
// `invokevirtual Ledger.setCount` (the receiver's class), as the getter already is. Prints stable values.
interface Counter {
    var count: Int
}

class Ledger : Counter {
    override var count: Int = 0
}

fun main() {
    val ledger = Ledger()
    ledger.count = 10
    println(ledger.count)
    ledger.count += 5
    println(ledger.count)
    val c: Counter = ledger
    c.count = 20
    println(c.count)
}
