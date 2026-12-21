// Increments of a property of the class through the receiver of an inlined lambda inside its own code (row 15r44c8b):
// `apply { k++ }`, `run { this.k++ }`, `return run { k++ }`, `run { k-- }` as a statement, `val r = run { ++k }`, an
// increment through another instance of the class, and an open `var` in its own code.
class Counter {
    var k = 5

    fun applied() {
        apply { k++ }
    }

    fun runThis() {
        run { this.k++ }
    }

    fun returned(): Int {
        return run { k++ }
    }

    fun discardedDown() {
        run { k-- }
    }

    fun valued(): Int {
        val r = run { ++k }
        return r
    }

    fun other(o: Counter) {
        o.apply { k++ }
    }
}

open class Open {
    open var k = 5

    fun bump() {
        apply { k++ }
    }
}

fun main() {
    val c = Counter()
    c.applied()
    println(c.k)
    c.runThis()
    println(c.k)
    println(c.returned())
    c.discardedDown()
    println(c.valued())
    println(c.k)
    c.other(Counter())
    println(c.k)
    val o = Open()
    o.bump()
    o.bump()
    println(o.k)
}
