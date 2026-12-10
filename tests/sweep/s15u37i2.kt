// A lambda that captures locals, passed to a crossinline inline member that stores it in a list (row 15u37i2):
// the copy of the member's lambda takes the captured locals as fields, read by the argument's body.
class Hub {
    val handlers = mutableListOf<(String) -> Unit>()

    inline fun on(crossinline l: (String) -> Unit) {
        handlers.add { s -> l(s) }
    }
}

fun main() {
    val hub = Hub()
    val seen = mutableListOf<String>()
    val prefix = "> "
    hub.on { seen.add(prefix + it) }
    hub.on { seen.add(it.uppercase()) }
    hub.handlers.forEach { it("ann") }
    println(seen)
}
