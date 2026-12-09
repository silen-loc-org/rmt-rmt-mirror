// Local delegated properties (`val x by lazy { .. }`) in a top-level function: two delegates, an Int, a
// nullable String, a delegate read in a local function and in an anonymous function, and an unread one.
fun main() {
    val first by lazy { listOf(1, 2) }
    val second by lazy { "two" }
    val count by lazy { 3 }
    val maybe: String? by lazy { null }
    val unused by lazy { println("never") }
    println(first.size)
    println(second.length)
    println(count + 1)
    println(maybe ?: "none")
    fun describe() = "$second/${first.sum()}"
    println(describe())
    val show = fun() { println(count * 2) }
    show()
    println(first)
}
