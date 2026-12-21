enum class OrderState {
    NEW, PAID, SHIPPED, DELIVERED, CANCELLED;

    val isFinal: Boolean
        get() = this == DELIVERED || this == CANCELLED
}

sealed class Event {
    object Pay : Event()
    object Ship : Event()
    object Deliver : Event()
    data class Cancel(val reason: String) : Event()
}

class Order(val id: Int) {
    var state: OrderState = OrderState.NEW
        private set
    private val trail = ArrayList<OrderState>()

    init {
        trail.add(state)
    }

    fun apply(event: Event): Boolean {
        val next: OrderState? = when (state) {
            OrderState.NEW -> when (event) {
                is Event.Pay -> OrderState.PAID
                is Event.Cancel -> OrderState.CANCELLED
                else -> null
            }
            OrderState.PAID -> when (event) {
                Event.Ship -> OrderState.SHIPPED
                is Event.Cancel -> OrderState.CANCELLED
                else -> null
            }
            OrderState.SHIPPED -> if (event == Event.Deliver) OrderState.DELIVERED else null
            OrderState.DELIVERED, OrderState.CANCELLED -> null
        }
        if (next == null) {
            println("order $id: ignored $event in $state")
            return false
        }
        state = next
        trail.add(next)
        return true
    }

    fun trail(): String = trail.joinToString(" -> ") { it.name.lowercase() }
}

fun runScript(order: Order, events: List<Event>): Int {
    var accepted = 0
    for (e in events) {
        if (order.state.isFinal) break
        if (order.apply(e)) accepted++
    }
    return accepted
}

fun main() {
    val a = Order(1)
    val n1 = runScript(a, listOf(Event.Pay, Event.Ship, Event.Pay, Event.Deliver, Event.Ship))
    println("order 1 accepted=$n1 final=${a.state} final? ${a.state.isFinal}")
    println(a.trail())

    val b = Order(2)
    val n2 = runScript(b, listOf(Event.Ship, Event.Cancel("changed mind"), Event.Pay))
    println("order 2 accepted=$n2 state=${b.state}")
    println(b.trail())

    val c = Order(3)
    c.apply(Event.Pay)
    c.apply(Event.Cancel("late"))
    println(c.trail())
    val states = OrderState.values().filter { !it.isFinal }
    println(states.joinToString { it.name })
    println(Event.Cancel("x") == Event.Cancel("x"))
    println(Event.Pay)
}
