// Row 15u44a1aa: the in-place receiver of a `let` in a `println` argument keeps its slot as a hole, so a later local takes it.
fun main() {
    val b: String? = System.getenv("X")
    val a = 1
    println(b?.let { a + it.length })
    val d = 5
    println(d)
}
