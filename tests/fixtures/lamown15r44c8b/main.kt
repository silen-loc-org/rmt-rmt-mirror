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
    c.runThis()
    println(c.returned())
    c.discardedDown()
    println(c.valued())
    c.other(Counter())
    println(c.k)
    val o = Open()
    o.bump()
    println(o.k)
}
