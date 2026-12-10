// Catch parameters after statement `try`s whose type is not Unit, a body that returns, and a finally-only try.
class Missing(val key: String) : RuntimeException("missing $key")

class Store(private val data: Map<String, Int>) {
    fun get(key: String): Int = data[key] ?: throw Missing(key)
}

fun lookupTail(store: Store, key: String): Int {
    val base = key.length
    val fallback = base * 2
    try {
        store.get(key)
    } catch (ex: Missing) {
        println(ex.message)
    }
    val tail = base + fallback
    return tail
}

fun lookupBody(store: Store, key: String): String {
    try {
        val found = store.get(key)
        return "found $found"
    } catch (e: Missing) {
        return "none ${e.key}"
    }
}

fun finallyOnly(a: Int): Int {
    try {
        val doubled = a * 2
        println(doubled)
    } finally {
        println("done")
    }
    val next = a + 5
    try {
        val copy = next
        println(copy)
    } catch (e: IllegalStateException) {
        println(e.message)
    }
    return next
}

fun main() {
    val store = Store(mapOf("a" to 1, "b" to 2))
    println(lookupTail(store, "a"))
    println(lookupTail(store, "zz"))
    println(lookupBody(store, "b"))
    println(lookupBody(store, "c"))
    println(finallyOnly(3))
}
