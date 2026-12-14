// `@PublishedApi internal` members used from a public inline function: the names are not mangled, and the
// property's `$annotations` method is written. Lowered and run.
class Store {
    @PublishedApi
    internal val items = mutableListOf<String>()

    @PublishedApi
    internal var hits = 0

    @PublishedApi
    internal fun note(s: String): Int {
        hits++
        items.add(s)
        return items.size
    }

    inline fun record(s: String): Int {
        val n = note(s)
        return n + hits
    }
}

internal val marker = "m"

fun main() {
    val st = Store()
    println(st.record("a"))
    println(st.record("b"))
    println(st.items)
    println(st.hits)
    println(marker)
}
