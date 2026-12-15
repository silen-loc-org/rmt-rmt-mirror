// A safe call `?.let` on a top-level `var` after a `println` of a Long: kotlinc's `it` is one slot higher than rmt's.
var lastNote: String? = null

fun main() {
    println(1L)
    lastNote = "n"
    lastNote?.let { println(it.length) }
}
