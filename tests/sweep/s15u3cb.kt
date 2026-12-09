import kotlin.concurrent.atomics.AtomicArray
import kotlin.concurrent.atomics.AtomicIntArray
import kotlin.concurrent.atomics.AtomicLongArray
import kotlin.concurrent.atomics.ExperimentalAtomicApi

@OptIn(ExperimentalAtomicApi::class)
fun main() {
    val ia = AtomicIntArray(intArrayOf(1, 2, 3))
    println(ia.size)
    println(ia.fetchAndAddAt(1, 10))
    println(ia.addAndFetchAt(2, 5))
    println(ia.compareAndExchangeAt(0, 1, 9))
    println(ia.compareAndSetAt(0, 9, 4))
    ia.storeAt(2, 42)
    println(ia.exchangeAt(2, 43))
    println(ia.loadAt(0) + ia.loadAt(2))
    val la = AtomicLongArray(LongArray(2) { it.toLong() * 3L })
    println(la.compareAndExchangeAt(1, 3L, 8L))
    println(la.fetchAndAddAt(0, 2L))
    println(la.loadAt(1))
    val aa = AtomicArray<String>(arrayOf("a", "b"))
    println(aa.compareAndExchangeAt(1, "b", "c"))
    aa.storeAt(0, "z")
    println(aa.exchangeAt(0, "y"))
    println(aa.loadAt(0) + aa.loadAt(1))
}
