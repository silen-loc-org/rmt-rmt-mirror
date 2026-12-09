import kotlin.concurrent.atomics.AtomicBoolean
import kotlin.concurrent.atomics.AtomicLong
import kotlin.concurrent.atomics.AtomicReference
import kotlin.concurrent.atomics.ExperimentalAtomicApi

@OptIn(ExperimentalAtomicApi::class)
fun main() {
    val l = AtomicLong(10L)
    println(l.fetchAndAdd(5L))
    println(l.addAndFetch(-3L))
    println(l.exchange(100L))
    println(l.compareAndExchange(100L, 7L))
    println(l.load())
    println(l)
    val b = AtomicBoolean(true)
    println(b.exchange(false))
    println(b.compareAndExchange(false, true))
    println(b.compareAndSet(true, false))
    println(b.load())
    val r = AtomicReference<String?>(null)
    println(r.compareAndSet(null, "first"))
    println(r.compareAndExchange("first", "second"))
    println(r.load())
    r.store(null)
    println(r.load() ?: "none")
}
