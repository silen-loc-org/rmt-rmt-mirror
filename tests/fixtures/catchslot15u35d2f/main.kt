// A `println` of an `Int` temporary, then a `try` whose body is a `Level` value (not `Unit`): kotlinc keeps the
// temporary's slot 0 and numbers the catch parameter `e` as slot 1; rmt reuses slot 0 (row 15u35d2f).
enum class Level { LOW, MEDIUM, HIGH }

fun main() {
    println(Level.HIGH.compareTo(Level.LOW))
    try {
        Level.valueOf("EXTREME")
    } catch (e: IllegalArgumentException) {
        println("caught: ${e.message}")
    }
}
