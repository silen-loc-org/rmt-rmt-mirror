// An object's public property read by name inside an inlined lambda (require's message): kotlinc
// computes the object's singleton and pops it before the read (getstatic INSTANCE; pop).
object Clock {
    var now: Int = 0
        private set

    fun advance(to: Int) {
        require(to >= now) { "time goes back: $to < $now" }
        now = to
    }

    fun check(to: Int): String = if (to < now) "early" else "later"

    fun label(to: Int) {
        require(to >= now) { "x" + now }
    }
}

fun main() {
    Clock.advance(3)
    println(Clock.now)
    println(Clock.check(1))
    try {
        Clock.advance(1)
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    try {
        Clock.label(0)
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
}
