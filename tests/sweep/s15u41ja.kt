// An object whose inlined lambdas read its own properties: a require message and a string template
// in a lambda of a receiver-less inline call, and a plain read in the object's method.
object Meter {
    var level: Int = 0
        private set
    private var peak: Int = 0

    fun raise(by: Int) {
        require(by >= 0) { "negative $by at $level" }
        level += by
        if (level > peak) peak = level
    }

    fun check(limit: Int) {
        require(level <= limit) { "over " + level + " limit " + limit + " peak " + peak }
    }

    fun summary(): String = "level=$level peak=$peak"
}

fun main() {
    Meter.raise(2)
    Meter.raise(5)
    println(Meter.summary())
    Meter.check(10)
    println(Meter.level)
    try {
        Meter.raise(-1)
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    try {
        Meter.check(3)
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
}
