// A lambda passed to a generic `add` inside an inline member (row 15u37i7): the lambda object is not cast to its
// function interface, and a reified `is E` in the lambda's own class tests the erasure of `E`'s bound (row 15u37i3b).
interface Event
class Logout(val user: String) : Event {
    override fun toString(): String = "Logout($user)"
}
class Login(val user: String) : Event {
    override fun toString(): String = "Login($user)"
}

class Bus {
    val listeners = mutableListOf<(Event) -> Unit>()

    inline fun <reified E : Event> subscribe(crossinline l: (E) -> Unit) {
        listeners.add { e -> if (e is E) l(e) }
    }

    inline fun tap(crossinline l: (Event) -> Unit) {
        listeners.add { e -> l(e) }
    }
}

fun main() {
    val bus = Bus()
    val tag = "t"
    bus.subscribe<Logout> { println("out ${it.user}") }
    bus.subscribe<Login> { println("in ${it.user}") }
    bus.tap { println("$tag ${it}") }
    bus.listeners.forEach { it(Logout("ann")) }
    bus.listeners.forEach { it(Login("bo")) }
    println(bus.listeners.size)
}
