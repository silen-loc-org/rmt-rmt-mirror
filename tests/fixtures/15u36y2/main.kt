// A safe call `?.let` on a local `val` whose lambda passes `it` to `println`: kotlinc's `it` is one slot higher than rmt's.
fun main() {
    val s: String? = "n"
    s?.let { println(it) }
    val q = s
}
