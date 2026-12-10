// Event sourcing light: a sealed hierarchy with nested objects, an interface with a property getter and a when over it.
sealed interface Event {
    val at: Int

    data class Opened(override val at: Int, val owner: String) : Event
    data class Deposited(override val at: Int, val amount: Long) : Event
    data class Closed(override val at: Int) : Event

    object Audit : Event {
        override val at: Int = -1
        override fun toString(): String = "Audit"
    }
}

interface Labelled {
    val label: String
        get() = "labelled:" + tag()

    fun tag(): String
}

class Account(private val events: List<Event>) : Labelled {
    private var balance = 0L
    private var open = false
    private var owner = "nobody"

    override fun tag(): String = owner

    fun replay(): Account {
        for (e in events) {
            when (e) {
                is Event.Opened -> {
                    open = true
                    owner = e.owner
                }
                is Event.Deposited -> {
                    check(open) { "deposit before open at ${e.at}" }
                    balance += e.amount
                }
                is Event.Closed -> open = false
                Event.Audit -> println("audit: balance=$balance")
            }
        }
        return this
    }

    fun summary(): String = "$owner balance=$balance open=$open"
}

fun classify(e: Event): String = when (e) {
    is Event.Opened, is Event.Closed -> "structure"
    is Event.Deposited -> if (e.amount >= 100) "large" else "small"
    Event.Audit -> "meta"
}

fun sumAmounts(events: List<Event>): Long {
    var total = 0L
    for (e in events) {
        if (e !is Event.Deposited) continue
        total += e.amount
    }
    return total
}

fun main() {
    val log = listOf(
        Event.Opened(1, "mia"),
        Event.Deposited(2, 250L),
        Event.Deposited(3, 40L),
        Event.Audit,
        Event.Closed(4),
        Event.Deposited(5, 900L),
    )
    val acct = Account(log).replay()
    println(acct.summary())
    println(acct.label)
    println(log.map { classify(it) })
    println(sumAmounts(log))

    val grouped = log.groupBy { classify(it) }
    println(grouped.keys)
    println(grouped["large"]?.size ?: 0)

    val byAt = log.filter { it.at > 0 }.associateBy { it.at }
    println(byAt.keys)
    println(byAt[3])

    val first = log.first()
    println(first)
    println(first == Event.Opened(1, "mia"))
    println(first.hashCode() == Event.Opened(1, "mia").hashCode())
    println(Event.Audit.toString() + " " + Event.Audit.at)

    val wrong = Account(listOf(Event.Deposited(0, 5L)))
    val message = runCatching { wrong.replay() }.exceptionOrNull()?.message
    println(message)

    val sortedEvents = log.sortedWith(compareByDescending<Event> { it.at }.thenBy { it.javaClass.simpleName })
    println(sortedEvents.map { it.at })
    val copy = (log[1] as Event.Deposited).copy(amount = 1L)
    println(copy)
    println(log.count { it is Event.Deposited && it.amount > 100 })
    println(log.lastOrNull { it is Event.Closed })
    val labels = listOf(acct, Account(emptyList()))
    println(labels.map { it.label })
}
