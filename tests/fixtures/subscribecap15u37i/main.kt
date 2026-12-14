// Row 15u37i: a crossinline lambda that captures a local, passed to a reified inline member. kotlinc writes the
// copy `M1Kt$main$$inlined$subscribe$1` with a field `$online$inlined` and a constructor parameter for it.
interface Event
class Logout(val user: String) : Event

class Bus {
    val listeners = mutableListOf<(Event) -> Unit>()

    inline fun <reified E : Event> subscribe(crossinline l: (E) -> Unit) {
        listeners.add { e -> if (e is E) l(e) }
    }
}

fun main() {
    val bus = Bus()
    val online = mutableSetOf<String>()
    bus.subscribe<Logout> { online.remove(it.user) }
    bus.listeners.forEach { it(Logout("ann")) }
    println(online)
}
