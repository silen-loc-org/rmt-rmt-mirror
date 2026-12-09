class Event(val name: String) { private val handlers = mutableListOf<(String) -> Unit>(); fun on(h: (String) -> Unit) { handlers += h }; fun fire() { handlers.forEach { it(name) } } }
fun main() { val e = Event("go"); e.on { println("a $it") }; e.on { println("b $it") }; e.fire() }
