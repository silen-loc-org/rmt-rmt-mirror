class Bus {
    @PublishedApi
    internal val listeners = mutableMapOf<String, Int>()

    @PublishedApi
    internal var count = 0

    @PublishedApi
    internal fun bump(): Int {
        count++
        return count
    }

    inline fun touch(k: String): Int {
        listeners.put(k, bump())
        return listeners.size
    }
}

internal val topLevel = 3

fun main() {
    val b = Bus()
    println(b.touch("a"))
    println(b.touch("b"))
    println(topLevel)
}
