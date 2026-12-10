// An event bus: sealed events, typed listeners with generics, and a dispatcher with when.
sealed interface Event {
    val at: Int
}

data class Login(val user: String, override val at: Int) : Event

data class Purchase(val user: String, val cents: Int, override val at: Int) : Event

data class Logout(val user: String, override val at: Int) : Event

fun interface Listener<E : Event> {
    fun on(e: E)
}

class Bus {
    @PublishedApi
    internal val listeners = mutableMapOf<String, MutableList<(Event) -> Unit>>()
    private val history = mutableListOf<Event>()

    inline fun <reified E : Event> subscribe(crossinline l: (E) -> Unit) {
        listeners.getOrPut(E::class.java.name) { mutableListOf() }
            .add { e -> if (e is E) l(e) }
    }

    fun publish(e: Event) {
        history.add(e)
        listeners[e.javaClass.name]?.forEach { it(e) }
    }

    fun history(): List<Event> = history.toList()
}

class Ledger : Listener<Purchase> {
    var total = 0
        private set

    override fun on(e: Purchase) {
        total += e.cents
    }
}

fun describe(e: Event): String = when (e) {
    is Login -> "${e.user} in @${e.at}"
    is Purchase -> "${e.user} spent ${e.cents / 100}.${e.cents % 100}"
    is Logout -> "${e.user} out @${e.at}"
}

fun main() {
    val bus = Bus()
    val ledger = Ledger()
    val online = mutableSetOf<String>()
    bus.subscribe<Login> { online.add(it.user) }
    bus.subscribe<Logout> { online.remove(it.user) }
    bus.subscribe<Purchase> { ledger.on(it) }
    bus.subscribe<Purchase> { println("receipt: ${describe(it)}") }
    val script = listOf(
        Login("ann", 1),
        Login("bo", 2),
        Purchase("ann", 1250, 3),
        Logout("ann", 4),
        Purchase("bo", 99, 5),
    )
    script.forEach { bus.publish(it) }
    println("online=$online")
    println("ledger=${ledger.total}")
    println(bus.history().size)
    println(bus.history().filterIsInstance<Purchase>().sumOf { it.cents })
    println(bus.history().map { it.at }.reversed())
    val byKind = bus.history().groupingBy { it.javaClass.simpleName }.eachCount()
    println(byKind["Login"])
}
