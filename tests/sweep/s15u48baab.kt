// Inline `also` blocks whose last statement is a postfix increment of a top-level, companion or object property:
// the block's value is discarded, so kotlinc writes the increment with no temporary (row 15u48baab).
var counter = 0

class Box {
    var n = 0

    companion object {
        private var made = 0
        private val first: Box by lazy { Box().also { made++ } }

        fun first(): Box = first

        fun madeCount(): Int = made + 1
    }
}

object Tally {
    private var hits = 0

    fun hit(): Int = Tally.also { hits++ }.let { hits }
}

fun a(): Box = Box().also { counter++ }

fun b() {
    Box().also { counter++ }
}

fun main() {
    println(a().n)
    b()
    println(counter)
    println(Box.first().n)
    println(Box.madeCount())
    println(Tally.hit())
}
