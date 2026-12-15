class Bus {
    val listeners = mutableMapOf<String, MutableList<(Int) -> Unit>>()

    inline fun sub(k: String, crossinline l: (Int) -> Unit) {
        listeners.getOrPut(k) { mutableListOf() }
            .add { e -> l(e) }
    }
}

fun main() {
    val b = Bus()
    b.sub("a") { println(it) }
    println(b.listeners.size)
}
