// Explicit `internal set` on a public var: the setter is mangled (`setX$main`), called from the class (default
// and custom setter), a subclass, a companion, and `main`; the top-level `internal set` is not mangled.
open class Counter {
    var count: Int = 1
        internal set

    var scaled: Int = 3
        internal set(v) { field = v * 10 }

    companion object {
        var total: Int = 0
            internal set
    }

    fun bump() {
        count = count + 1
        scaled = count
        total = total + count
    }
}

class Ledger : Counter() {
    fun tick() {
        count = count + 2
        println("ledger $count $scaled")
    }
}

var level: Int = 1
    internal set

fun main() {
    val c = Counter()
    c.bump()
    c.count = 7
    println("counter ${c.count} ${c.scaled} ${Counter.total}")
    val l = Ledger()
    l.tick()
    l.scaled = 4
    l.bump()
    level = level + c.count
    println("level $level")
}
