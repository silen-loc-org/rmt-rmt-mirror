// A safe call `?.let` on a top-level `var` after an inlined `forEach` that writes a top-level `var`: kotlinc's `it` is one slot higher.
var globalTotal: Long = 0L
var lastNote: String? = null

fun main() {
    listOf(2L, 3L).forEach { globalTotal += it }
    lastNote = "n"
    lastNote?.let { println(it.length) }
}
