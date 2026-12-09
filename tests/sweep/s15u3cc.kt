import kotlin.concurrent.atomics.AtomicInt
import kotlin.concurrent.atomics.AtomicLong
import kotlin.concurrent.atomics.ExperimentalAtomicApi
import kotlin.concurrent.atomics.plusAssign
import kotlin.concurrent.atomics.update

@OptIn(ExperimentalAtomicApi::class)
class Counter(start: Int) {
    private val hits = AtomicInt(start)
    val total = AtomicLong(0L)
    fun hit(): Int {
        hits += 1
        total.fetchAndAdd(2L)
        return hits.load()
    }
    fun reset(value: Int): AtomicInt = AtomicInt(value)
}

@OptIn(ExperimentalAtomicApi::class)
val shared = AtomicInt(3)

@OptIn(ExperimentalAtomicApi::class)
fun bump(a: AtomicInt, by: Int): Int {
    a.update { it + by }
    return a.load()
}

@OptIn(ExperimentalAtomicApi::class)
fun main() {
    val c = Counter(1)
    println(c.hit())
    println(c.hit())
    println(c.total.load())
    println(c.reset(9).load())
    println(bump(shared, 4))
    println(shared)
}
