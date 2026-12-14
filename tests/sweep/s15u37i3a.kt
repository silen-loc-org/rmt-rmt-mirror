// Row 15u37i3a: the end of a copy of a reified member's lambda (`invoke`) gets no `nop` after a discarded value or
// a call of a function of the program, and a one-line `init` block gets none unless its last statement is an inline call.
interface Event
class Logout(val user: String) : Event

class Ledger {
    var total = 0
    fun on(e: Logout) {
        total += e.user.length
    }
}

class Bus {
    val listeners = mutableListOf<(Event) -> Unit>()

    inline fun <reified E : Event> subscribe(crossinline l: (E) -> Unit) {
        listeners.add { e -> if (e is E) l(e) }
    }
}

class Acc(val base: Int) {
    var total: Int = base * 2
    init { total += 1 }
}

class Gap(v: Int) {
    var t = v
    init { t += 2 }
    val z = 3
    init { println("gap $t $z") }
}

fun main() {
    val bus = Bus()
    val ledger = Ledger()
    val online = mutableSetOf<String>()
    bus.subscribe<Logout> { println(it.user) }
    bus.subscribe<Logout> { online.remove(it.user) }
    bus.subscribe<Logout> { ledger.on(it) }
    bus.subscribe<Logout> { ledger.total = it.user.length }
    bus.listeners.forEach { it(Logout("ann")) }
    println("${online.size} ${ledger.total} ${Acc(3).total} ${Gap(1).t}")
}
