// A reified inline member whose crossinline lambda tests `is E` and passes the value on (row 15u37i): the
// value of a superclass is cast to the type argument's class when it is stored into the lambda's parameter.
interface Event
class Logout(val user: String) : Event
class Login(val user: String) : Event

class Bus {
    val listeners = mutableListOf<(Event) -> Unit>()

    inline fun <reified E : Event> subscribe(crossinline l: (E) -> Unit) {
        listeners.add { e -> if (e is E) l(e) }
    }
}

fun main() {
    val bus = Bus()
    bus.subscribe<Logout> { println("out ${it.user}") }
    bus.subscribe<Login> { println("in ${it.user}") }
    bus.listeners.forEach { it(Logout("ann")) }
    bus.listeners.forEach { it(Login("bo")) }
}
