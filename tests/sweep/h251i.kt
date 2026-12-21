enum class Light(val seconds: Int) {
    RED(30), GREEN(25), AMBER(5), FLASHING(0);

    fun next(): Light = when (this) {
        RED -> GREEN
        GREEN -> AMBER
        AMBER -> RED
        FLASHING -> FLASHING
    }

    val isStoppable: Boolean
        get() = this == RED || this == AMBER
}

enum class Order(val symbol: String) {
    PENDING("P") {
        override fun advance(): Order = PAID
    },
    PAID("$") {
        override fun advance(): Order = SHIPPED
    },
    SHIPPED("S") {
        override fun advance(): Order = DELIVERED
    },
    DELIVERED("D") {
        override fun advance(): Order = this
    };

    abstract fun advance(): Order
}

sealed interface Event2
data object Pay : Event2
data class Cancel(val reason: String) : Event2
data class Ship(val carrier: String) : Event2
data object Deliver : Event2

class OrderMachine(var state: Order = Order.PENDING) {
    val history = mutableListOf<String>()

    fun handle(e: Event2): Boolean {
        val before = state
        val next: Order? = when (e) {
            Pay -> if (state == Order.PENDING) Order.PAID else null
            is Cancel -> if (state == Order.PENDING || state == Order.PAID) {
                history += "cancelled: ${e.reason}"
                Order.PENDING
            } else null
            is Ship -> if (state == Order.PAID) {
                history += "carrier ${e.carrier}"
                Order.SHIPPED
            } else null
            Deliver -> if (state == Order.SHIPPED) Order.DELIVERED else null
        }
        if (next == null) {
            history += "ignored ${e::class.simpleName} in ${state.name}"
            return false
        }
        state = next
        history += "${before.symbol}->${next.symbol}"
        return true
    }
}

fun timeline(start: Light, steps: Int): String {
    var cur = start
    var elapsed = 0
    val parts = ArrayList<String>()
    repeat(steps) {
        elapsed += cur.seconds
        parts.add("${cur.name.first()}@$elapsed")
        cur = cur.next()
    }
    return parts.joinToString(" ")
}

fun main() {
    println(timeline(Light.RED, 5))
    println(Light.entries.map { it.isStoppable })
    println(Light.valueOf("AMBER").next().ordinal)
    println(Light.FLASHING.next() == Light.FLASHING)

    val m = OrderMachine()
    val events: List<Event2> = listOf(
        Ship("ups"),
        Pay,
        Pay,
        Ship("dhl"),
        Cancel("late"),
        Deliver,
        Cancel("too late"),
    )
    val results = events.map { m.handle(it) }
    println(results)
    println("final=${m.state} symbols=${Order.entries.joinToString("") { it.symbol }}")
    m.history.forEach { println("  $it") }

    val m2 = OrderMachine(Order.PAID)
    println(m2.handle(Cancel("changed mind")))
    println(m2.state.advance().advance().name)
    println(Order.valueOf("SHIPPED").compareTo(Order.PENDING))
    val byStop = Light.entries.groupBy { it.isStoppable }
    println(byStop.mapValues { (_, v) -> v.map { it.name } })
    println(Pay)
    println(Cancel("x") == Cancel("x"))
}
