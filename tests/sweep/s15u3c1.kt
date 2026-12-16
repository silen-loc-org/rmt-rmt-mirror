import kotlin.concurrent.atomics.AtomicInt
import kotlin.concurrent.atomics.AtomicLong
import kotlin.concurrent.atomics.ExperimentalAtomicApi
import kotlin.concurrent.atomics.fetchAndUpdate
import kotlin.concurrent.atomics.updateAndFetch

@OptIn(ExperimentalAtomicApi::class)
class Counter(start: Int) {
    private val count = AtomicInt(start)
    private val total = AtomicLong(0L)

    fun next(step: Int): Int {
        val now = count.updateAndFetch { x ->
            val d = if (x % 2 == 0) step else -step
            x + d
        }
        total.updateAndFetch { it + now.toLong() }
        return now
    }

    fun taken(): Long {
        val got = total.fetchAndUpdate { it + 100L }
        return got + 1L
    }
}

@OptIn(ExperimentalAtomicApi::class)
fun main() {
    val c = Counter(3)
    for (i in 1..4) {
        println(c.next(i))
    }
    println(c.taken())
    val big = AtomicLong(1L shl 40)
    println(big.updateAndFetch { it shr 3 })
    println(big.fetchAndUpdate { it or 5L })
    println(big.load())
}
