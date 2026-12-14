interface Event
class Bus {
    val listeners = mutableListOf<(Event) -> Unit>()
    inline fun subscribe(crossinline l: (Event) -> Unit) {
        listeners.add { e -> l(e) }
    }
}
fun main() {
    val bus = Bus()
    println(bus.listeners.size)
}
