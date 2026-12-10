// A discrete event queue for a bank counter: a class that keeps a sorted list of customers, a StringBuilder
// transcript, a generic Stats accumulator with an inline reified helper, and while loops with break.
import kotlin.math.max

data class Customer(val id: Int, val arrival: Int, val service: Int)

class Stats<T : Number> {
    private val values = mutableListOf<T>()

    fun add(x: T) {
        values.add(x)
    }

    fun total(): Double = values.sumOf { it.toDouble() }

    fun max(): T? = values.maxByOrNull { it.toDouble() }

    fun count(): Int = values.size
}

inline fun <reified T : Any> List<Any>.countOf(): Int = count { it is T }

class Counter(private val customers: List<Customer>) {
    private val transcript = StringBuilder()
    private val waits = Stats<Int>()
    private val busyTimes = Stats<Double>()

    fun run(): String {
        val ordered = customers.sortedWith(compareBy<Customer> { it.arrival }.thenBy { it.id })
        var clock = 0
        var idx = 0
        val line = ArrayDeque<Customer>()
        while (true) {
            while (idx < ordered.size && ordered[idx].arrival <= clock) {
                line.addLast(ordered[idx])
                transcript.append("in${ordered[idx].id} ")
                idx++
            }
            val next = line.removeFirstOrNull()
            if (next == null) {
                if (idx >= ordered.size) break
                clock = ordered[idx].arrival
                continue
            }
            val wait = clock - next.arrival
            waits.add(wait)
            clock = max(clock, next.arrival) + next.service
            busyTimes.add(next.service.toDouble() / 2)
            transcript.append("out${next.id}@$clock ")
        }
        return transcript.toString().trim()
    }

    fun summary(): String =
        "waits=${waits.count()} total=${waits.total()} longest=${waits.max()} busy=${busyTimes.total()}"
}

fun main() {
    val customers = listOf(
        Customer(1, 0, 5),
        Customer(2, 1, 3),
        Customer(3, 2, 8),
        Customer(4, 20, 2),
        Customer(5, 20, 1),
        Customer(6, 21, 4),
    )
    val counter = Counter(customers)
    println(counter.run())
    println(counter.summary())
    val mixed: List<Any> = listOf(1, "two", 3.0, "four", 5)
    println(mixed.countOf<String>())
    println(mixed.countOf<Int>())
    println(mixed.countOf<Number>())
    val stats = Stats<Long>()
    listOf(4L, 9L, 2L).forEach { stats.add(it) }
    println(stats.total())
    println(stats.max())
    println(customers.maxOf { it.service } - customers.minOf { it.arrival })
    println(customers.partition { it.service > 3 }.first.map { it.id })
}
